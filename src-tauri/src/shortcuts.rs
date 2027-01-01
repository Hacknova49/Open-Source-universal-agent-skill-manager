//! Global keyboard shortcuts.

use super::*;

pub(crate) const DEFAULT_LAUNCHER_ACCELERATOR: &str = "Ctrl+Shift+Space";

pub(crate) fn normalize_accelerator(accelerator: &str) -> String {
    accelerator
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

pub(crate) fn configured_launcher_accelerator() -> Result<String, String> {
    let conn = db()?;
    let configured = conn.query_row(
        "SELECT value FROM settings WHERE key='launcher_accelerator'",
        [],
        |row| row.get::<_, String>(0),
    );
    match configured {
        Ok(value) => Ok(value),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(DEFAULT_LAUNCHER_ACCELERATOR.to_string()),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn handle_shortcut<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    shortcut: Shortcut,
    event: tauri_plugin_global_shortcut::ShortcutEvent,
) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let window = typing::focused_window();
        if let Ok(mut last) = LAST_ACTIVE.lock() {
            *last = Some(active_agent_in(&window));
        }
        run_shortcut(&app, &shortcut, &window);
    });
}

/// A global shortcut takes its keys away from every other application, so typing keys
/// need Ctrl, Alt, or the Windows key. Function keys can be used alone.
pub(crate) fn validate_accelerator(accelerator: &str) -> Result<(), String> {
    let shortcut = accelerator
        .parse::<Shortcut>()
        .map_err(|error| format!("Invalid keyboard shortcut: {error}"))?;
    let function_key = shortcut
        .key
        .to_string()
        .strip_prefix('F')
        .is_some_and(|number| number.parse::<u8>().is_ok());
    if function_key
        || shortcut
            .mods
            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
    {
        let everyday = [
            Code::KeyA,
            Code::KeyC,
            Code::KeyS,
            Code::KeyV,
            Code::KeyX,
            Code::KeyY,
            Code::KeyZ,
        ];
        if shortcut.mods == Modifiers::CONTROL && everyday.contains(&shortcut.key) {
            return Err(
                "Every app needs this shortcut for itself, for example to copy. Add Alt or Shift, for example Ctrl+Alt+C".into(),
            );
        }
        Ok(())
    } else {
        Err("Include Ctrl, Alt, or the Windows key in the shortcut, for example Ctrl+Alt+K".into())
    }
}

/// Compares parsed shortcuts, because the plugin formats them differently from
/// user input ("shift+control+Space" for "Ctrl+Shift+Space").
pub(crate) fn is_same_shortcut(accelerator: &str, triggered: &Shortcut) -> bool {
    accelerator
        .parse::<Shortcut>()
        .is_ok_and(|shortcut| shortcut == *triggered)
}

pub(crate) fn skill_for_shortcut(
    conn: &Connection,
    triggered: &Shortcut,
) -> Result<Option<String>, String> {
    let mut statement = conn
        .prepare("SELECT skill_id, accelerator FROM shortcut_bindings")
        .map_err(|error| error.to_string())?;
    let bindings = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(bindings
        .into_iter()
        .find(|(_, accelerator)| is_same_shortcut(accelerator, triggered))
        .map(|(skill_id, _)| skill_id))
}

/// Opens the launcher, or types the command of the shortcut's skill or group into `window`.
fn run_shortcut<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    triggered: &Shortcut,
    window: &typing::FocusedWindow,
) {
    let is_launcher = configured_launcher_accelerator()
        .is_ok_and(|launcher| is_same_shortcut(&launcher, triggered));
    let types = db().and_then(|conn| types_commands(&conn)).unwrap_or(false);
    // Over another app the picker types the choice there; in UASM the launcher opens.
    if is_launcher && types && (!window.own || picker::is_picker(window)) {
        match picker::toggle_picker(app, window) {
            Ok(()) => return,
            Err(error) => eprintln!("Could not open the skill picker: {error}"),
        }
    }
    let skill_id = if is_launcher {
        String::new()
    } else {
        match db().and_then(|conn| skill_for_shortcut(&conn, triggered)) {
            Ok(Some(skill_id)) => skill_id,
            Ok(None) => return,
            Err(error) => {
                eprintln!("Could not look up the skill shortcut: {error}");
                return;
            }
        }
    };
    let is_group = skill_id.starts_with(typing::GROUP_TARGET);
    if !skill_id.is_empty() && !window.own && types {
        let typed =
            typing::text_for(&skill_id, window).and_then(|text| typing::type_into(window, &text));
        match typed {
            Ok(()) => return,
            Err(problem) => {
                let _ = app.emit("uasm://shortcut-problem", problem);
            }
        }
    } else if is_group {
        let problem = if window.own {
            "Click into the chat of an agent first, then press the shortcut of the group."
        } else {
            "Shortcuts of groups only work while typing into the active app is on."
        };
        let _ = app.emit("uasm://shortcut-problem", problem);
    }
    if !is_group {
        let _ = app.emit("uasm://launcher-open", skill_id);
    }
    show_main(app);
}

