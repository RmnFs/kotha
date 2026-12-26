//! Finds, downloads and installs new versions of Kotha.
//!
//! Nothing is installed unless the user presses Update. The automatic check
//! only looks, at most once a day. Every download is checked against the public
//! key in `tauri.conf.json` before it is used.

use crate::managers::model::ModelManager;
use crate::settings::{get_settings, SETTINGS_STORE_PATH};
use crate::TranscriptionCoordinator;
use log::{error, info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
#[cfg(target_os = "macos")]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_store::StoreExt;
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};
use tauri_specta::Event;

const RELEASES_URL: &str = "https://github.com/RmnFs/kotha/releases/latest";

/// Time between automatic checks. It also holds across restarts, so the
/// downloads of `latest.json` in a day are close to the number of copies in use.
const CHECK_EVERY_SECS: i64 = 24 * 60 * 60;
const LAST_CHECK_KEY: &str = "last_update_check";
/// How often to see whether a check is due. Short, because a long timer stands
/// still while the computer sleeps.
const LOOK_EVERY: Duration = Duration::from_secs(30 * 60);
const FIRST_LOOK_AFTER: Duration = Duration::from_secs(15);

/// Gives the last paste time to finish and to put the clipboard back.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStep {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    /// Downloaded, but Kotha is recording, transcribing or getting a model.
    Waiting,
    Installing,
}

impl UpdateStep {
    fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading | Self::Waiting | Self::Installing
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum UpdateProblem {
    Offline,
    NoRelease,
    NotForThisComputer,
    NotTrusted,
    DownloadFailed,
    InstallFailed,
}

/// How a new version can get onto this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMethod {
    Install,
    /// Portable copies, and builds that are not installed.
    Download,
    /// Kotha runs from the disk image, or macOS runs it from a hidden copy.
    MoveFirst,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, Event)]
pub struct UpdateState {
    pub step: UpdateStep,
    /// The newer version, when there is one.
    pub version: Option<String>,
    pub method: UpdateMethod,
    /// Missing while the size of the download is not known.
    pub percentage: Option<u8>,
    pub problem: Option<UpdateProblem>,
    pub download_url: String,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            step: UpdateStep::Idle,
            version: None,
            method: UpdateMethod::Install,
            percentage: None,
            problem: None,
            download_url: RELEASES_URL.into(),
        }
    }
}

/// What a check found out.
struct Found {
    version: String,
    method: UpdateMethod,
    download_url: String,
}

impl UpdateState {
    fn after_check(&mut self, result: Result<Option<Found>, UpdateProblem>, asked: bool) {
        match result {
            Ok(Some(found)) => {
                *self = Self {
                    step: UpdateStep::Available,
                    version: Some(found.version),
                    method: found.method,
                    download_url: found.download_url,
                    ..Self::default()
                };
            }
            Ok(None) => {
                *self = Self {
                    step: UpdateStep::UpToDate,
                    ..Self::default()
                };
            }
            // Nobody asked for the automatic check, so it fails quietly.
            Err(problem) => self.back_to_rest(asked.then_some(problem)),
        }
    }

    /// Something failed. A version that was found before can still be installed.
    fn back_to_rest(&mut self, problem: Option<UpdateProblem>) {
        self.step = if self.version.is_some() {
            UpdateStep::Available
        } else {
            UpdateStep::Idle
        };
        self.percentage = None;
        self.problem = problem;
    }
}

