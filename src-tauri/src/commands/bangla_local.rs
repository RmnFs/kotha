use crate::bangla_local::{self, BanglaLocalModel, BanglaModelInfo};
use tauri::AppHandle;

#[tauri::command]
#[specta::specta]
pub async fn get_bangla_models(app: AppHandle) -> Vec<BanglaModelInfo> {
    bangla_local::list(&app)
}

/// Start downloading a model and return at once. Bangla switches to it when it
/// is ready.
#[tauri::command]
#[specta::specta]
pub async fn download_bangla_model(app: AppHandle, model: BanglaLocalModel) {
    bangla_local::start_download(&app, model);
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_bangla_download(app: AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    bangla_local::cancel_download(&app, model)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_bangla_model(app: AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    // Waits for a running transcription, so keep it off the async workers.
    tauri::async_runtime::spawn_blocking(move || bangla_local::delete(&app, model))
        .await
        .map_err(|error| error.to_string())?
}

/// Run Bangla on this device with a model that is already downloaded.
#[tauri::command]
#[specta::specta]
pub async fn use_bangla_model(app: AppHandle, model: BanglaLocalModel) -> Result<(), String> {
    bangla_local::use_model(&app, model)
}

#[tauri::command]
#[specta::specta]
pub async fn use_bangla_online(app: AppHandle) {
    bangla_local::use_online(&app);
}
