//! Tags on skills, and a local log of what UASM changed.

use super::*;

pub(crate) const TABLES: &str = "CREATE TABLE IF NOT EXISTS skill_tags (
        skill_folder TEXT NOT NULL,
        tag TEXT NOT NULL COLLATE NOCASE,
        PRIMARY KEY(skill_folder, tag)
     );
     CREATE TABLE IF NOT EXISTS activity (
        id INTEGER PRIMARY KEY,
        happened_at INTEGER NOT NULL,
        kind TEXT NOT NULL,
        detail TEXT NOT NULL
     );";

const KEPT_ACTIVITIES: i64 = 500;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Activity {
    pub(crate) id: i64,
    /// Seconds since 1970.
    pub(crate) happened_at: i64,
    pub(crate) kind: String,
    pub(crate) detail: String,
}

/// Notes a change. A failure must never undo or hide the change itself.
pub(crate) fn record_activity(kind: &str, detail: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();
    let recorded = db().and_then(|conn| {
        conn.execute(
            "INSERT INTO activity(happened_at, kind, detail) VALUES (?1, ?2, ?3)",
            params![now, kind, detail],
        )
        .map_err(|error| error.to_string())?;
        conn.execute(
            "DELETE FROM activity WHERE id <= (SELECT MAX(id) FROM activity) - ?1",
            [KEPT_ACTIVITIES],
        )
        .map_err(|error| error.to_string())
    });
    if let Err(error) = recorded {
        eprintln!("Could not record an activity: {error}");
    }
}

#[tauri::command(async)]
pub(crate) fn get_activity(limit: u32) -> Result<Vec<Activity>, String> {
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT id, happened_at, kind, detail FROM activity ORDER BY id DESC LIMIT ?1")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([limit.min(KEPT_ACTIVITIES as u32)], |row| {
            Ok(Activity {
                id: row.get(0)?,
                happened_at: row.get(1)?,
                kind: row.get(2)?,
                detail: row.get(3)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// Tags by skill folder.
pub(crate) fn skill_tags(conn: &Connection) -> Result<HashMap<String, Vec<String>>, String> {
    let mut statement = conn
        .prepare("SELECT skill_folder, tag FROM skill_tags ORDER BY tag COLLATE NOCASE")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| error.to_string())?;
    let mut tags: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        let (folder, tag) = row.map_err(|error| error.to_string())?;
        tags.entry(folder).or_default().push(tag);
    }
    Ok(tags)
}

/// Replaces the tags of one skill. The skill's files are not changed.
#[tauri::command(async)]
pub(crate) fn set_skill_tags(skill_id: String, tags: Vec<String>) -> Result<Vec<Skill>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let root = skills_root(&storage);
    let folder = scan_directory(&root)
        .into_iter()
        .find(|skill| skill.id == skill_id)
        .map(|skill| folder_key(Path::new(&skill.path)))
        .ok_or_else(|| "The selected skill is not in central storage".to_string())?;
    let mut tags = tags
        .iter()
        .map(|tag| tag.trim().trim_start_matches('#').to_string())
        .filter(|tag| !tag.is_empty())
        .collect::<Vec<_>>();
    tags.sort_by_key(|tag| tag.to_lowercase());
    tags.dedup_by_key(|tag| tag.to_lowercase());
    if tags.len() > 20
        || tags
            .iter()
            .any(|tag| tag.chars().count() > 32 || tag.chars().any(char::is_control))
    {
        return Err("Use at most 20 tags of up to 32 characters".into());
    }
    let mut conn = db()?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    transaction
        .execute("DELETE FROM skill_tags WHERE skill_folder=?1", [&folder])
        .map_err(|error| error.to_string())?;
    for tag in &tags {
        transaction
            .execute(
                "INSERT INTO skill_tags(skill_folder, tag) VALUES (?1, ?2)",
                params![folder, tag],
            )
            .map_err(|error| error.to_string())?;
    }
    // Also when every tag was removed: they must not come back by themselves.
    tagging::mark_tagged(&transaction, &folder)?;
    transaction.commit().map_err(|error| error.to_string())?;
    scan_central_skills(&root)
}