#[derive(Default)]
pub(crate) struct Updates {
    state: Mutex<UpdateState>,
    found: Mutex<Option<Update>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn current(app: &AppHandle) -> UpdateState {
    lock(&app.state::<Updates>().state).clone()
}

/// Change the state and tell the window and the menu bar.
fn change(app: &AppHandle, change: impl FnOnce(&mut UpdateState)) {
    let (before, after) = {
        let updates = app.state::<Updates>();
        let mut state = lock(&updates.state);
        let before = state.clone();
        change(&mut state);
        (before, state.clone())
    };
    announce(app, &before, after);
}

fn announce(app: &AppHandle, before: &UpdateState, after: UpdateState) {
    if *before == after {
        return;
    }
    let menu_changed = before.version != after.version;
    if let Err(error) = after.emit(app) {
        warn!("Failed to send the update state: {error}");
    }
    if menu_changed {
        crate::tray::update_tray_menu(app);
    }
}

/// Go to `step`, unless a check or an update is already running.
fn begin(app: &AppHandle, step: UpdateStep) -> bool {
    let (before, after) = {
        let updates = app.state::<Updates>();
        let mut state = lock(&updates.state);
        if state.step.is_busy() {
            return false;
        }
        let before = state.clone();
        state.step = step;
        state.problem = None;
        state.percentage = None;
        (before, state.clone())
    };
    announce(app, &before, after);
    true
}

pub(crate) fn is_available(app: &AppHandle) -> bool {
    app.try_state::<Updates>()
        .is_some_and(|updates| lock(&updates.state).version.is_some())
}

// --- Checking ---------------------------------------------------------------

/// Look for a new version now and then, for as long as Kotha runs.
pub(crate) fn start_automatic_checks(app: &AppHandle) {
    // A development build has nothing to update.
    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_LOOK_AFTER).await;
        loop {
            let settings = get_settings(&app);
            // Not during the first setup: the switch was not visible yet.
            if settings.update_checks_enabled
                && settings.onboarding_completed
                && is_due(last_check(&app), chrono::Utc::now().timestamp())
            {
                check(&app, false).await;
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

fn is_due(last: Option<i64>, now: i64) -> bool {
    // A time in the future means the clock was changed.
    last.is_none_or(|last| last > now || now - last >= CHECK_EVERY_SECS)
}

// Kept beside the settings, not in them: this is written in the background and
// must never put an older copy of the settings back.
fn last_check(app: &AppHandle) -> Option<i64> {
    app.store(crate::portable::store_path(SETTINGS_STORE_PATH))
        .ok()?
        .get(LAST_CHECK_KEY)?
        .as_i64()
}

fn remember_check(app: &AppHandle) {
    match app.store(crate::portable::store_path(SETTINGS_STORE_PATH)) {
        Ok(store) => store.set(LAST_CHECK_KEY, chrono::Utc::now().timestamp()),
        Err(error) => warn!("Failed to remember the update check: {error}"),
    }
}

/// `asked` is whether the user pressed the button.
async fn check(app: &AppHandle, asked: bool) {
    if !begin(app, UpdateStep::Checking) {
        return;
    }
    let result = match updater(app) {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    let result = match result {
        Ok(update) => {
            let found = update.as_ref().map(|update| Found {
                version: update.version.clone(),
                method: update_method(),
                download_url: download_url(&update.raw_json, std::env::consts::ARCH),
            });
            info!(
                "Update check: {}",
                found.as_ref().map_or("up to date", |found| &found.version)
            );
            *lock(&app.state::<Updates>().found) = update;
            Ok(found)
        }
        Err(error) => {
            warn!("Update check failed: {error}");
            Err(problem_of(&error))
        }
    };
    // Without internet, try again soon instead of tomorrow.
    if !matches!(result, Err(UpdateProblem::Offline)) {
        remember_check(app);
    }
    change(app, |state| state.after_check(result, asked));
}

fn updater<R: Runtime>(app: &AppHandle<R>) -> Result<Updater, Error> {
    let builder = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        // For the download, which may take long but must not stand still.
        .configure_client(|client| {
            client
                .connect_timeout(Duration::from_secs(20))
                .read_timeout(Duration::from_secs(60))
        });
    // The installer closes Kotha without the normal shutdown.
    #[cfg(windows)]
    let builder = {
        let app = app.clone();
        builder.on_before_exit(move || {
            crate::release_engines(&app);
            app.cleanup_before_exit();
        })
    };
    builder.build()
}

fn problem_of(error: &Error) -> UpdateProblem {
    match error {
        // GitHub answered with something else than a version list.
        Error::Reqwest(error) if error.is_decode() => UpdateProblem::NoRelease,
        Error::Reqwest(_) => UpdateProblem::Offline,
        Error::ReleaseNotFound | Error::Serialization(_) | Error::Semver(_) => {
            UpdateProblem::NoRelease
        }
        Error::TargetNotFound(_)
        | Error::TargetsNotFound(_)
        | Error::UnsupportedArch
        | Error::UnsupportedOs => UpdateProblem::NotForThisComputer,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => UpdateProblem::NotTrusted,
        Error::Network(_) => UpdateProblem::DownloadFailed,
        _ => UpdateProblem::InstallFailed,
    }
}

/// Portable copies need the installer itself; everyone else finds what they need
/// on the releases page.
fn download_url(release: &serde_json::Value, arch: &str) -> String {
    let installer = cfg!(windows)
        .then(|| installer_url(release, arch))
        .flatten();
    installer.unwrap_or(RELEASES_URL).into()
}

fn installer_url<'a>(release: &'a serde_json::Value, arch: &str) -> Option<&'a str> {
    release["platforms"][format!("windows-{arch}-nsis")]["url"].as_str()
}

// --- Where Kotha is installed -----------------------------------------------

fn update_method() -> UpdateMethod {
    if crate::portable::is_portable() {
        return UpdateMethod::Download;
    }
    #[cfg(target_os = "macos")]
    {
        match app_bundle() {
            Some(app) if must_move_first(&app) => UpdateMethod::MoveFirst,
            Some(_) => UpdateMethod::Install,
            None => UpdateMethod::Download,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        match tauri::utils::platform::bundle_type() {
            Some(_) => UpdateMethod::Install,
            None => UpdateMethod::Download,
        }
    }
}

#[cfg(target_os = "macos")]
fn app_bundle() -> Option<PathBuf> {
    bundle_of(&tauri::utils::platform::current_exe().ok()?)
}

#[cfg(target_os = "macos")]
fn bundle_of(executable: &Path) -> Option<PathBuf> {
    executable
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .map(Path::to_path_buf)
}

/// A disk image cannot be changed, and macOS runs a downloaded app that was
/// never moved from a hidden read-only copy.
#[cfg(target_os = "macos")]
fn must_move_first(app: &Path) -> bool {
    let hidden_copy = app
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation");
    // Only disks are tried, because trying means writing.
    let read_only_disk = app.starts_with("/Volumes")
        && app.parent().is_some_and(|folder| {
            tempfile::tempdir_in(folder)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::ReadOnlyFilesystem)
        });
    hidden_copy || read_only_disk
}

// --- Waiting until Kotha is free --------------------------------------------

static OTHER_WORK: AtomicUsize = AtomicUsize::new(0);

/// Work outside the recording pipeline that a restart would destroy. Kotha does
/// not restart for an update while one of these exists.
pub(crate) struct KeepRunning(());

impl KeepRunning {
    pub(crate) fn new() -> Self {
        OTHER_WORK.fetch_add(1, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for KeepRunning {
    fn drop(&mut self) {
        OTHER_WORK.fetch_sub(1, Ordering::SeqCst);
    }
}

fn other_work(app: &AppHandle) -> bool {
    OTHER_WORK.load(Ordering::SeqCst) > 0
        || app
            .try_state::<Arc<ModelManager>>()
            .is_some_and(|models| models.is_downloading())
}

/// Wait until nothing would be lost, and keep new recordings from starting.
async fn hold_recordings(app: &AppHandle) {
    let coordinator = app.state::<TranscriptionCoordinator>();
    loop {
        if !other_work(app) && coordinator.hold_if_idle().await {
            // Something may have started while the coordinator answered.
            if !other_work(app) {
                return;
            }
            coordinator.release_hold();
        }
        change(app, |state| state.step = UpdateStep::Waiting);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

// --- Installing -------------------------------------------------------------

async fn install(app: &AppHandle) {
    let Some(update) = lock(&app.state::<Updates>().found).clone() else {
        return;
    };
    if current(app).method != UpdateMethod::Install || !begin(app, UpdateStep::Downloading) {
        return;
    }

    let mut downloaded = 0;
    let package = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                let percentage = total.and_then(|total| percentage(downloaded, total));
                change(app, |state| state.percentage = percentage);
            },
            || {},
        )
        .await;
    let package = match package {
        Ok(package) => package,
        Err(error) => {
            error!("Update download failed: {error}");
            change(app, |state| state.back_to_rest(Some(problem_of(&error))));
            return;
        }
    };

    hold_recordings(app).await;
    change(app, |state| state.step = UpdateStep::Installing);
    tokio::time::sleep(SETTLE).await;

    info!("Installing Kotha {}", update.version);
    let installed = tauri::async_runtime::spawn_blocking(move || put_in_place(&update, &package))
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result);
    match installed {
        // On Windows the installer has already closed Kotha by now.
        Ok(()) => app.request_restart(),
        Err(error) => {
            error!("Update could not be installed: {error}");
            app.state::<TranscriptionCoordinator>().release_hold();
            change(app, |state| {
                state.back_to_rest(Some(UpdateProblem::InstallFailed))
            });
        }
    }
}

fn percentage(done: u64, total: u64) -> Option<u8> {
    // 100 would read as finished while the download is still being verified.
    (total > 0).then(|| (done.saturating_mul(100) / total).min(99) as u8)
}

#[cfg(target_os = "macos")]
fn put_in_place(_update: &Update, package: &[u8]) -> Result<(), String> {
    let app = app_bundle().ok_or("Kotha does not run from an app")?;
    replace_app(&app, package).map_err(|error| error.to_string())
}

#[cfg(not(target_os = "macos"))]
fn put_in_place(update: &Update, package: &[u8]) -> Result<(), String> {
    update.install(package).map_err(|error| error.to_string())
}

/// Replace `app` with the one in `package`. If anything goes wrong, the old app
/// is still there.
///
/// The updater plugin can do this too, and since 2.13.2 it also keeps the old app
/// when a step fails. But it does not look at what it unpacked: a signed package
/// without an app in it would replace Kotha, and be reported as installed.
#[cfg(target_os = "macos")]
fn replace_app(app: &Path, package: &[u8]) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};

    let folder = app
        .parent()
        .ok_or_else(|| Error::from(ErrorKind::NotFound))?;
    // Beside the app, so the last steps are renames on the same disk.
    let work = tempfile::Builder::new()
        .prefix(".kotha-update-")
        .tempdir_in(folder)?;
    let unpacked = work.path().join("new");
    tar::Archive::new(flate2::read::GzDecoder::new(package)).unpack(&unpacked)?;

    let new_app = std::fs::read_dir(&unpacked)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .find(|path| path.join("Contents/Info.plist").is_file())
        .ok_or_else(|| Error::new(ErrorKind::InvalidData, "the download has no app in it"))?;

    let old_app = work.path().join("old");
    std::fs::rename(app, &old_app)?;
    if let Err(error) = std::fs::rename(&new_app, app) {
        if let Err(undo) = std::fs::rename(&old_app, app) {
            // Leave the folder: it holds the only copy.
            error!(
                "The old app is in {} and could not be put back: {undo}",
                work.keep().display()
            );
        }
        return Err(error);
    }

    // Finder and the Dock look at the date to notice a new icon.
    let _ = std::process::Command::new("/usr/bin/touch")
        .arg(app)
        .status();
    Ok(())
}

// --- Commands ---------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub fn get_update_state(app: AppHandle) -> UpdateState {
    current(&app)
}

#[tauri::command]
#[specta::specta]
pub async fn check_for_updates(app: AppHandle) {
    check(&app, true).await;
}

#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) {
    install(&app).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const PACKAGE: &[u8] = include_bytes!("../test-fixtures/update/Kotha.app.tar.gz");
    const SIGNATURE: &str = include_str!("../test-fixtures/update/Kotha.app.tar.gz.sig");
    /// Belongs to a key that was thrown away after signing the package.
    const KEY: &str = include_str!("../test-fixtures/update/key.pub");
    const OTHER_KEY: &str = include_str!("../test-fixtures/update/other-key.pub");

