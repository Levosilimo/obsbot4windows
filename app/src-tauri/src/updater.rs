use crate::bridge::BridgeError;
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

fn map_error(error: impl ToString) -> BridgeError {
    BridgeError::new("update", error.to_string())
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, BridgeError> {
    let update = app
        .updater()
        .map_err(map_error)?
        .check()
        .await
        .map_err(map_error)?;
    Ok(update.map(|update| UpdateInfo {
        version: update.version,
        current_version: update.current_version,
        notes: update.body,
        date: update.date.map(|date| date.to_string()),
    }))
}

pub async fn install<F>(app: &AppHandle, before_exit: F) -> Result<(), BridgeError>
where
    F: Fn() + Send + Sync + 'static,
{
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .on_before_exit(move || {
            before_exit();
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(map_error)?;
    let update = updater
        .check()
        .await
        .map_err(map_error)?
        .ok_or_else(|| BridgeError::new("update", "no update is available"))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(map_error)
}
