//! Named groups of skills that can be switched on or off for connected agents.
//!
//! A preset copies nothing: the skills stay in the library, and applying a preset only
//! changes which of them an agent's folder shows.

use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preset {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// Skills of the preset that are in the library.
    pub(crate) skill_ids: Vec<String>,
}

fn library_folders() -> Result<Vec<(String, String)>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    Ok(scan_directory(&skills_root(&storage))
        .into_iter()
        .map(|skill| (skill.id, folder_key(Path::new(&skill.path))))
        .collect())
}

#[tauri::command(async)]
pub(crate) fn get_presets() -> Result<Vec<Preset>, String> {
    let library = library_folders()?;
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT id, name FROM presets ORDER BY name COLLATE NOCASE")
        .map_err(|error| error.to_string())?;
    let presets = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<(i64, String)>, _>>()
        .map_err(|error| error.to_string())?;
    presets
        .into_iter()
        .map(|(id, name)| {
            let folders = preset_folders(&conn, id)?;
            let skill_ids = library
                .iter()
                .filter(|(_, folder)| folders.contains(folder))
                .map(|(skill_id, _)| skill_id.clone())
                .collect();
            Ok(Preset {
                id,
                name,
                skill_ids,
            })
        })
        .collect()
}

fn preset_folders(conn: &Connection, id: i64) -> Result<HashSet<String>, String> {
    let mut statement = conn
        .prepare("SELECT skill_folder FROM preset_skills WHERE preset_id=?1")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([id], |row| row.get(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// Creates a preset, or replaces the name and skills of the preset with this ID.
#[tauri::command(async)]
pub(crate) fn save_preset(
    id: Option<i64>,
    name: String,
    skill_ids: Vec<String>,
) -> Result<Vec<Preset>, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("Enter a preset name of 1-60 characters".into());
    }
    let library = library_folders()?;
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    let taken: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM presets WHERE name=?1 COLLATE NOCASE AND id IS NOT ?2)",
            params![name, id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if taken {
        return Err("A preset with that name already exists".into());
    }
    let id = match id {
        Some(id) => {
            let changed = transaction
                .execute("UPDATE presets SET name=?2 WHERE id=?1", params![id, name])
                .map_err(|error| error.to_string())?;
            if changed == 0 {
                return Err("This preset no longer exists".into());
            }
            id
        }
        None => {
            transaction
                .execute("INSERT INTO presets(name) VALUES (?1)", [name])
                .map_err(|error| error.to_string())?;
            transaction.last_insert_rowid()
        }
    };
    // Skills that are missing from the library right now stay in the preset.
    for (skill_id, folder) in &library {
        let statement = if skill_ids.contains(skill_id) {
            "INSERT OR IGNORE INTO preset_skills(preset_id, skill_folder) VALUES (?1, ?2)"
        } else {
            "DELETE FROM preset_skills WHERE preset_id=?1 AND skill_folder=?2"
        };
        transaction
            .execute(statement, params![id, folder])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    get_presets()
}

#[tauri::command(async)]
pub(crate) fn delete_preset(id: i64) -> Result<Vec<Preset>, String> {
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    for statement in [
        "DELETE FROM preset_skills WHERE preset_id=?1",
        "DELETE FROM presets WHERE id=?1",
    ] {
        transaction
            .execute(statement, [id])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    get_presets()
}

/// Applies a preset to connected agents. `mode` is "add" to turn its skills on, "remove"
/// to turn them off, or "only" to turn on exactly these skills.
#[tauri::command(async)]
pub(crate) fn apply_preset(
    id: i64,
    agent_ids: Vec<String>,
    mode: String,
) -> Result<Vec<CapabilityEntry>, String> {
    if !["add", "remove", "only"].contains(&mode.as_str()) {
        return Err("Unknown way to apply a preset".into());
    }
    {
        let _guard = lock_library();
        let library = library_folders()?;
        let mut conn = db()?;
        let folders = preset_folders(&conn, id)?;
        if !library.iter().any(|(_, folder)| folders.contains(folder)) {
            return Err("This preset has no skills in the library".into());
        }
        let connected = global_links(&conn)?;
        if agent_ids.is_empty()
            || !agent_ids
                .iter()
                .all(|id| connected.iter().any(|link| link.agent_id == *id))
        {
            return Err("Choose agents that are connected to the global directory".into());
        }
        let transaction = conn.transaction().map_err(|error| error.to_string())?;
        for agent_id in &agent_ids {
            for (_, folder) in &library {
                let enable = match (folders.contains(folder), mode.as_str()) {
                    (true, mode) => mode != "remove",
                    (false, "only") => false,
                    (false, _) => continue,
                };
                let statement = if enable {
                    "DELETE FROM global_exclusions WHERE agent_id=?1 AND skill_folder=?2"
                } else {
                    "INSERT OR IGNORE INTO global_exclusions(agent_id, skill_folder) VALUES (?1, ?2)"
                };
                transaction
                    .execute(statement, params![agent_id, folder])
                    .map_err(|error| error.to_string())?;
            }
        }
        transaction.commit().map_err(|error| error.to_string())?;
        if let Some(problem) = reconcile_locked(SETTLE)?.problems.first() {
            return Err(problem.clone());
        }
    }
    get_capability_matrix()
}
