use crate::bangla_local::BanglaLocalEngine;
use crate::managers::history::{HistoryEntry, HistoryManager};
use crate::managers::model::ModelManager;
use crate::managers::transcription::TranscriptionManager;
use crate::settings;
use crate::tray_i18n::get_tray_translations;
use log::{debug, error, info, warn};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIcon;
use tauri::{AppHandle, Manager, Theme};
use tauri_plugin_clipboard_manager::ClipboardExt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayIconState {
    Idle,
    Recording,
    Transcribing,
}

/// Tauri managed state holding the last icon state set via `change_tray_icon`.
pub struct CurrentTrayIconState(pub Mutex<TrayIconState>);

impl CurrentTrayIconState {
    pub fn new() -> Self {
        Self(Mutex::new(TrayIconState::Idle))
    }

    pub fn get(&self) -> TrayIconState {
        *self.0.lock().unwrap()
    }

    fn set(&self, state: TrayIconState) {
        *self.0.lock().unwrap() = state;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppTheme {
    Dark,
    Light,
    Colored, // Full-color app tile for Linux
}

/// True for states macOS should draw in its own menu bar color. Recording keeps
/// its red wave, so it is drawn as it is.
fn is_template(state: TrayIconState) -> bool {
    state != TrayIconState::Recording
}

/// The look of the macOS menu bar itself. It can differ from both the system
/// theme (it follows the wallpaper) and the app's own theme setting.
#[cfg(target_os = "macos")]
fn macos_menu_bar_theme(tray: &TrayIcon) -> Option<AppTheme> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    };
    use objc2_foundation::NSArray;

    tray.with_inner_tray_icon(|inner| {
        let button = inner.ns_status_item()?.button(MainThreadMarker::new()?)?;
        // SAFETY: AppKit's appearance names are constant strings.
        let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let best = button
            .effectiveAppearance()
            .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))?;
        Some(if best.isEqualToString(dark) {
            AppTheme::Dark
        } else {
            AppTheme::Light
        })
    })
    .ok()
    .flatten()
}

/// Gets the current app theme, with Linux defaulting to Colored theme
///
/// Main thread only once the tray exists; see `update_on_main_thread`.
pub fn get_current_theme(app: &AppHandle) -> AppTheme {
    if cfg!(target_os = "linux") {
        // On Linux, always use the colored theme
        AppTheme::Colored
    } else {
        // On Windows the tray icon sits on the taskbar, which follows the
        // *system* theme (SystemUsesLightTheme), not the app theme. With the
        // "Custom" personalization mode the two can differ (e.g. dark taskbar
        // + light apps), and the window theme would pick an icon that is
        // invisible against the taskbar.
        #[cfg(target_os = "windows")]
        if let Some(theme) = windows_taskbar_theme() {
            return theme;
        }

        // The tray does not exist yet when its first icon is chosen; macOS
        // recolors that one anyway.
        #[cfg(target_os = "macos")]
        if let Some(theme) = app
            .try_state::<TrayIcon>()
            .and_then(|tray| macos_menu_bar_theme(&tray))
        {
            return theme;
        }

        // On other platforms, map system theme to our app theme
        if let Some(main_window) = app.get_webview_window("main") {
            match main_window.theme().unwrap_or(Theme::Dark) {
                Theme::Light => AppTheme::Light,
                Theme::Dark => AppTheme::Dark,
                _ => AppTheme::Dark, // Default fallback
            }
        } else {
            AppTheme::Dark
        }
    }
}

/// Reads the Windows taskbar theme from the registry.
///
/// Returns None if the value is missing (older Windows 10 builds default to a
/// dark taskbar there, but falling back to the window theme is safer than
/// guessing).
#[cfg(target_os = "windows")]
fn windows_taskbar_theme() -> Option<AppTheme> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let personalize = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .ok()?;
    let system_uses_light: u32 = personalize.get_value("SystemUsesLightTheme").ok()?;
    Some(if system_uses_light == 1 {
        AppTheme::Light
    } else {
        AppTheme::Dark
    })
}

/// Raised when a Bangla run fails because of a setup problem (missing or
/// rejected key, invalid model). Process memory only: cleared when a Bangla
/// setting is saved, when a Bangla run succeeds, or when the app restarts.
static BANGLA_SETUP_WARNING: AtomicBool = AtomicBool::new(false);

pub fn bangla_setup_warning_active() -> bool {
    BANGLA_SETUP_WARNING.load(Ordering::SeqCst)
}

/// Raise or clear the Bangla setup warning, refreshing the tray only when the
/// value actually changes.
pub fn set_bangla_setup_warning(app: &AppHandle, active: bool) {
    if BANGLA_SETUP_WARNING.swap(active, Ordering::SeqCst) != active {
        refresh_tray_icon(app);
    }
}

