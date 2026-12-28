//! One global directory for every agent.
//!
//! Agents only search their own skill folder. Connecting an agent replaces that folder
//! with a link to the agent's folder inside the library (`Agents/<agent>`), which holds
//! one link per skill. Every skill is stored once, in the library, and each agent still
//! finds it where it always looked.

use super::*;
use std::time::Duration;

/// The library folder that holds one folder per connected agent.
pub(crate) const AGENT_FOLDERS: &str = "Agents";

/// How an agent's folder shows a library skill. A mirror is a normal folder whose files are
/// hard links to the library's files: no extra space, and no agent mistakes it for a link,
/// which several agents skip. A link is a folder link (a junction on Windows).
pub(crate) const MIRROR: &str = "mirror";
pub(crate) const LINK: &str = "link";

/// A skill that an agent is still writing is not moved into the library.
pub(crate) const SETTLE: Duration = Duration::from_secs(3);

pub(crate) struct GlobalLink {
    pub(crate) agent_id: String,
    /// The folder the agent searches. It is now a link to the agent's library folder.
    pub(crate) own_path: PathBuf,
    pub(crate) view_path: PathBuf,
    /// `MIRROR` or `LINK`.
    pub(crate) style: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GlobalSwitchSkill {
    pub(crate) folder: String,
    pub(crate) name: String,
    /// "add", "same", "replace", or "keep" when the skill cannot be copied.
    pub(crate) action: String,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GlobalSwitchAgent {
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) own_path: String,
    pub(crate) view_path: String,
    pub(crate) skills: Vec<GlobalSwitchSkill>,
    pub(crate) other_entries: usize,
    pub(crate) bytes: u64,
    /// Why this agent cannot be connected.
    pub(crate) blocked: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GlobalSwitchPlan {
    pub(crate) agents: Vec<GlobalSwitchAgent>,
    pub(crate) library_skills: usize,
    /// Space used by copies of skills that the library already has.
    pub(crate) duplicate_bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GlobalSwitchResult {
    pub(crate) connected: Vec<String>,
    pub(crate) added: usize,
    pub(crate) replaced: usize,
    pub(crate) unchanged: usize,
    pub(crate) freed_bytes: u64,
    pub(crate) backup_path: Option<String>,
    pub(crate) backup_bytes: u64,
    pub(crate) warnings: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GlobalSyncReport {
    pub(crate) linked: usize,
    pub(crate) removed: usize,
    pub(crate) adopted: usize,
    pub(crate) repaired: usize,
    /// Skills placed as copies, because the library's drive refused hard links.
    pub(crate) copied: usize,
    /// A skill is still being written; synchronize again shortly.
    pub(crate) pending: bool,
    pub(crate) problems: Vec<String>,
}

impl GlobalSyncReport {
    pub(crate) fn changed(&self) -> bool {
        self.linked + self.removed + self.adopted + self.repaired > 0
    }
}

pub(crate) enum Imported {
    Added,
    Unchanged,
    Replaced,
}

fn nonce() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

fn io_error(error: std::io::Error) -> String {
    error.to_string()
}

pub(crate) fn agent_view(storage: &Path, agent_id: &str) -> PathBuf {
    storage.join(AGENT_FOLDERS).join(agent_id)
}

/// Links a folder without administrator rights: a junction on Windows, which unlike a
/// symbolic link does not need Developer Mode.
pub(crate) fn create_folder_link(target: &Path, link: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let result = junction::create(target, link);
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(target, link);
    result.map_err(|error| {
        format!(
            "Could not link {} to {}: {error}",
            link.display(),
            target.display()
        )
    })
}

pub(crate) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

/// A resolved path that can be compared; Windows paths ignore case.
fn resolved(path: &Path) -> Option<String> {
    let path = path.canonicalize().ok()?.to_string_lossy().to_string();
    Some(if cfg!(windows) {
        path.to_lowercase()
    } else {
        path
    })
}

fn is_inside(path: &Path, folder: &Path) -> bool {
    match (path.canonicalize(), folder.canonicalize()) {
        (Ok(path), Ok(folder)) => path.starts_with(folder),
        _ => false,
    }
}

pub(crate) fn folder_key(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.{suffix}"))
}

pub(crate) fn global_links(conn: &Connection) -> Result<Vec<GlobalLink>, String> {
    let mut statement = conn
        .prepare("SELECT agent_id, own_path, view_path, style FROM global_links ORDER BY agent_id")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| {
            Ok(GlobalLink {
                agent_id: row.get(0)?,
                own_path: PathBuf::from(row.get::<_, String>(1)?),
                view_path: PathBuf::from(row.get::<_, String>(2)?),
                style: row.get(3)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

/// Skill folder names that are turned off for an agent, in lower case.
pub(crate) fn exclusions(conn: &Connection, agent_id: &str) -> Result<HashSet<String>, String> {
    let mut statement = conn
        .prepare("SELECT skill_folder FROM global_exclusions WHERE agent_id=?1")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([agent_id], |row| row.get(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// The skills UASM placed in an agent's folder: lower-case folder name, then the folder
/// name and the content hash of a mirror (empty for a link).
fn view_entries(
    conn: &Connection,
    agent_id: &str,
) -> Result<HashMap<String, (String, String)>, String> {
    let mut statement = conn
        .prepare("SELECT skill_folder, hash FROM global_entries WHERE agent_id=?1")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([agent_id], |row| {
            let folder: String = row.get(0)?;
            Ok((folder.to_lowercase(), (folder, row.get(1)?)))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// The space that hard-linked skills seem to take in the agents' folders. Their files are
/// the library's files, so they must not be counted twice. Skills that had to be copied,
/// on a drive without hard links, do take that space and are counted.
pub(crate) fn mirrored_bytes(storage: &Path) -> u64 {
    let Ok(conn) = db() else {
        return 0;
    };
    let mut statement = match conn
        .prepare("SELECT agent_id, skill_folder FROM global_entries WHERE hash<>'' AND shared=1")
    {
        Ok(statement) => statement,
        Err(_) => return 0,
    };
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    });
    let Ok(rows) = rows else {
        return 0;
    };
    rows.flatten()
        .map(|(agent_id, folder)| storage_usage_bytes(&agent_view(storage, &agent_id).join(folder)))
        .sum()
}

/// How many skills in each agent's folder are copies, because hard links were refused.
pub(crate) fn copied_skill_counts(conn: &Connection) -> Result<HashMap<String, usize>, String> {
    let mut statement = conn
        .prepare("SELECT agent_id, COUNT(*) FROM global_entries WHERE shared=0 GROUP BY agent_id")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as usize)))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

/// Builds a normal folder from hard links to the files of a library skill. Returns whether
/// every file is shared with the library; a drive without hard links gets copies.
pub(crate) fn mirror_directory(source: &Path, target: &Path) -> Result<bool, String> {
    let mut shared = true;
    fs::create_dir_all(target).map_err(io_error)?;
    for entry in fs::read_dir(source).map_err(io_error)? {
        let from = entry.map_err(io_error)?.path();
        let to = target.join(from.file_name().unwrap_or_default());
        let metadata = fs::symlink_metadata(&from).map_err(io_error)?;
        if metadata.file_type().is_symlink() {
            return Err(format!("{} is a link", from.display()));
        }
        if metadata.is_dir() {
            shared &= mirror_directory(&from, &to)?;
        } else if fs::hard_link(&from, &to).is_err() {
            fs::copy(&from, &to).map_err(io_error)?;
            shared = false;
        }
    }
    Ok(shared)
}

/// The folder the agent itself searches, whatever UASM is set to use for it.
fn own_skill_directory(conn: &Connection, agent: &Agent) -> Result<PathBuf, String> {
    if let Some(path) = agent.manual_path.as_ref().or(agent.native_path.as_ref()) {
        return Ok(PathBuf::from(path));
    }
    conn.query_row(
        "SELECT skill_path FROM custom_agents WHERE agent_id=?1",
        [&agent.id],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|error| error.to_string())?
    .map(|path| PathBuf::from(plain_path(&path)))
    .ok_or_else(|| format!("{} has no skill folder of its own", agent.name))
}

fn own_folder_problem(own: &Path, view: &Path, storage: &Path) -> Option<String> {
    if is_link(own) {
        return (!is_directory_link_to(own, view)).then(|| {
            format!(
                "{} is already a link to another folder; UASM left it unchanged",
                own.display()
            )
        });
    }
    (is_inside(own, storage) || is_inside(storage, own))
        .then(|| "its skill folder and the library are inside each other".to_string())
}

enum OwnEntry {
    /// A skill whose files are at `path`. `folder` is its name in the agent's folder.
    Skill {
        path: PathBuf,
        folder: String,
    },
    /// A link to a skill that is already in the library.
    Linked(PathBuf),
    Other(PathBuf),
}

fn own_entries(own: &Path, skills: &Path) -> Result<Vec<OwnEntry>, String> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(own).map_err(io_error)? {
        let path = entry.map_err(io_error)?.path();
        let folder = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let real = if is_link(&path) {
            // A link that leads nowhere has nothing to keep.
            let Ok(real) = path.canonicalize() else {
                continue;
            };
            real
        } else {
            path.clone()
        };
        entries.push(if !real.join("SKILL.md").is_file() {
            OwnEntry::Other(path)
        } else if is_inside(&real, skills) {
            OwnEntry::Linked(real)
        } else {
            OwnEntry::Skill { path: real, folder }
        });
    }
    Ok(entries)
}

/// Where a skill folder with this name is, or would be, stored in the library.
fn library_destination(skills: &Path, folder: &str) -> Result<(PathBuf, bool), String> {
    let name = safe_destination_name(folder);
    if name.is_empty() {
        return Err("its folder name cannot be used in the library".into());
    }
    let wanted = [folder.to_lowercase(), name.clone()];
    let existing = scan_directory(skills)
        .into_iter()
        .map(|skill| PathBuf::from(skill.path))
        .find(|path| wanted.contains(&folder_key(path)));
    if let Some(existing) = existing {
        return Ok((existing, true));
    }
    // A folder that is not a skill, such as a category, keeps its name.
    for candidate in [name.clone(), format!("{name}-skill")] {
        let destination = skills.join(candidate);
        if !destination.exists() {
            return Ok((destination, false));
        }
        if destination.join("SKILL.md").is_file() {
            return Ok((destination, true));
        }
    }
    Err("its folder name is taken in the library".into())
}

/// Copies a skill into the library. A library skill with the same folder name is
/// replaced, and the replaced version is kept in `backups` if that is given.
fn import_into_library(
    source: &Path,
    folder: &str,
    storage: &Path,
    backups: Option<&Path>,
) -> Result<(PathBuf, Imported), String> {
    let source_hash = directory_hash(source)?;
    let (destination, exists) = library_destination(&skills_root(storage), folder)?;
    if exists && directory_hash(&destination).ok().as_ref() == Some(&source_hash) {
        return Ok((destination, Imported::Unchanged));
    }
    let name = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let staging_root = storage
        .join("Cache")
        .join(format!("global-stage-{}", nonce()));
    let staging = staging_root.join(&name);
    let staged = copy_directory(source, &staging).and_then(|()| {
        (directory_hash(&staging)? == source_hash)
            .then_some(())
            .ok_or_else(|| "the copy could not be verified".to_string())
    });
    let installed = staged.and_then(|()| {
        if !exists {
            return fs::rename(&staging, &destination).map_err(io_error);
        }
        // Without a backup the replaced version is deleted with the staging folder.
        let replaced = backups.map_or(staging_root.clone(), |backups| backups.join("replaced"));
        let mut backup = replaced.join(format!("{name}-1"));
        let mut copy = 2;
        while backup.exists() {
            backup = replaced.join(format!("{name}-{copy}"));
            copy += 1;
        }
        fs::create_dir_all(&replaced).map_err(io_error)?;
        fs::rename(&destination, &backup).map_err(io_error)?;
        fs::rename(&staging, &destination).map_err(|error| {
            let _ = fs::rename(&backup, &destination);
            error.to_string()
        })
    });
    let _ = fs::remove_dir_all(&staging_root);
    installed?;
    Ok((
        destination,
        if exists {
            Imported::Replaced
        } else {
            Imported::Added
        },
    ))
}

/// Copies a file or a folder. Links are refused, because their target may not be reachable
/// from the new place.
fn copy_entry(from: &Path, to: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(from).map_err(io_error)?;
    if metadata.file_type().is_symlink() {
        return Err(format!("{} is a link", from.display()));
    }
    if metadata.is_dir() {
        copy_directory(from, to).inspect_err(|_| {
            let _ = fs::remove_dir_all(to);
        })
    } else {
        fs::copy(from, to).map(|_| ()).map_err(io_error)
    }
}

/// Moves a file or folder, also to another drive.
fn move_entry(from: &Path, to: &Path) -> Result<(), String> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_entry(from, to)?;
    if from.is_dir() {
        fs::remove_dir_all(from).map_err(io_error)
    } else {
        fs::remove_file(from).map_err(io_error)
    }
}

/// Deletes a folder that may contain links, without touching what they lead to.
fn remove_folder_with_links(folder: &Path) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(io_error)?.flatten() {
        if is_link(&entry.path()) {
            remove_directory_link(&entry.path())?;
        }
    }
    fs::remove_dir_all(folder).map_err(io_error)
}

fn newest_change(folder: &Path) -> Option<SystemTime> {
    let mut newest = fs::symlink_metadata(folder).ok()?.modified().ok();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).ok()?.flatten() {
            let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            newest = newest.max(metadata.modified().ok());
            if metadata.is_dir() && !metadata.file_type().is_symlink() {
                pending.push(entry.path());
            }
        }
    }
    newest
}

fn is_settled(folder: &Path, settle: Duration) -> bool {
    settle.is_zero()
        || newest_change(folder)
            .and_then(|changed| changed.elapsed().ok())
            .is_none_or(|age| age >= settle)
}

#[tauri::command(async)]
pub(crate) fn preview_global_switch(agent_ids: Vec<String>) -> Result<GlobalSwitchPlan, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skills = skills_root(&storage);
    let conn = db()?;
    let agents = detect_agents()?;
    let mut plan = GlobalSwitchPlan {
        library_skills: scan_directory(&skills).len(),
        ..Default::default()
    };
    // Skills that an earlier agent in this plan brings: folder name and content hash.
    let mut planned: HashMap<String, String> = HashMap::new();
    for agent in agents
        .iter()
        .filter(|agent| agent_ids.contains(&agent.id) && !agent.connected)
    {
        let view = agent_view(&storage, &agent.id);
        let mut item = GlobalSwitchAgent {
            agent_id: agent.id.clone(),
            agent_name: agent.name.clone(),
            view_path: view.to_string_lossy().to_string(),
            ..Default::default()
        };
        let own = match own_skill_directory(&conn, agent) {
            Ok(own) => own,
            Err(error) => {
                item.blocked = Some(error);
                plan.agents.push(item);
                continue;
            }
        };
        item.own_path = own.to_string_lossy().to_string();
        item.blocked = own_folder_problem(&own, &view, &storage);
        if item.blocked.is_none() && own.is_dir() && !is_link(&own) {
            item.bytes = storage_usage_bytes(&own);
            for entry in own_entries(&own, &skills)? {
                let OwnEntry::Skill { path, folder } = entry else {
                    item.other_entries += usize::from(matches!(entry, OwnEntry::Other(_)));
                    continue;
                };
                let bytes = storage_usage_bytes(&path);
                let hash = directory_hash(&path).ok();
                let destination = library_destination(&skills, &folder).ok();
                let action = match (&hash, &destination) {
                    (Some(hash), Some((destination, exists))) => {
                        let key = folder_key(destination);
                        let current = planned
                            .get(&key)
                            .cloned()
                            .or_else(|| exists.then(|| directory_hash(destination).ok()).flatten());
                        planned.insert(key, hash.clone());
                        match current {
                            Some(current) if current == *hash => "same",
                            Some(_) => "replace",
                            None if *exists => "replace",
                            None => "add",
                        }
                    }
                    _ => "keep",
                };
                if action == "same" {
                    plan.duplicate_bytes += bytes;
                }
                item.skills.push(GlobalSwitchSkill {
                    name: read_skill_metadata(&path)
                        .map(|skill| skill.name)
                        .unwrap_or_else(|| folder.clone()),
                    folder,
                    action: action.into(),
                    bytes,
                });
            }
            item.skills.sort_by(|left, right| {
                left.folder.to_lowercase().cmp(&right.folder.to_lowercase())
            });
        }
        plan.agents.push(item);
    }
    Ok(plan)
}

struct SwitchOptions<'a> {
    storage: &'a Path,
    backups: &'a Path,
    import_skills: bool,
    keep_backup: bool,
    stamp: u128,
}

/// Returns the library folder names of the skills the agent had, in lower case.
fn connect_agent(
    conn: &Connection,
    agent: &Agent,
    options: &SwitchOptions,
    result: &mut GlobalSwitchResult,
) -> Result<HashSet<String>, String> {
    let storage = options.storage;
    let skills = skills_root(storage);
    let own = own_skill_directory(conn, agent)?;
    let view = agent_view(storage, &agent.id);
    if let Some(problem) = own_folder_problem(&own, &view, storage) {
        return Err(problem);
    }
    fs::create_dir_all(&view).map_err(io_error)?;
    let already_linked = is_link(&own);
    let has_folder = !already_linked && own.is_dir();
    let mut folders = HashSet::new();
    let mut complete = true;
    if options.import_skills && has_folder {
        for entry in own_entries(&own, &skills)? {
            match entry {
                OwnEntry::Linked(path) => {
                    folders.insert(folder_key(&path));
                }
                OwnEntry::Skill { path, folder } => {
                    match import_into_library(&path, &folder, storage, Some(options.backups)) {
                        Ok((destination, imported)) => {
                            match imported {
                                Imported::Added => result.added += 1,
                                Imported::Unchanged => result.unchanged += 1,
                                Imported::Replaced => result.replaced += 1,
                            }
                            folders.insert(folder_key(&destination));
                        }
                        Err(error) => {
                            complete = false;
                            result.warnings.push(format!(
                                "{}: \"{folder}\" was not copied to the global directory: {error}",
                                agent.name
                            ));
                        }
                    }
                }
                OwnEntry::Other(path) => {
                    let target = view.join(path.file_name().unwrap_or_default());
                    if fs::symlink_metadata(&target).is_ok() {
                        // Not copied, so the original folder must be kept.
                        complete = false;
                        result.warnings.push(format!(
                            "{}: {} was not moved, because the new folder already has an item with this name",
                            agent.name,
                            path.display()
                        ));
                        continue;
                    }
                    if let Err(error) = copy_entry(&path, &target) {
                        complete = false;
                        result.warnings.push(format!(
                            "{}: {} was not moved: {error}",
                            agent.name,
                            path.display()
                        ));
                    }
                }
            }
        }
    }

    let original = sibling(&own, &format!("uasm-original-{}", options.stamp));
    if has_folder {
        fs::rename(&own, &original).map_err(|error| {
            format!(
                "its skill folder is in use ({error}); close {} and try again",
                agent.name
            )
        })?;
    } else if !already_linked {
        // A file with this name would be unusual; the link then fails with a clear error.
        fs::create_dir_all(own.parent().unwrap_or(&own)).map_err(io_error)?;
    }
    let undo = |error: String| {
        if !already_linked {
            let _ = remove_directory_link(&own);
        }
        if has_folder {
            let _ = fs::rename(&original, &own);
        }
        error
    };
    if !already_linked {
        create_folder_link(&view, &own).map_err(undo)?;
    }
    conn.execute(
        "INSERT INTO global_links(agent_id, own_path, view_path, style) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(agent_id) DO UPDATE SET own_path=excluded.own_path, view_path=excluded.view_path",
        params![
            agent.id,
            own.to_string_lossy().to_string(),
            view.to_string_lossy().to_string(),
            MIRROR
        ],
    )
    .map_err(|error| undo(error.to_string()))?;
    // The link replaces every copy and link that UASM installed in the old folder.
    conn.execute("DELETE FROM installations WHERE agent_id=?1", [&agent.id])
        .map_err(|error| error.to_string())?;
    skip_auto_connect(conn, &agent.id, false)?;

    if has_folder {
        if options.import_skills && complete && !options.keep_backup {
            let bytes = storage_usage_bytes(&original);
            match remove_folder_with_links(&original) {
                Ok(()) => result.freed_bytes += bytes,
                Err(error) => result.warnings.push(format!(
                    "{}'s old folder could not be deleted and is kept at {}: {error}",
                    agent.name,
                    original.display()
                )),
            }
        } else {
            let kept = options.backups.join("agents").join(&agent.id);
            let moved = fs::create_dir_all(options.backups.join("agents"))
                .map_err(io_error)
                .and_then(|()| move_entry(&original, &kept));
            if moved.is_err() {
                result.warnings.push(format!(
                    "{}'s old folder is kept at {}",
                    agent.name,
                    original.display()
                ));
            }
        }
    }
    Ok(folders)
}

pub(crate) fn connect_agents_blocking(
    agent_ids: Vec<String>,
    import_skills: bool,
    share_all: bool,
    keep_backup: bool,
) -> Result<GlobalSwitchResult, String> {
    let _guard = lock_library();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let conn = db()?;
    let agents = detect_agents()?;
    let stamp = nonce();
    let backups = storage
        .join("Backups")
        .join(format!("global-switch-{stamp}"));
    let options = SwitchOptions {
        storage: &storage,
        backups: &backups,
        import_skills,
        keep_backup,
        stamp,
    };
    let mut result = GlobalSwitchResult::default();
    let mut had = Vec::new();
    let mut seen = HashSet::new();
    for agent_id in agent_ids {
        if !seen.insert(agent_id.clone()) {
            continue;
        }
        let agent = agents
            .iter()
            .find(|agent| agent.id == agent_id)
            .ok_or_else(|| format!("Unknown agent: {agent_id}"))?;
        if agent.connected {
            continue;
        }
        match connect_agent(&conn, agent, &options, &mut result) {
            Ok(folders) => {
                record_activity(
                    "connect",
                    &format!("Connected {} to the global directory", agent.name),
                );
                result.connected.push(agent.name.clone());
                had.push((agent.id.clone(), folders));
            }
            Err(error) => result
                .warnings
                .push(format!("{} was not connected: {error}", agent.name)),
        }
    }
    if !share_all {
        // Each agent keeps the skills it had; the others are turned off for it.
        let library = scan_directory(&skills_root(&storage));
        for (agent_id, folders) in &had {
            for skill in &library {
                let folder = folder_key(Path::new(&skill.path));
                if !folders.contains(&folder) {
                    conn.execute(
                        "INSERT OR IGNORE INTO global_exclusions(agent_id, skill_folder) VALUES (?1, ?2)",
                        params![agent_id, folder],
                    )
                    .map_err(|error| error.to_string())?;
                }
            }
        }
    }
    result
        .warnings
        .extend(reconcile_locked(Duration::ZERO)?.problems);
    if backups.is_dir() {
        result.backup_bytes = storage_usage_bytes(&backups);
        result.backup_path = Some(backups.to_string_lossy().to_string());
    }
    Ok(result)
}

/// Connects agents to the global directory: their skills move into the library, and their
/// own skill folder becomes a link to it.
#[tauri::command(async)]
pub(crate) fn connect_agents_to_global(
    app: tauri::AppHandle,
    agent_ids: Vec<String>,
    import_skills: bool,
    share_all: bool,
    keep_backup: bool,
) -> Result<GlobalSwitchResult, String> {
    let result = connect_agents_blocking(agent_ids, import_skills, share_all, keep_backup)?;
    // The agents' folders did not exist when the watcher was started.
    if let Err(error) = update_storage_watcher(&app) {
        eprintln!("{error}");
    }
    Ok(result)
}

/// Settings key: installed agents are connected without asking for each one.
const AUTO_CONNECT: &str = "auto_connect";
/// Settings key prefix: the user chose another folder for this agent.
const AUTO_CONNECT_SKIP: &str = "auto_connect_skip:";

pub(crate) fn auto_connect_enabled(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM settings WHERE key=?1 AND value='1')",
        [AUTO_CONNECT],
        |row| row.get(0),
    )
    .map_err(|error| error.to_string())
}

/// Remembers whether the user keeps this agent out of the global directory.
pub(crate) fn skip_auto_connect(
    conn: &Connection,
    agent_id: &str,
    skip: bool,
) -> Result<(), String> {
    let key = format!("{AUTO_CONNECT_SKIP}{agent_id}");
    if skip {
        conn.execute(
            "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, '1')",
            [key],
        )
    } else {
        conn.execute("DELETE FROM settings WHERE key=?1", [key])
    }
    .map(|_| ())
    .map_err(|error| error.to_string())
}

/// The folder that several agents read in addition to their own.
pub(crate) fn shared_skill_directory() -> PathBuf {
    home_directory().join(".agents").join("skills")
}

/// Moves skills from the shared folder into the library, so agents that read both folders
/// do not find them twice. The originals are kept in `Backups`. Nothing is moved while an
/// installed agent is not connected, because it may depend on that folder. Returns whether
/// a skill is still being written.
fn collect_shared_skills(
    settle: Duration,
    result: &mut GlobalSwitchResult,
) -> Result<bool, String> {
    let _guard = lock_library();
    let Some(storage) = storage_path()? else {
        return Ok(false);
    };
    let shared = shared_skill_directory();
    let agents = detect_agents()?;
    let all_connected = agents
        .iter()
        .all(|agent| !agent.detected || agent.connected)
        && agents.iter().any(|agent| agent.connected);
    if !all_connected
        || !shared.is_dir()
        || is_link(&shared)
        || is_inside(&shared, &storage)
        || is_inside(&storage, &shared)
    {
        return Ok(false);
    }
    let backups = storage
        .join("Backups")
        .join(format!("shared-skills-{}", nonce()));
    let mut pending = false;
    for entry in fs::read_dir(&shared).map_err(io_error)?.flatten() {
        let path = entry.path();
        let folder = entry.file_name().to_string_lossy().to_string();
        if folder.starts_with('.') || is_link(&path) || !path.join("SKILL.md").is_file() {
            continue;
        }
        if !is_settled(&path, settle) {
            pending = true;
            continue;
        }
        let moved = import_into_library(&path, &folder, &storage, Some(&backups)).and_then(
            |(_, imported)| {
                let originals = backups.join("originals");
                fs::create_dir_all(&originals).map_err(io_error)?;
                move_entry(&path, &originals.join(&folder))?;
                Ok(imported)
            },
        );
        match moved {
            Ok(Imported::Added) => result.added += 1,
            Ok(Imported::Unchanged) => result.unchanged += 1,
            Ok(Imported::Replaced) => result.replaced += 1,
            Err(error) => result.warnings.push(format!(
                "\"{folder}\" was not moved from {}: {error}",
                shared.display()
            )),
        }
    }
    if backups.is_dir() {
        result.backup_bytes += storage_usage_bytes(&backups);
        // Two backup folders are best shown by the folder that holds both.
        let shown = match result.backup_path {
            Some(_) => storage.join("Backups"),
            None => backups,
        };
        result.backup_path = Some(shown.to_string_lossy().to_string());
        result
            .warnings
            .extend(reconcile_locked(Duration::ZERO)?.problems);
    }
    Ok(pending)
}

/// Connects every installed agent that the user did not keep out, and collects the skills
/// of the shared folder. Does nothing unless the user turned it on.
pub(crate) fn auto_connect_blocking(
    settle: Duration,
) -> Result<(GlobalSwitchResult, bool), String> {
    let conn = db()?;
    if storage_path()?.is_none() || !auto_connect_enabled(&conn)? {
        return Ok(Default::default());
    }
    let mut waiting = Vec::new();
    for agent in detect_agents()? {
        let skipped: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE key=?1)",
                [format!("{AUTO_CONNECT_SKIP}{}", agent.id)],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if agent.detected && !agent.connected && !skipped {
            waiting.push(agent.id);
        }
    }
    let mut result = if waiting.is_empty() {
        GlobalSwitchResult::default()
    } else {
        connect_agents_blocking(waiting, true, true, true)?
    };
    let pending = collect_shared_skills(settle, &mut result)?;
    Ok((result, pending))
}

