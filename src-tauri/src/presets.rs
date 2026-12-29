//! Presets and groups: named sets of skills that can be switched on or off for connected
//! agents. A group says which skills belong together, such as all skills for Blender; a
//! preset says which skills the user wants for some work, and can be filled from groups.
//!
//! Neither copies anything: the skills stay in the library, and applying a set only changes
//! which of them an agent's folder shows.

use super::*;

pub(crate) const GROUP_TABLES: &str = "CREATE TABLE IF NOT EXISTS skill_groups (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL COLLATE NOCASE UNIQUE
     );
     CREATE TABLE IF NOT EXISTS skill_group_members (
        group_id INTEGER NOT NULL,
        skill_folder TEXT NOT NULL,
        PRIMARY KEY(group_id, skill_folder)
     );";

/// Where one kind of set is stored.
pub(crate) struct Kind {
    noun: &'static str,
    pub(crate) table: &'static str,
    pub(crate) members: &'static str,
    /// The column of `members` with the ID of the set.
    pub(crate) owner: &'static str,
}

pub(crate) const PRESETS: Kind = Kind {
    noun: "preset",
    table: "presets",
    members: "preset_skills",
    owner: "preset_id",
};

pub(crate) const GROUPS: Kind = Kind {
    noun: "group",
    table: "skill_groups",
    members: "skill_group_members",
    owner: "group_id",
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preset {
    pub(crate) id: i64,
    pub(crate) name: String,
    /// Skills of the preset or group that are in the library.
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
    list(&PRESETS)
}

#[tauri::command(async)]
pub(crate) fn get_groups() -> Result<Vec<Preset>, String> {
    list(&GROUPS)
}

fn list(kind: &Kind) -> Result<Vec<Preset>, String> {
    let library = library_folders()?;
    let conn = db()?;
    let mut statement = conn
        .prepare(&format!(
            "SELECT id, name FROM {} ORDER BY name COLLATE NOCASE",
            kind.table
        ))
        .map_err(|error| error.to_string())?;
    let presets = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<(i64, String)>, _>>()
        .map_err(|error| error.to_string())?;
    presets
        .into_iter()
        .map(|(id, name)| {
            let folders = folders_of(kind, &conn, id)?;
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

fn folders_of(kind: &Kind, conn: &Connection, id: i64) -> Result<HashSet<String>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT skill_folder FROM {} WHERE {}=?1",
            kind.members, kind.owner
        ))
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
    save(&PRESETS, id, &name, &skill_ids)
}

/// Creates a group, or replaces the name and skills of the group with this ID.
#[tauri::command(async)]
pub(crate) fn save_group(
    id: Option<i64>,
    name: String,
    skill_ids: Vec<String>,
) -> Result<Vec<Preset>, String> {
    save(&GROUPS, id, &name, &skill_ids)
}

fn checked_name<'a>(kind: &Kind, name: &'a str) -> Result<&'a str, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(format!("Enter a {} name of 1-60 characters", kind.noun));
    }
    Ok(name)
}

/// The group that skills are installed into, or none when the user left it empty.
pub(crate) fn chosen_group(name: Option<&str>) -> Result<Option<&str>, String> {
    name.filter(|name| !name.trim().is_empty())
        .map(|name| checked_name(&GROUPS, name))
        .transpose()
}

/// Adds library folders to the group with this name, which is created when it is new.
pub(crate) fn add_to_group(name: &str, folders: &[PathBuf]) -> Result<(), String> {
    let name = checked_name(&GROUPS, name)?;
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    transaction
        .execute(
            "INSERT OR IGNORE INTO skill_groups(name) VALUES (?1)",
            [name],
        )
        .map_err(|error| error.to_string())?;
    for folder in folders {
        transaction
            .execute(
                "INSERT OR IGNORE INTO skill_group_members(group_id, skill_folder)
                 SELECT id, ?2 FROM skill_groups WHERE name=?1",
                params![name, folder_key(folder)],
            )
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())
}