    fn found(version: &str) -> Found {
        Found {
            version: version.into(),
            method: UpdateMethod::Install,
            download_url: RELEASES_URL.into(),
        }
    }

    #[test]
    fn checks_once_a_day() {
        let now = 1_800_000_000;
        assert!(is_due(None, now));
        assert!(!is_due(Some(now), now));
        assert!(!is_due(Some(now - CHECK_EVERY_SECS + 1), now));
        assert!(is_due(Some(now - CHECK_EVERY_SECS), now));
        assert!(is_due(Some(now + 60), now), "the clock was changed");
    }

    #[test]
    fn only_a_check_someone_asked_for_reports_a_problem() {
        let mut state = UpdateState::default();
        state.after_check(Err(UpdateProblem::Offline), false);
        assert_eq!(state, UpdateState::default());

        state.after_check(Err(UpdateProblem::Offline), true);
        assert_eq!(state.step, UpdateStep::Idle);
        assert_eq!(state.problem, Some(UpdateProblem::Offline));
    }

    #[test]
    fn a_failure_keeps_the_version_that_was_found() {
        let mut state = UpdateState::default();
        state.after_check(Ok(Some(found("1.1.1"))), true);
        assert_eq!(state.step, UpdateStep::Available);

        state.step = UpdateStep::Downloading;
        state.percentage = Some(40);
        state.back_to_rest(Some(UpdateProblem::DownloadFailed));
        assert_eq!(state.step, UpdateStep::Available);
        assert_eq!(state.version.as_deref(), Some("1.1.1"));
        assert_eq!(state.percentage, None);
    }

