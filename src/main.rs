#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod project_commands;
mod versions;
use devpanel::{Distro, Snapshot};
#[tauri::command]
async fn inventory(kind: String, name: String) -> Result<Snapshot, &'static str> {
    tauri::async_runtime::spawn_blocking(move || devpanel::inspect(&kind, &name))
        .await
        .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn distributions() -> Result<Vec<Distro>, &'static str> {
    tauri::async_runtime::spawn_blocking(devpanel::distros)
        .await
        .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn terminal(name: String) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || devpanel::open_terminal(&name))
        .await
        .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn operate(
    kind: String,
    name: String,
    section: String,
    item: String,
    action: String,
) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        devpanel::operate(&kind, &name, &section, &item, &action)
    })
    .await
    .map_err(|_| "unavailable")?
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            versions::release_info,
            versions::release_task,
            project_commands::project_action,
            operate,
            inventory,
            distributions,
            terminal
        ])
        .run(tauri::generate_context!())
        .expect("DevPanel failed to start / DevPanel 无法启动");
}