fn save(
    kind: &Kind,
    id: Option<i64>,
    name: &str,
    skill_ids: &[String],
) -> Result<Vec<Preset>, String> {
    let name = checked_name(kind, name)?;
    let Kind {
        noun,
        table,
        members,
        owner,
    } = kind;
    let library = library_folders()?;
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    let taken: bool = transaction
        .query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM {table} WHERE name=?1 COLLATE NOCASE AND id IS NOT ?2)"
            ),
            params![name, id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if taken {
        return Err(format!("A {noun} with that name already exists"));
    }
    let id = match id {
        Some(id) => {
            let changed = transaction
                .execute(
                    &format!("UPDATE {table} SET name=?2 WHERE id=?1"),
                    params![id, name],
                )
                .map_err(|error| error.to_string())?;
            if changed == 0 {
                return Err(format!("This {noun} no longer exists"));
            }
            id
        }
        None => {
            transaction
                .execute(&format!("INSERT INTO {table}(name) VALUES (?1)"), [name])
                .map_err(|error| error.to_string())?;
            transaction.last_insert_rowid()
        }
    };
    // Skills that are missing from the library right now stay in the set.
    for (skill_id, folder) in &library {
        let statement = if skill_ids.contains(skill_id) {
            format!("INSERT OR IGNORE INTO {members}({owner}, skill_folder) VALUES (?1, ?2)")
        } else {
            format!("DELETE FROM {members} WHERE {owner}=?1 AND skill_folder=?2")
        };
        transaction
            .execute(&statement, params![id, folder])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    list(kind)
}

#[tauri::command(async)]
pub(crate) fn delete_preset(id: i64) -> Result<Vec<Preset>, String> {
    delete(&PRESETS, id)
}

/// Deletes the group only; its skills stay in the library.
#[tauri::command(async)]
pub(crate) fn delete_group(id: i64) -> Result<Vec<Preset>, String> {
    forget_group_shortcut(&db()?, id)?;
    delete(&GROUPS, id)
}

/// The ID of a deleted group can be given to a new one, which must not get its shortcut.
pub(crate) fn forget_group_shortcut(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM shortcut_bindings WHERE skill_id=?1",
        [format!("{}{id}", typing::GROUP_TARGET)],
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

fn delete(kind: &Kind, id: i64) -> Result<Vec<Preset>, String> {
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    for statement in [
        format!("DELETE FROM {} WHERE {}=?1", kind.members, kind.owner),
        format!("DELETE FROM {} WHERE id=?1", kind.table),
    ] {
        transaction
            .execute(&statement, [id])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    list(kind)
}

/// Applies a preset to connected agents. `mode` is "add" to turn its skills on, "remove"
/// to turn them off, or "only" to turn on exactly these skills.
#[tauri::command(async)]
pub(crate) fn apply_preset(
    id: i64,
    agent_ids: Vec<String>,
    mode: String,
) -> Result<Vec<CapabilityEntry>, String> {
    apply(&PRESETS, id, &agent_ids, &mode)
}

/// Like `apply_preset`, for a group.
#[tauri::command(async)]
pub(crate) fn apply_group(
    id: i64,
    agent_ids: Vec<String>,
    mode: String,
) -> Result<Vec<CapabilityEntry>, String> {
    apply(&GROUPS, id, &agent_ids, &mode)
}

fn apply(
    kind: &Kind,
    id: i64,
    agent_ids: &[String],
    mode: &str,
) -> Result<Vec<CapabilityEntry>, String> {
    if !["add", "remove", "only"].contains(&mode) {
        return Err(format!("Unknown way to apply a {}", kind.noun));
    }
    {
        let _guard = lock_library();
        let library = library_folders()?;
        let mut conn = db()?;
        let folders = folders_of(kind, &conn, id)?;
        if !library.iter().any(|(_, folder)| folders.contains(folder)) {
            return Err(format!("This {} has no skills in the library", kind.noun));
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
        for agent_id in agent_ids {
            for (_, folder) in &library {
                let enable = match (folders.contains(folder), mode) {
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