/// True while any tray warning (macOS Secure Input or Bangla setup) is active.
fn tray_warning_active(app: &AppHandle) -> bool {
    crate::secure_input::tray_warning_active(app) || bangla_setup_warning_active()
}

/// Gets the appropriate icon path for the given theme and state.
///
/// `warning` overlays a badge on the idle icon while keyboard shortcuts are
/// blocked (macOS Secure Input) or Bangla setup needs attention;
/// recording/transcribing states keep their normal icons so in-flight
/// activity stays recognizable.
pub fn get_icon_path(theme: AppTheme, state: TrayIconState, warning: bool) -> &'static str {
    if warning && state == TrayIconState::Idle {
        return match theme {
            AppTheme::Dark => "resources/tray_idle_warning.png",
            AppTheme::Light => "resources/tray_idle_warning_dark.png",
            // The colored (Linux) theme has no warning artwork; the tray
            // menu item still reports the warning there.
            AppTheme::Colored => "resources/kotha.png",
        };
    }
    match (theme, state) {
        // Dark theme uses light icons
        (AppTheme::Dark, TrayIconState::Idle) => "resources/tray_idle.png",
        (AppTheme::Dark, TrayIconState::Recording) => "resources/tray_recording.png",
        (AppTheme::Dark, TrayIconState::Transcribing) => "resources/tray_transcribing.png",
        // Light theme uses dark icons
        (AppTheme::Light, TrayIconState::Idle) => "resources/tray_idle_dark.png",
        (AppTheme::Light, TrayIconState::Recording) => "resources/tray_recording_dark.png",
        (AppTheme::Light, TrayIconState::Transcribing) => "resources/tray_transcribing_dark.png",
        // Colored theme uses the app tile (for Linux)
        (AppTheme::Colored, TrayIconState::Idle) => "resources/kotha.png",
        (AppTheme::Colored, TrayIconState::Recording) => "resources/recording.png",
        (AppTheme::Colored, TrayIconState::Transcribing) => "resources/transcribing.png",
    }
}

/// Runs a tray update as one step on the main thread, without waiting for it.
///
/// Every tray update must go through here. `TrayIcon` holds an `Rc`, and each of
/// its methods clones it on the calling thread, so using it from two threads at
/// once can free the icon while it is still in use and crash the app.
fn update_on_main_thread(app: &AppHandle, update: impl FnOnce(&AppHandle) + Send + 'static) {
    let app_for_update = app.clone();
    if let Err(err) = app.run_on_main_thread(move || update(&app_for_update)) {
        error!("Failed to schedule a tray update: {err}");
    }
}

pub fn change_tray_icon(app: &AppHandle, icon: TrayIconState) {
    app.state::<CurrentTrayIconState>().set(icon);
    refresh_tray_icon(app);
}

/// Re-applies the last known tray state, for example when only the theme or a
/// warning changed. The state is read when the update runs, so updates queued by
/// different threads always end on the latest one.
pub fn refresh_tray_icon(app: &AppHandle) {
    update_on_main_thread(app, |app| {
        apply_tray_icon(app, app.state::<CurrentTrayIconState>().get());
    });
}

pub fn update_tray_menu(app: &AppHandle) {
    update_on_main_thread(app, apply_tray_menu);
}

/// Main thread only; see `update_on_main_thread`.
fn apply_tray_icon(app: &AppHandle, icon: TrayIconState) {
    let Some(tray) = app.try_state::<TrayIcon>() else {
        return;
    };
    let theme = get_current_theme(app);
    let warning = tray_warning_active(app);
    let icon_path = get_icon_path(theme, icon, warning);

    let icon_started = std::time::Instant::now();
    if let Err(err) = load_tray_icon(
        app.path()
            .resolve(icon_path, tauri::path::BaseDirectory::Resource),
    )
    .and_then(|image| tray.set_icon_with_as_template(Some(image), is_template(icon)))
    {
        error!("Failed to update tray icon '{icon_path}': {err}");
    }
    let icon_elapsed = icon_started.elapsed();

    // Update menu based on state
    let menu_started = std::time::Instant::now();
    apply_tray_menu(app);
    debug!(
        "tray icon change ({:?}): icon={} set_icon={:?} menu={:?}",
        icon,
        icon_path,
        icon_elapsed,
        menu_started.elapsed()
    );
}

fn load_tray_icon(resolved_icon_path: tauri::Result<PathBuf>) -> tauri::Result<Image<'static>> {
    let resolved_icon_path = resolved_icon_path?;
    Image::from_path(&resolved_icon_path).map(Image::to_owned)
}

pub fn tray_tooltip() -> String {
    version_label()
}

fn version_label() -> String {
    if cfg!(debug_assertions) {
        format!("Kotha v{} (Dev)", env!("CARGO_PKG_VERSION"))
    } else {
        format!("Kotha v{}", env!("CARGO_PKG_VERSION"))
    }
}