    #[test]
    fn being_up_to_date_forgets_an_older_answer() {
        let mut state = UpdateState::default();
        state.after_check(Ok(Some(found("1.1.1"))), true);
        state.after_check(Ok(None), false);
        assert_eq!(state.step, UpdateStep::UpToDate);
        assert_eq!(state.version, None);
    }

    #[test]
    fn progress_never_says_100() {
        assert_eq!(percentage(0, 200), Some(0));
        assert_eq!(percentage(100, 200), Some(50));
        assert_eq!(percentage(200, 200), Some(99));
        assert_eq!(percentage(5, 0), None);
    }

    #[test]
    fn a_portable_copy_gets_the_installer_for_its_computer() {
        let release = json!({ "platforms": {
            "windows-x86_64-nsis": { "url": "https://example.com/x64-setup.exe" },
            "windows-x86_64-msi": { "url": "https://example.com/x64.msi" },
        }});
        assert_eq!(
            installer_url(&release, "x86_64"),
            Some("https://example.com/x64-setup.exe")
        );
        assert_eq!(installer_url(&release, "aarch64"), None);
        assert_eq!(installer_url(&json!({}), "x86_64"), None);
    }

    #[test]
    fn other_work_ends_with_its_guard() {
        let guard = KeepRunning::new();
        assert!(OTHER_WORK.load(Ordering::SeqCst) > 0);
        drop(guard);
    }

