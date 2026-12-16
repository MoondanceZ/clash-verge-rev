use super::CmdResult;

#[derive(serde::Serialize, specta::Type)]
#[serde(transparent)]
pub struct TrafficSnapshot(#[specta(type = crate::ipc::JsonValue)] serde_json::Value);

#[tauri::command]
#[specta::specta]
pub async fn read_traffic_history(name: String) -> CmdResult<TrafficSnapshot> {
    #[cfg(windows)]
    {
        use super::StringifyErr as _;
        tauri::async_runtime::spawn_blocking(move || crate::core::traffic::read(&name))
            .await
            .stringify_err()?
            .map(TrafficSnapshot)
            .stringify_err()
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Ok(TrafficSnapshot(serde_json::Value::Null))
    }
}
