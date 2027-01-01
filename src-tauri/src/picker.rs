//! A small search window over the app the user is in. It types the command of the chosen
//! skill or group into that app, so not every skill needs its own shortcut.

use super::*;

const LABEL: &str = "picker";
const TITLE: &str = "UASM skill picker";
const SIZE: (f64, f64) = (560.0, 420.0);

/// The window that was in front when the picker opened.
static TARGET: Mutex<Option<typing::FocusedWindow>> = Mutex::new(None);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickerItem {
    /// A skill ID, or a group as it is stored for shortcuts.
    pub(crate) target: String,
    pub(crate) name: String,
    pub(crate) detail: String,
    pub(crate) group: bool,
    /// Something can be typed: it is active in the agent.
    pub(crate) active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickerState {
    pub(crate) agent_name: String,
    /// Off when the agent is only the default for windows that UASM does not know.
    pub(crate) recognized: bool,
    pub(crate) items: Vec<PickerItem>,
}

pub(crate) fn is_picker(window: &typing::FocusedWindow) -> bool {
    window.own && window.title == TITLE
}

fn target() -> Result<typing::FocusedWindow, String> {
    TARGET
        .lock()
        .ok()
        .and_then(|target| target.clone())
        .ok_or_else(|| "Click into the chat of an agent first, then open the picker".into())
}

/// What can be typed into `window`: active skills and groups first, groups before skills.
pub(crate) fn picker_state(window: &typing::FocusedWindow) -> Result<PickerState, String> {
    let commands = typing::Commands::load(window)?;
    let mut items = Vec::new();
    for group in &commands.groups {
        let target = format!("{}{}", typing::GROUP_TARGET, group.id);
        let names = commands
            .skills
            .iter()
            .filter(|skill| group.skill_ids.contains(&skill.id))
            .map(|skill| skill.name.as_str())
            .collect::<Vec<_>>();
        items.push(PickerItem {
            active: commands.can_type(&target),
            target,
            name: group.name.clone(),
            detail: names.join(", "),
            group: true,
        });
    }
    let mut skills = commands.skills.iter().collect::<Vec<_>>();
    skills.sort_by_key(|skill| skill.name.to_lowercase());
    for skill in skills {
        items.push(PickerItem {
            target: skill.id.clone(),
            name: skill.name.clone(),
            detail: skill.description.clone(),
            group: false,
            active: commands.can_type(&skill.id),
        });
    }
    // Stable, so groups and names keep their order.
    items.sort_by_key(|item| !item.active);
    Ok(PickerState {
        agent_name: commands
            .agent("")
            .map(|agent| agent.name.clone())
            .unwrap_or_default(),
        recognized: commands.window_agent.is_some(),
        items,
    })
}

/// Shows the picker over `window`, or closes it when it is already the window in front.
pub(crate) fn toggle_picker<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    window: &typing::FocusedWindow,
) -> Result<(), String> {
    if is_picker(window) {
        return close_picker(app.clone());
    }
    *TARGET.lock().map_err(|error| error.to_string())? = Some(window.clone());
    let picker = match app.get_webview_window(LABEL) {
        Some(picker) => {
            picker
                .emit_to(LABEL, "uasm://picker-open", ())
                .map_err(|error| error.to_string())?;
            picker
        }
        // Created on first use; most of its cost is a second web view.
        None => tauri::WebviewWindowBuilder::new(
            app,
            LABEL,
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title(TITLE)
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?,
    };
    if let Some(position) = position_over(app, window) {
        let _ = picker.set_position(position);
    }
    picker.show().map_err(|error| error.to_string())?;
    picker.set_focus().map_err(|error| error.to_string())
}

/// Centred over the window, a little above its middle, and inside its monitor.
fn position_over<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    window: &typing::FocusedWindow,
) -> Option<tauri::PhysicalPosition<i32>> {
    let (left, top, right, bottom) = typing::window_area(window)?;
    let (x, y) = ((left + right) / 2, (top + bottom) / 2);
    let monitor = app.monitor_from_point(x.into(), y.into()).ok()??;
    let scale = monitor.scale_factor();
    let (width, height) = ((SIZE.0 * scale) as i32, (SIZE.1 * scale) as i32);
    let (start, size) = (monitor.position(), monitor.size());
    let inside = |value: i32, start: i32, room: u32, length: i32| {
        value.min(start + room as i32 - length).max(start)
    };
    Some(tauri::PhysicalPosition::new(
        inside(x - width / 2, start.x, size.width, width),
        inside(y - height * 2 / 3, start.y, size.height, height),
    ))
}

/// Closes the picker when the user clicks into another window.
pub(crate) fn picker_lost_focus<R: tauri::Runtime>(window: &tauri::Window<R>) {
    if window.label() != LABEL {
        return;
    }
    let window = window.clone();
    std::thread::spawn(move || {
        // The focus also moves for a moment between the window and its web view.
        std::thread::sleep(std::time::Duration::from_millis(150));
        if !is_picker(&typing::focused_window()) {
            let _ = window.hide();
        }
    });
}

#[tauri::command(async)]
pub(crate) fn get_picker() -> Result<PickerState, String> {
    picker_state(&target()?)
}

/// Types the command of a skill or group into the window the picker was opened over.
#[tauri::command(async)]
pub(crate) fn pick_skill<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    target: String,
) -> Result<(), String> {
    let window = self::target()?;
    let text = typing::text_for(&target, &window)?;
    // Enter chose the skill. While it is held it repeats, and in the chat that would send
    // the message, so the chat gets the keyboard only afterwards.
    typing::wait_for_released_keys()?;
    typing::bring_to_front(&window)?;
    hide(&app);
    if let Err(problem) = typing::type_into(&window, &text) {
        let _ = app.emit("uasm://shortcut-problem", problem);
        show_main(&app);
    }
    Ok(())
}

/// Closes the picker and gives the keyboard back to the app it was opened over.
#[tauri::command(async)]
pub(crate) fn close_picker<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), String> {
    // Escape, too, means something in a chat: it can stop the agent.
    let _ = typing::wait_for_released_keys();
    if let Ok(window) = target() {
        let _ = typing::bring_to_front(&window);
    }
    hide(&app);
    Ok(())
}

fn hide<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(picker) = app.get_webview_window(LABEL) {
        let _ = picker.hide();
    }
}