/// The agents the user chose for single skills, by skill ID.
pub(crate) fn chosen_agents(conn: &Connection) -> Result<HashMap<String, String>, String> {
    let mut statement = conn
        .prepare("SELECT skill_id, agent_id FROM invocation_profiles")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// The agent for windows that UASM does not recognize: the user's choice, or an installed one.
pub(crate) fn default_agent_id(conn: &Connection, agents: &[Agent]) -> Result<String, String> {
    let configured: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key='default_agent_id'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    Ok(configured
        .filter(|id| agents.iter().any(|agent| &agent.id == id && agent.detected))
        .or_else(|| {
            agents
                .iter()
                .find(|agent| agent.detected)
                .or_else(|| agents.first())
                .map(|agent| agent.id.clone())
        })
        .unwrap_or_default())
}

/// On unless the user turned it off.
fn types_commands(conn: &Connection) -> Result<bool, String> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key='shortcut_typing'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    Ok(typing::SUPPORTED && value.as_deref() != Some("off"))
}

#[tauri::command]
pub(crate) fn set_shortcut_typing<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    enabled: bool,
) -> Result<ShortcutSettings, String> {
    db()?
        .execute(
            "INSERT INTO settings(key, value) VALUES ('shortcut_typing', ?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [if enabled { "on" } else { "off" }],
        )
        .map_err(|error| error.to_string())?;
    shortcut_settings(&app)
}

#[tauri::command]
pub(crate) fn shortcut_settings<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<ShortcutSettings, String> {
    let conn = db()?;
    let launcher_accelerator = configured_launcher_accelerator()?;
    let manager = app.global_shortcut();
    let launcher_registered = manager.is_registered(launcher_accelerator.as_str());
    let agents = detect_agents()?;
    let default_agent_id = default_agent_id(&conn, &agents)?;
    let mut statement = conn
        .prepare("SELECT skill_id, accelerator FROM shortcut_bindings ORDER BY skill_id")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok(SkillShortcut {
                skill_id: row.get(0)?,
                accelerator: row.get(1)?,
                registered: false,
            })
        })
        .map_err(|error| error.to_string())?;
    let mut skill_shortcuts = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    for shortcut in &mut skill_shortcuts {
        shortcut.registered = manager.is_registered(shortcut.accelerator.as_str());
    }
    Ok(ShortcutSettings {
        launcher_accelerator,
        launcher_registered,
        default_agent_id,
        skill_shortcuts,
        types_commands: types_commands(&conn)?,
        typing_supported: typing::SUPPORTED,
        skill_agent_targets: chosen_agents(&conn)?,
    })
}

#[tauri::command]
pub(crate) fn get_shortcut_settings<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<ShortcutSettings, String> {
    shortcut_settings(&app)
}

#[tauri::command]
pub(crate) fn set_default_agent<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    agent_id: String,
) -> Result<ShortcutSettings, String> {
    if !detect_agents()?.iter().any(|agent| agent.id == agent_id) {
        return Err("Choose a supported coding agent".into());
    }
    db()?
        .execute(
            "INSERT INTO settings(key, value) VALUES ('default_agent_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [&agent_id],
        )
        .map_err(|error| error.to_string())?;
    shortcut_settings(&app)
}

#[tauri::command]
pub(crate) fn set_skill_agent_target<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    skill_id: String,
    agent_id: String,
) -> Result<ShortcutSettings, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    if !scan_central_skills(&skills_root(&storage))?
        .iter()
        .any(|skill| skill.id == skill_id)
    {
        return Err("The selected skill is not in central storage".into());
    }
    if !agent_id.is_empty() && !detect_agents()?.iter().any(|agent| agent.id == agent_id) {
        return Err("Choose a supported coding agent".into());
    }
    let conn = db()?;
    if agent_id.is_empty() {
        conn.execute(
            "DELETE FROM invocation_profiles WHERE skill_id=?1",
            [&skill_id],
        )
        .map_err(|error| error.to_string())?;
    } else {
        conn.execute(
            "INSERT INTO invocation_profiles(skill_id, agent_id) VALUES (?1, ?2)
             ON CONFLICT(skill_id) DO UPDATE SET agent_id=excluded.agent_id",
            params![skill_id, agent_id],
        )
        .map_err(|error| error.to_string())?;
    }
    shortcut_settings(&app)
}

