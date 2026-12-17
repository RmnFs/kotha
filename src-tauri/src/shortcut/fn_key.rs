//! What macOS itself does when the Fn (Globe) key is pressed.
//!
//! Kotha only observes Fn, so macOS still runs its own action ("Press 🌐 key
//! to" in Keyboard settings) on every tap. The settings page reads this to
//! warn about the clash. Kotha never changes the system setting.

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

const KEYBOARD_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Type)]
#[serde(rename_all = "snake_case")]
pub enum FnKeyAction {
    DoNothing,
    ChangeInputSource,
    ShowEmoji,
    StartDictation,
    /// Never set by the user, or a value this version does not know. macOS
    /// then picks an action itself, so this still counts as a clash.
    SystemDefault,
}

/// Interpret the `AppleFnUsageType` preference; `None` when it is not set.
fn parse_fn_usage(value: Option<&str>) -> FnKeyAction {
    match value.map(str::trim) {
        Some("0") => FnKeyAction::DoNothing,
        Some("1") => FnKeyAction::ChangeInputSource,
        Some("2") => FnKeyAction::ShowEmoji,
        Some("3") => FnKeyAction::StartDictation,
        _ => FnKeyAction::SystemDefault,
    }
}

/// Read the current macOS Fn key action. Always reads the live value because
/// the user may have just changed it in System Settings.
#[tauri::command]
#[specta::specta]
pub async fn get_fn_key_action() -> Result<FnKeyAction, String> {
    if !cfg!(target_os = "macos") {
        return Ok(FnKeyAction::DoNothing);
    }
    tauri::async_runtime::spawn_blocking(|| {
        let output = std::process::Command::new("/usr/bin/defaults")
            .args(["read", "com.apple.HIToolbox", "AppleFnUsageType"])
            .output()
            .map_err(|e| format!("Failed to read the Fn key setting: {e}"))?;
        // `defaults` exits with an error when the preference is not set.
        let value = output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned());
        Ok(parse_fn_usage(value.as_deref()))
    })
    .await
    .map_err(|e| format!("Failed to read the Fn key setting: {e}"))?
}

/// Open the macOS Keyboard settings, where the Fn key action is chosen.
#[tauri::command]
#[specta::specta]
pub fn open_keyboard_settings(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(KEYBOARD_SETTINGS_URL, None::<String>)
        .map_err(|e| format!("Failed to open Keyboard settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_map_to_their_action() {
        for (value, action) in [
            ("0\n", FnKeyAction::DoNothing),
            ("1\n", FnKeyAction::ChangeInputSource),
            ("2\n", FnKeyAction::ShowEmoji),
            ("3\n", FnKeyAction::StartDictation),
        ] {
            assert_eq!(parse_fn_usage(Some(value)), action);
        }
    }

    #[test]
    fn unset_or_unknown_values_are_the_system_default() {
        for value in [None, Some(""), Some("9"), Some("text")] {
            assert_eq!(parse_fn_usage(value), FnKeyAction::SystemDefault);
        }
    }
}