    #[test]
    fn the_address_belongs_to_kotha() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(
            config["plugins"]["updater"]["endpoints"],
            json!(["https://github.com/RmnFs/kotha/releases/latest/download/latest.json"])
        );
        // Builds without the secret key must keep working.
        assert_eq!(config["bundle"]["createUpdaterArtifacts"], json!(false));
    }

    /// Serves `latest.json` and the package, like GitHub does.
    async fn serve(version: &'static str, status: &'static str) -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = vec![0; 4096];
                let length = socket.read(&mut request).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..length]).into_owned();
                let body = if request.starts_with("GET /latest.json") {
                    let entry = json!({
                        "url": format!("http://127.0.0.1:{port}/package"),
                        "signature": SIGNATURE,
                    });
                    let platforms: serde_json::Map<_, _> = ["darwin", "linux", "windows"]
                        .iter()
                        .flat_map(|os| ["aarch64", "x86_64"].map(|arch| format!("{os}-{arch}")))
                        .map(|name| (name, entry.clone()))
                        .collect();
                    json!({ "version": version, "platforms": platforms })
                        .to_string()
                        .into_bytes()
                } else {
                    PACKAGE.to_vec()
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            }
        });
        port
    }

    /// Kotha 1.0.0, looking for updates on this computer.
    fn updater_at(port: u16, key: &str) -> Updater {
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context.config_mut().version = Some("1.0.0".into());
        context.package_info_mut().version = "1.0.0".parse().unwrap();
        context.config_mut().plugins.0.insert(
            "updater".into(),
            json!({
                "pubkey": key.trim(),
                "endpoints": [format!("http://127.0.0.1:{port}/latest.json")],
                "dangerousInsecureTransportProtocol": true,
            }),
        );
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        updater(app.handle()).unwrap()
    }

    #[tokio::test]
    async fn finds_downloads_and_verifies_a_new_version() {
        let port = serve("1.1.0", "200 OK").await;
        let update = updater_at(port, KEY).check().await.unwrap().unwrap();
        assert_eq!(update.version, "1.1.0");

        let mut downloaded = 0;
        let package = update
            .download(|chunk, _| downloaded += chunk, || {})
            .await
            .unwrap();
        assert_eq!(package, PACKAGE);
        assert_eq!(downloaded, PACKAGE.len());
    }

    #[tokio::test]
    async fn refuses_a_package_signed_with_another_key() {
        let port = serve("1.1.0", "200 OK").await;
        let update = updater_at(port, OTHER_KEY).check().await.unwrap().unwrap();
        let error = update.download(|_, _| {}, || {}).await.unwrap_err();
        assert_eq!(problem_of(&error), UpdateProblem::NotTrusted);
    }

    #[tokio::test]
    async fn never_goes_back_to_an_older_version() {
        for version in ["1.0.0", "0.9.5"] {
            let port = serve(version, "200 OK").await;
            assert!(updater_at(port, KEY).check().await.unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn no_release_and_no_internet_are_told_apart() {
        let port = serve("1.1.0", "404 Not Found").await;
        let error = updater_at(port, KEY).check().await.err().unwrap();
        assert_eq!(problem_of(&error), UpdateProblem::NoRelease);

        // Nothing listens here any more.
        let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let error = updater_at(port, KEY).check().await.err().unwrap();
        assert_eq!(problem_of(&error), UpdateProblem::Offline);
    }

    #[cfg(target_os = "macos")]
    mod macos {
        use super::*;
        use std::fs;

        const PROGRAM: &str = "Contents/MacOS/kotha";

        fn installed_app(folder: &Path) -> PathBuf {
            let app = folder.join("Kotha.app");
            fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            fs::write(app.join(PROGRAM), "old version").unwrap();
            app
        }

        fn names_in(folder: &Path) -> Vec<String> {
            fs::read_dir(folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        }

        #[test]
        fn replaces_the_app_and_leaves_nothing_behind() {
            use std::os::unix::fs::PermissionsExt;

            let folder = tempfile::tempdir().unwrap();
            let app = installed_app(folder.path());
            replace_app(&app, PACKAGE).unwrap();

            let program = app.join(PROGRAM);
            assert!(fs::read_to_string(&program)
                .unwrap()
                .contains("new version"));
            assert_ne!(
                fs::metadata(&program).unwrap().permissions().mode() & 0o111,
                0
            );
            assert_eq!(names_in(folder.path()), ["Kotha.app"]);
        }

        #[test]
        fn a_broken_package_leaves_the_old_app() {
            let folder = tempfile::tempdir().unwrap();
            let app = installed_app(folder.path());
            for package in [&PACKAGE[..PACKAGE.len() / 2], b"not a package", b""] {
                assert!(replace_app(&app, package).is_err());
                assert_eq!(
                    fs::read_to_string(app.join(PROGRAM)).unwrap(),
                    "old version"
                );
                assert_eq!(names_in(folder.path()), ["Kotha.app"]);
            }
        }

        /// The updater plugin's own install step accepts such a package.
        #[test]
        fn a_package_without_an_app_leaves_the_old_app() {
            let mut package = tar::Builder::new(flate2::write::GzEncoder::new(
                Vec::new(),
                flate2::Compression::fast(),
            ));
            let mut header = tar::Header::new_gnu();
            header.set_size(5);
            header.set_mode(0o644);
            header.set_cksum();
            package
                .append_data(&mut header, "Other/README.txt", &b"hello"[..])
                .unwrap();
            let package = package.into_inner().unwrap().finish().unwrap();

            let folder = tempfile::tempdir().unwrap();
            let app = installed_app(folder.path());
            let error = replace_app(&app, &package).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
            assert_eq!(
                fs::read_to_string(app.join(PROGRAM)).unwrap(),
                "old version"
            );
            assert_eq!(names_in(folder.path()), ["Kotha.app"]);
        }

        #[test]
        fn a_folder_that_cannot_be_changed_leaves_the_old_app() {
            use std::os::unix::fs::PermissionsExt;

            let folder = tempfile::tempdir().unwrap();
            let app = installed_app(folder.path());
            fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o555)).unwrap();
            let result = replace_app(&app, PACKAGE);
            fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o755)).unwrap();
            assert!(result.is_err());
            assert_eq!(
                fs::read_to_string(app.join(PROGRAM)).unwrap(),
                "old version"
            );
        }

        #[test]
        fn knows_when_kotha_must_be_moved_first() {
            let program = Path::new("/Applications/Kotha.app/Contents/MacOS/kotha");
            let app = bundle_of(program).unwrap();
            assert_eq!(app, Path::new("/Applications/Kotha.app"));
            assert!(!must_move_first(&app));
            assert!(must_move_first(Path::new(
                "/private/var/folders/x/T/AppTranslocation/1234/d/Kotha.app"
            )));
            assert_eq!(bundle_of(Path::new("/src/target/debug/kotha")), None);
        }
    }
}