#[tauri::command]
pub(crate) fn set_launcher_shortcut<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    accelerator: String,
) -> Result<ShortcutSettings, String> {
    let accelerator = accelerator.trim().to_string();
    if accelerator.is_empty() {
        return Err("Enter a keyboard shortcut".to_string());
    }
    validate_accelerator(&accelerator)?;
    let previous = configured_launcher_accelerator()?;
    if normalize_accelerator(&previous) == normalize_accelerator(&accelerator) {
        return shortcut_settings(&app);
    }
    let conn = db()?;
    let conflict: Option<String> = conn
        .query_row(
            "SELECT skill_id FROM shortcut_bindings WHERE lower(replace(accelerator, ' ', ''))=?1",
            [normalize_accelerator(&accelerator)],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if conflict.is_some() {
        return Err("That shortcut is already assigned to a skill or group".to_string());
    }

    let manager = app.global_shortcut();
    manager
        .register(accelerator.as_str())
        .map_err(|error| format!("Could not register shortcut: {error}"))?;
    if manager.is_registered(previous.as_str()) {
        if let Err(error) = manager.unregister(previous.as_str()) {
            let _ = manager.unregister(accelerator.as_str());
            return Err(format!(
                "Could not replace the previous launcher shortcut: {error}"
            ));
        }
    }
    let save_result = conn.execute(
        "INSERT INTO settings(key, value) VALUES ('launcher_accelerator', ?1)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [&accelerator],
    );
    if let Err(error) = save_result {
        let _ = manager.unregister(accelerator.as_str());
        let _ = manager.register(previous.as_str());
        return Err(error.to_string());
    }
    Ok(shortcut_settings(&app)?)
}

#[tauri::command]
pub(crate) fn set_skill_shortcut<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    skill_id: String,
    accelerator: String,
) -> Result<ShortcutSettings, String> {
    let accelerator = accelerator.trim().to_string();
    if accelerator.is_empty() {
        return Err("Enter a keyboard shortcut".to_string());
    }
    validate_accelerator(&accelerator)?;
    let known = match (skill_id.strip_prefix(typing::GROUP_TARGET), storage_path()?) {
        (Some(id), Some(_)) => presets::get_groups()?
            .iter()
            .any(|group| group.id.to_string() == id),
        (None, Some(path)) => scan_central_skills(&skills_root(&path))?
            .iter()
            .any(|skill| skill.id == skill_id),
        (_, None) => false,
    };
    if !known {
        return Err("The selected skill or group is not in central storage".to_string());
    }
    let normalized = normalize_accelerator(&accelerator);
    if normalized == normalize_accelerator(&configured_launcher_accelerator()?) {
        return Err("That shortcut is assigned to the skill launcher".to_string());
    }
    let conn = db()?;
    let conflict: Option<String> = conn.query_row(
        "SELECT skill_id FROM shortcut_bindings WHERE lower(replace(accelerator, ' ', ''))=?1 AND skill_id<>?2",
        params![normalized, skill_id],
        |row| row.get::<_, String>(0),
    ).optional().map_err(|error| error.to_string())?;
    if conflict.is_some() {
        return Err("That shortcut is already assigned to another skill or group".to_string());
    }
    let previous = conn
        .query_row(
            "SELECT accelerator FROM shortcut_bindings WHERE skill_id=?1",
            [&skill_id],
            |row| row.get::<_, String>(0),
        )
        .ok();
    if previous.as_deref().map(normalize_accelerator).as_deref() == Some(normalized.as_str()) {
        return shortcut_settings(&app);
    }

    let manager = app.global_shortcut();
    manager
        .register(accelerator.as_str())
        .map_err(|error| format!("Could not register shortcut: {error}"))?;
    if let Some(old) = previous.as_deref() {
        if manager.is_registered(old) {
            if let Err(error) = manager.unregister(old) {
                let _ = manager.unregister(accelerator.as_str());
                return Err(format!(
                    "Could not replace the previous skill shortcut: {error}"
                ));
            }
        }
    }
    let save_result = conn.execute(
        "INSERT INTO shortcut_bindings(skill_id, accelerator) VALUES (?1, ?2)
         ON CONFLICT(skill_id) DO UPDATE SET accelerator=excluded.accelerator",
        params![skill_id, accelerator],
    );
    if let Err(error) = save_result {
        let _ = manager.unregister(accelerator.as_str());
        if let Some(old) = previous {
            let _ = manager.register(old.as_str());
        }
        return Err(error.to_string());
    }
    Ok(shortcut_settings(&app)?)
}

#[tauri::command]
pub(crate) fn remove_skill_shortcut<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    skill_id: String,
) -> Result<ShortcutSettings, String> {
    let conn = db()?;
    let previous = conn
        .query_row(
            "SELECT accelerator FROM shortcut_bindings WHERE skill_id=?1",
            [&skill_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|error| error.to_string())?;
    let manager = app.global_shortcut();
    if manager.is_registered(previous.as_str()) {
        manager
            .unregister(previous.as_str())
            .map_err(|error| error.to_string())?;
    }
    db()?
        .execute(
            "DELETE FROM shortcut_bindings WHERE skill_id=?1",
            [&skill_id],
        )
        .map_err(|error| error.to_string())?;
    Ok(shortcut_settings(&app)?)
}