/// Main thread only; see `update_on_main_thread`.
fn apply_tray_menu(app: &AppHandle) {
    let Some(tray) = app.try_state::<TrayIcon>() else {
        return;
    };
    let state = app.state::<CurrentTrayIconState>().get();
    let settings = settings::get_settings(app);
    let strings = get_tray_translations();

    // Secure Input warning entry (macOS): clicking opens the settings window
    // where the full warning banner explains the situation. Locales that
    // haven't translated the key yet get the English string rather than a
    // blank menu item (build.rs emits "" for missing keys).
    let secure_input_warning = crate::secure_input::tray_warning_active(app).then(|| {
        let label = if strings.secure_input_warning.is_empty() {
            get_tray_translations().secure_input_warning
        } else {
            strings.secure_input_warning.clone()
        };
        MenuItem::with_id(app, "secure_input_warning", &label, true, None::<&str>)
            .expect("failed to create secure input warning item")
    });

    // Bangla setup warning: clicking opens the Bangla settings page.
    let bangla_setup_warning = bangla_setup_warning_active().then(|| {
        MenuItem::with_id(
            app,
            "bangla_setup_warning",
            &strings.bangla_setup_warning,
            true,
            None::<&str>,
        )
        .expect("failed to create Bangla setup warning item")
    });

    // Platform-specific accelerators
    #[cfg(target_os = "macos")]
    let (settings_accelerator, quit_accelerator) = (Some("Cmd+,"), Some("Cmd+Q"));
    #[cfg(not(target_os = "macos"))]
    let (settings_accelerator, quit_accelerator) = (Some("Ctrl+,"), Some("Ctrl+Q"));

    // Create common menu items
    let version_label = version_label();
    let version_i = MenuItem::with_id(app, "version", &version_label, false, None::<&str>)
        .expect("failed to create version item");
    let settings_i = MenuItem::with_id(
        app,
        "settings",
        &strings.settings,
        true,
        settings_accelerator,
    )
    .expect("failed to create settings item");
    let copy_last_transcript_i = MenuItem::with_id(
        app,
        "copy_last_transcript",
        &strings.copy_last_transcript,
        true,
        None::<&str>,
    )
    .expect("failed to create copy last transcript item");
    let model_loaded = app.state::<Arc<TranscriptionManager>>().is_model_loaded()
        || app
            .try_state::<Arc<BanglaLocalEngine>>()
            .is_some_and(|engine| engine.is_loaded());
    let check_updates_i = MenuItem::with_id(
        app,
        "check_updates",
        if crate::updates::is_available(app) {
            &strings.update_available
        } else {
            &strings.check_updates
        },
        true,
        None::<&str>,
    )
    .expect("failed to create check for updates item");
    let quit_i = MenuItem::with_id(app, "quit", &strings.quit, true, quit_accelerator)
        .expect("failed to create quit item");
    let separator = || PredefinedMenuItem::separator(app).expect("failed to create separator");

    // Build model submenu — label is the active model name
    let model_manager = app.state::<Arc<ModelManager>>();
    let models = model_manager.get_available_models();
    // Nothing is ticked while English runs online. Choosing a model then moves
    // English back to this device.
    let current_model_id = match settings.english_engine {
        settings::EnglishEngine::OnDevice => settings.selected_model.as_str(),
        settings::EnglishEngine::Online => "",
    };

    let mut downloaded: Vec<_> = models.into_iter().filter(|m| m.is_downloaded).collect();
    downloaded.sort_by(|a, b| a.name.cmp(&b.name));

    let submenu_label = downloaded
        .iter()
        .find(|m| m.id == current_model_id)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| strings.model.clone());

    let model_submenu = {
        let submenu = Submenu::with_id(app, "model_submenu", &submenu_label, true)
            .expect("failed to create model submenu");

        for model in &downloaded {
            let is_active = model.id == current_model_id;
            let item_id = format!("model_select:{}", model.id);
            let item =
                CheckMenuItem::with_id(app, &item_id, &model.name, true, is_active, None::<&str>)
                    .expect("failed to create model item");
            let _ = submenu.append(&item);
        }

        submenu
    };

    let unload_model_i = MenuItem::with_id(
        app,
        "unload_model",
        &strings.unload_model,
        model_loaded,
        None::<&str>,
    )
    .expect("failed to create unload model item");

    let menu = match state {
        TrayIconState::Recording | TrayIconState::Transcribing => {
            let cancel_i = MenuItem::with_id(app, "cancel", &strings.cancel, true, None::<&str>)
                .expect("failed to create cancel item");
            Menu::with_items(
                app,
                &[
                    &version_i,
                    &separator(),
                    &cancel_i,
                    &separator(),
                    &copy_last_transcript_i,
                    &separator(),
                    &settings_i,
                    &check_updates_i,
                    &separator(),
                    &quit_i,
                ],
            )
            .expect("failed to create menu")
        }
        TrayIconState::Idle => Menu::with_items(
            app,
            &[
                &version_i,
                &separator(),
                &copy_last_transcript_i,
                &separator(),
                &model_submenu,
                &unload_model_i,
                &separator(),
                &settings_i,
                &check_updates_i,
                &separator(),
                &quit_i,
            ],
        )
        .expect("failed to create menu"),
    };

    // Both layouts start with [version, separator, ...]; slot each warning in
    // right below the version line so it's the first actionable thing seen.
    let mut tooltip = version_label;
    for warning_item in [bangla_setup_warning, secure_input_warning]
        .into_iter()
        .flatten()
    {
        let _ = menu.insert(&warning_item, 2);
        let _ = menu.insert(&separator(), 3);
        tooltip = format!("{} — {}", tooltip, warning_item.text().unwrap_or_default());
    }

    let _ = tray.set_menu(Some(menu));
    let _ = tray.set_tooltip(Some(tooltip));
}