pub(crate) fn save_auto_connect(enabled: bool) -> Result<(), String> {
    let conn = db()?;
    conn.execute(
        "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)",
        params![AUTO_CONNECT, if enabled { "1" } else { "0" }],
    )
    .map_err(|error| error.to_string())?;
    if enabled {
        // Turning it on means every installed agent, also those kept out before.
        conn.execute(
            "DELETE FROM settings WHERE substr(key, 1, length(?1))=?1",
            [AUTO_CONNECT_SKIP],
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Turns automatic connection on or off. Turning it on connects the installed agents now.
#[tauri::command(async)]
pub(crate) fn set_auto_connect(
    app: tauri::AppHandle,
    enabled: bool,
) -> Result<GlobalSwitchResult, String> {
    save_auto_connect(enabled)?;
    let result = auto_connect_blocking(Duration::ZERO).map(|(result, _)| result);
    if let Err(error) = update_storage_watcher(&app) {
        eprintln!("{error}");
    }
    result
}

/// Gives the agent a normal folder again, with its own copy of each skill it used.
#[tauri::command(async)]
pub(crate) fn disconnect_agent_from_global(agent_id: String) -> Result<Vec<Agent>, String> {
    let _guard = lock_library();
    let conn = db()?;
    let link = global_links(&conn)?
        .into_iter()
        .find(|link| link.agent_id == agent_id)
        .ok_or_else(|| "This agent is not connected to the global directory".to_string())?;
    let own = link.own_path;
    let view = storage_path()?
        .map(|storage| agent_view(&storage, &agent_id))
        .filter(|view| view.is_dir())
        .unwrap_or(link.view_path);
    let replaced_by_user = fs::symlink_metadata(&own).is_ok() && !is_link(&own);
    if !replaced_by_user {
        let restored = sibling(&own, &format!("uasm-restore-{}", nonce()));
        let build = (|| -> Result<(), String> {
            fs::create_dir_all(&restored).map_err(io_error)?;
            let Ok(entries) = fs::read_dir(&view) else {
                return Ok(());
            };
            for entry in entries.flatten() {
                let target = restored.join(entry.file_name());
                if !is_link(&entry.path()) {
                    copy_entry(&entry.path(), &target)?;
                } else if let Ok(skill) = entry.path().canonicalize() {
                    copy_directory(&skill, &target)?;
                }
            }
            Ok(())
        })();
        if let Err(error) = build {
            let _ = fs::remove_dir_all(&restored);
            return Err(format!("Could not rebuild the agent's folder: {error}"));
        }
        if is_link(&own) {
            remove_directory_link(&own)?;
        }
        fs::rename(&restored, &own).map_err(io_error)?;
    }
    if view.is_dir() {
        remove_folder_with_links(&view)?;
    }
    for statement in [
        "DELETE FROM global_links WHERE agent_id=?1",
        "DELETE FROM global_exclusions WHERE agent_id=?1",
        "DELETE FROM global_entries WHERE agent_id=?1",
    ] {
        conn.execute(statement, [&agent_id])
            .map_err(|error| error.to_string())?;
    }
    conn.execute(
        "INSERT INTO agent_paths(agent_id, path) VALUES (?1, ?2)
         ON CONFLICT(agent_id) DO UPDATE SET path=excluded.path",
        params![agent_id, own.to_string_lossy().to_string()],
    )
    .map_err(|error| error.to_string())?;
    skip_auto_connect(&conn, &agent_id, true)?;
    let agents = detect_agents()?;
    if let Some(agent) = agents.iter().find(|agent| agent.id == agent_id) {
        record_activity("disconnect", &format!("Disconnected {}", agent.name));
    }
    Ok(agents)
}

/// Turns a library skill on or off for one connected agent.
#[tauri::command(async)]
pub(crate) fn set_global_skill_enabled(
    agent_id: String,
    skill_id: String,
    enabled: bool,
) -> Result<Vec<CapabilityEntry>, String> {
    {
        let _guard = lock_library();
        let storage =
            storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
        let skill = scan_directory(&skills_root(&storage))
            .into_iter()
            .find(|skill| skill.id == skill_id)
            .ok_or_else(|| "The selected skill is not in central storage".to_string())?;
        let conn = db()?;
        if !global_links(&conn)?
            .iter()
            .any(|link| link.agent_id == agent_id)
        {
            return Err("This agent is not connected to the global directory".into());
        }
        let folder = folder_key(Path::new(&skill.path));
        if enabled {
            conn.execute(
                "DELETE FROM global_exclusions WHERE agent_id=?1 AND skill_folder=?2",
                params![agent_id, folder],
            )
        } else {
            conn.execute(
                "INSERT OR IGNORE INTO global_exclusions(agent_id, skill_folder) VALUES (?1, ?2)",
                params![agent_id, folder],
            )
        }
        .map_err(|error| error.to_string())?;
        reconcile_locked(SETTLE)?;
    }
    get_capability_matrix()
}

/// Chooses how a connected agent's folder shows skills: `MIRROR` or `LINK`.
#[tauri::command(async)]
pub(crate) fn set_global_link_style(agent_id: String, style: String) -> Result<Vec<Agent>, String> {
    let _guard = lock_library();
    if style != MIRROR && style != LINK {
        return Err("Choose real files or folder links".into());
    }
    let changed = db()?
        .execute(
            "UPDATE global_links SET style=?2 WHERE agent_id=?1",
            params![agent_id, style],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("This agent is not connected to the global directory".into());
    }
    let report = reconcile_locked(SETTLE)?;
    if let Some(problem) = report.problems.first() {
        return Err(problem.clone());
    }
    detect_agents()
}

#[tauri::command(async)]
pub(crate) fn sync_global_directory() -> Result<GlobalSyncReport, String> {
    reconcile_global_links(SETTLE)
}

pub(crate) fn reconcile_global_links(settle: Duration) -> Result<GlobalSyncReport, String> {
    let _guard = lock_library();
    reconcile_locked(settle)
}

/// Makes every connected agent's folder match the library. The caller holds the library
/// lock.
pub(crate) fn reconcile_locked(settle: Duration) -> Result<GlobalSyncReport, String> {
    let mut report = GlobalSyncReport::default();
    let Some(storage) = storage_path()? else {
        return Ok(report);
    };
    let conn = db()?;
    let links = global_links(&conn)?;
    if links.is_empty() {
        return Ok(report);
    }
    let names = detect_agents()?
        .into_iter()
        .map(|agent| (agent.id, agent.name))
        .collect::<HashMap<_, _>>();
    let backups = storage
        .join("Backups")
        .join(format!("global-sync-{}", nonce()));
    for pass in 0..2 {
        let adopted = report.adopted;
        for link in &links {
            if let Err(error) =
                reconcile_agent(&conn, &storage, &backups, link, settle, &mut report)
            {
                let name = names.get(&link.agent_id).unwrap_or(&link.agent_id);
                report.problems.push(format!("{name}: {error}"));
            }
        }
        // A skill taken in from one agent changes what the agents before it should have.
        if pass == 0 && report.adopted == adopted {
            break;
        }
    }
    Ok(report)
}

fn reconcile_agent(
    conn: &Connection,
    storage: &Path,
    backups: &Path,
    link: &GlobalLink,
    settle: Duration,
    report: &mut GlobalSyncReport,
) -> Result<(), String> {
    let skills = skills_root(storage);
    let view = agent_view(storage, &link.agent_id);
    let own = &link.own_path;
    let moved = resolved(&link.view_path) != resolved(&view);
    // Only a folder that was there can tell that the user deleted a skill from it.
    let view_existed = view.is_dir() && !moved;
    fs::create_dir_all(&view).map_err(io_error)?;
    let placed = view_entries(conn, &link.agent_id)?;
    let forget_placed = |folder: &str| {
        conn.execute(
            "DELETE FROM global_entries WHERE agent_id=?1 AND skill_folder=?2",
            params![link.agent_id, folder],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    };

    // The library was moved: bring the agent's own files along.
    if moved {
        if let Ok(entries) = fs::read_dir(&link.view_path) {
            for entry in entries.flatten() {
                let target = view.join(entry.file_name());
                // Skills that UASM placed are made again from the library's new files.
                let own_file =
                    !is_link(&entry.path()) && !placed.contains_key(&folder_key(&entry.path()));
                if own_file && fs::symlink_metadata(&target).is_err() {
                    move_entry(&entry.path(), &target)?;
                }
            }
            let _ = remove_folder_with_links(&link.view_path);
        }
        for (folder, _) in placed.values() {
            forget_placed(folder)?;
        }
        conn.execute(
            "UPDATE global_links SET view_path=?2 WHERE agent_id=?1",
            params![link.agent_id, view.to_string_lossy().to_string()],
        )
        .map_err(|error| error.to_string())?;
    }

    match fs::symlink_metadata(own) {
        Err(_) => {
            fs::create_dir_all(own.parent().unwrap_or(own)).map_err(io_error)?;
            create_folder_link(&view, own)?;
            report.repaired += 1;
        }
        Ok(metadata) if metadata.file_type().is_symlink() => {
            if !is_directory_link_to(own, &view) {
                let stale =
                    own.canonicalize().is_err() || is_directory_link_to(own, &link.view_path);
                if !stale {
                    return Err("its skill folder now links to another folder".into());
                }
                remove_directory_link(own)?;
                create_folder_link(&view, own)?;
                report.repaired += 1;
            }
        }
        // The agent or its installer made a normal folder again: take its contents in.
        Ok(metadata) if metadata.is_dir() => {
            if !is_settled(own, settle) {
                report.pending = true;
                return Ok(());
            }
            for entry in fs::read_dir(own).map_err(io_error)?.flatten() {
                let target = view.join(entry.file_name());
                // The agent's new version replaces the one UASM placed, and is shared.
                if is_link(&target) {
                    remove_directory_link(&target)?;
                } else if let Some((folder, _)) = placed.get(&folder_key(&target)) {
                    fs::remove_dir_all(&target).map_err(io_error)?;
                    forget_placed(folder)?;
                }
                if fs::symlink_metadata(&target).is_ok() {
                    return Err(format!(
                        "{} could not be merged into the global directory",
                        entry.path().display()
                    ));
                }
                move_entry(&entry.path(), &target)?;
            }
            fs::remove_dir(own).map_err(io_error)?;
            create_folder_link(&view, own)?;
            report.repaired += 1;
        }
        Ok(_) => return Err("its skill folder is not a folder".into()),
    }

    let excluded = exclusions(conn, &link.agent_id)?;
    let mirrored = link.style == MIRROR;
    let scan_library = || {
        let mut library: HashMap<String, PathBuf> = HashMap::new();
        for skill in scan_directory(&skills) {
            let path = PathBuf::from(skill.path);
            library.entry(folder_key(&path)).or_insert(path);
        }
        library
    };
    let mut library = scan_library();
    let mut entries = view_entries(conn, &link.agent_id)?;
    let forget = |folder: &str| {
        conn.execute(
            "DELETE FROM global_entries WHERE agent_id=?1 AND skill_folder=?2 COLLATE NOCASE",
            params![link.agent_id, folder],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    };
    let remember = |folder: &str, hash: &str| {
        conn.execute(
            "INSERT INTO global_entries(agent_id, skill_folder, hash) VALUES (?1, ?2, ?3)
             ON CONFLICT(agent_id, skill_folder) DO UPDATE SET hash=excluded.hash",
            params![link.agent_id, folder, hash],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    };
    let mark_copied = |folder: &str| {
        conn.execute(
            "UPDATE global_entries SET shared=0 WHERE agent_id=?1 AND skill_folder=?2",
            params![link.agent_id, folder],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    };

    // A skill deleted from the agent's folder is turned off for that agent only. When
    // every skill is gone at once, the folder was wiped, and it is filled again instead.
    let missing = |folder: &String| fs::symlink_metadata(view.join(folder)).is_err();
    let wiped = entries.len() > 1 && entries.values().all(|(folder, _)| missing(folder));
    for (key, (folder, _)) in entries.clone() {
        if !missing(&folder) {
            continue;
        }
        if view_existed && !wiped && library.contains_key(&key) && !excluded.contains(&key) {
            conn.execute(
                "INSERT OR IGNORE INTO global_exclusions(agent_id, skill_folder) VALUES (?1, ?2)",
                params![link.agent_id, key],
            )
            .map_err(|error| error.to_string())?;
            report.removed += 1;
        }
        forget(&folder)?;
        entries.remove(&key);
    }
    let excluded = exclusions(conn, &link.agent_id)?;

    // Real skill folders: UASM's own hard-linked folders, and skills the agent created.
    let adopted_before = report.adopted;
    for entry in fs::read_dir(&view).map_err(io_error)?.flatten() {
        let path = entry.path();
        let folder = entry.file_name().to_string_lossy().to_string();
        if folder.starts_with('.') || is_link(&path) || !path.join("SKILL.md").is_file() {
            continue;
        }
        let key = folder.to_lowercase();
        let wanted = library.get(&key).filter(|_| !excluded.contains(&key));
        // An edit made in the agent's folder is not a conflict, so nothing is backed up.
        let mut keep_replaced = true;
        if let Some((_, recorded)) = entries.get(&key) {
            let current = match directory_hash(&path) {
                Ok(current) => current,
                Err(error) => {
                    report.problems.push(format!("\"{folder}\": {error}"));
                    continue;
                }
            };
            let untouched = current == *recorded;
            let in_library = wanted.and_then(|skill| directory_hash(skill).ok());
            if in_library.as_ref() == Some(&current) {
                // In step with the library. A link replaces it when links are preferred.
                if !mirrored {
                    fs::remove_dir_all(&path).map_err(io_error)?;
                    forget(&folder)?;
                } else if !untouched {
                    remember(&folder, &current)?;
                }
                continue;
            }
            keep_replaced = in_library.as_ref() != Some(recorded);
            // The library has another version, or no longer shares this skill.
            let library_wins = match wanted {
                None => untouched,
                Some(skill) => untouched || newest_change(skill) >= newest_change(&path),
            };
            if library_wins {
                if untouched {
                    fs::remove_dir_all(&path).map_err(io_error)?;
                } else {
                    // Keep the agent's edits that lost against a newer library version.
                    let kept = backups.join("conflicts").join(&link.agent_id);
                    fs::create_dir_all(&kept).map_err(io_error)?;
                    move_entry(&path, &kept.join(&folder))?;
                }
                forget(&folder)?;
                report.removed += 1;
                continue;
            }
        }
        if !is_settled(&path, settle) {
            report.pending = true;
            continue;
        }
        match import_into_library(&path, &folder, storage, keep_replaced.then_some(backups)) {
            Ok((destination, _)) => {
                fs::remove_dir_all(&path).map_err(io_error)?;
                forget(&folder)?;
                // The agent wrote this skill itself, so it wants it.
                conn.execute(
                    "DELETE FROM global_exclusions WHERE agent_id=?1 AND skill_folder=?2",
                    params![link.agent_id, folder_key(&destination)],
                )
                .map_err(|error| error.to_string())?;
                report.adopted += 1;
            }
            Err(error) => report.problems.push(format!(
                "\"{folder}\" stays in the agent's folder and is not shared: {error}"
            )),
        }
    }
    if report.adopted > adopted_before {
        library = scan_library();
    }
    let excluded = exclusions(conn, &link.agent_id)?;

    for entry in fs::read_dir(&view).map_err(io_error)?.flatten() {
        let path = entry.path();
        if !is_link(&path) {
            continue;
        }
        let key = folder_key(&path);
        let current = library.get(&key).filter(|_| !excluded.contains(&key));
        let stale = match path.canonicalize() {
            Err(_) => true,
            Ok(target) => {
                is_inside(&target, &skills)
                    && (mirrored || current.and_then(|skill| resolved(skill)) != resolved(&target))
            }
        };
        if stale {
            remove_directory_link(&path)?;
            forget(&key)?;
            report.removed += 1;
        }
    }
    for (key, skill) in &library {
        let folder = skill.file_name().unwrap_or_default().to_string_lossy();
        let entry = view.join(folder.as_ref());
        if excluded.contains(key) || fs::symlink_metadata(&entry).is_ok() {
            continue;
        }
        let created = if mirrored {
            mirror_directory(skill, &entry)
                .and_then(|shared| Ok((directory_hash(skill)?, shared)))
                .inspect_err(|_| {
                    let _ = fs::remove_dir_all(&entry);
                })
        } else {
            create_folder_link(skill, &entry).map(|()| (String::new(), true))
        };
        match created {
            Ok((hash, shared)) => {
                remember(&folder, &hash)?;
                if !shared {
                    mark_copied(&folder)?;
                    report.copied += 1;
                }
                report.linked += 1;
            }
            Err(error) => report.problems.push(format!("\"{folder}\": {error}")),
        }
    }
    Ok(())
}

static GLOBAL_SYNC: OnceLock<std::sync::mpsc::Sender<()>> = OnceLock::new();

/// Asks the background worker to synchronize the connected agents soon.
pub(crate) fn request_global_sync() {
    if let Some(worker) = GLOBAL_SYNC.get() {
        let _ = worker.send(());
    }
}

/// Starts the worker that keeps connected agents in step with the library.
pub(crate) fn start_global_sync(app: tauri::AppHandle) {
    let (sender, requests) = std::sync::mpsc::channel();
    if GLOBAL_SYNC.set(sender).is_err() {
        return;
    }
    std::thread::spawn(move || {
        loop {
            // File events can be missed, so synchronize now and then without one.
            let request = requests.recv_timeout(Duration::from_secs(600));
            if request == Err(std::sync::mpsc::RecvTimeoutError::Disconnected) {
                break;
            }
            // Wait until a burst of file changes has ended.
            while requests.recv_timeout(Duration::from_millis(1200)).is_ok() {}
            // An agent installed since the last time is connected without a click.
            match auto_connect_blocking(SETTLE) {
                Ok((result, pending)) => {
                    for warning in &result.warnings {
                        eprintln!("Global directory: {warning}");
                    }
                    if !result.connected.is_empty() {
                        if let Err(error) = update_storage_watcher(&app) {
                            eprintln!("{error}");
                        }
                        let _ = app.emit("uasm://agents-connected", result.connected.join(", "));
                    }
                    if !result.connected.is_empty()
                        || result.added + result.replaced + result.unchanged > 0
                    {
                        let _ = app.emit("uasm://storage-changed", ());
                    }
                    if pending {
                        std::thread::sleep(SETTLE);
                        request_global_sync();
                    }
                }
                Err(error) => eprintln!("Could not connect agents automatically: {error}"),
            }
            match reconcile_global_links(SETTLE) {
                Ok(report) => {
                    for problem in &report.problems {
                        eprintln!("Global directory: {problem}");
                    }
                    if report.adopted > 0 {
                        record_activity(
                            "sync",
                            &format!("Took {} new or edited skill(s) from agents", report.adopted),
                        );
                    }
                    if report.changed() {
                        let _ = app.emit("uasm://storage-changed", ());
                    }
                    if report.pending {
                        std::thread::sleep(SETTLE);
                        request_global_sync();
                    }
                }
                Err(error) => eprintln!("Global directory synchronization failed: {error}"),
            }
        }
    });
    request_global_sync();
}
