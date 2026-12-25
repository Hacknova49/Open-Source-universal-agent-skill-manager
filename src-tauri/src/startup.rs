//! Starting with the computer, hidden in the tray.

use tauri_plugin_autostart::ManagerExt;

/// Passed when the operating system starts UASM at sign-in: stay in the tray.
pub(crate) const HIDDEN: &str = "--hidden";

pub(crate) fn starts_hidden(arguments: &[String]) -> bool {
    arguments.iter().any(|argument| argument == HIDDEN)
}

/// A development build needs its development server, so it must not start by itself.
const AVAILABLE: bool = !cfg!(debug_assertions);

/// Whether UASM starts at sign-in, also after a change in Task Manager. `None` when this
/// build cannot.
#[tauri::command(async)]
pub(crate) fn get_start_at_login(app: tauri::AppHandle) -> Result<Option<bool>, String> {
    if !AVAILABLE {
        return Ok(None);
    }
    app.autolaunch()
        .is_enabled()
        .map(Some)
        .map_err(|error| format!("Could not read the startup setting: {error}"))
}

#[tauri::command(async)]
pub(crate) fn set_start_at_login(
    app: tauri::AppHandle,
    enabled: bool,
) -> Result<Option<bool>, String> {
    if !AVAILABLE {
        return Err("Only the installed version of UASM can start at sign-in".into());
    }
    let startup = app.autolaunch();
    if enabled {
        startup.enable()
    } else {
        startup.disable()
    }
    .map_err(|error| format!("Could not change the startup setting: {error}"))?;
    get_start_at_login(app.clone())
}