fn last_transcript_text(entry: &HistoryEntry) -> &str {
    entry
        .post_processed_text
        .as_deref()
        .unwrap_or(&entry.transcription_text)
}

pub fn set_tray_visibility(app: &AppHandle, visible: bool) {
    update_on_main_thread(app, move |app| {
        let Some(tray) = app.try_state::<TrayIcon>() else {
            return;
        };
        if let Err(e) = tray.set_visible(visible) {
            error!("Failed to set tray visibility: {}", e);
        } else {
            info!("Tray visibility set to: {}", visible);
        }
    });
}

pub fn copy_last_transcript(app: &AppHandle) {
    let history_manager = app.state::<Arc<HistoryManager>>();
    let entry = match history_manager.get_latest_completed_entry() {
        Ok(Some(entry)) => entry,
        Ok(None) => {
            warn!("No completed transcription history entries available for tray copy.");
            return;
        }
        Err(err) => {
            error!(
                "Failed to fetch last completed transcription entry: {}",
                err
            );
            return;
        }
    };

    let text = last_transcript_text(&entry);
    if text.trim().is_empty() {
        warn!("Last completed transcription is empty; skipping tray copy.");
        return;
    }

    if let Err(err) = app.clipboard().write_text(text) {
        error!("Failed to copy last transcript to clipboard: {}", err);
        return;
    }

    info!("Copied last transcript to clipboard via tray.");
}

#[cfg(test)]
mod tests {
    use super::{
        get_icon_path, is_template, last_transcript_text, load_tray_icon, AppTheme, TrayIconState,
    };
    use crate::managers::history::HistoryEntry;

    fn build_entry(transcription: &str, post_processed: Option<&str>) -> HistoryEntry {
        HistoryEntry {
            id: 1,
            file_name: "kotha-1.wav".to_string(),
            timestamp: 0,
            saved: false,
            title: "Recording".to_string(),
            transcription_text: transcription.to_string(),
            post_processed_text: post_processed.map(|text| text.to_string()),
            post_process_prompt: None,
            post_process_requested: false,
            is_bangla: false,
        }
    }

    #[test]
    fn uses_post_processed_text_when_available() {
        let entry = build_entry("raw", Some("processed"));
        assert_eq!(last_transcript_text(&entry), "processed");
    }

    #[test]
    fn falls_back_to_raw_transcription() {
        let entry = build_entry("raw", None);
        assert_eq!(last_transcript_text(&entry), "raw");
    }

    #[test]
    fn every_tray_icon_exists_and_loads() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for theme in [AppTheme::Dark, AppTheme::Light, AppTheme::Colored] {
            for state in [
                TrayIconState::Idle,
                TrayIconState::Recording,
                TrayIconState::Transcribing,
            ] {
                for warning in [false, true] {
                    let path = root.join(get_icon_path(theme.clone(), state, warning));
                    assert!(load_tray_icon(Ok(path.clone())).is_ok(), "{path:?}");
                }
            }
        }
    }

    #[test]
    fn only_the_recording_icon_keeps_its_colors() {
        assert!(!is_template(TrayIconState::Recording));
        assert!(is_template(TrayIconState::Idle));
        assert!(is_template(TrayIconState::Transcribing));
    }

    #[test]
    fn tray_icon_resolution_failure_is_returned_instead_of_panicking() {
        assert!(load_tray_icon(Err(tauri::Error::UnknownPath)).is_err());
    }

    #[test]
    fn tray_icon_returns_err_when_file_does_not_exist() {
        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let missing = dir.path().join("does_not_exist.png");
        assert!(load_tray_icon(Ok(missing)).is_err());
    }
}
