//! Remembering where a skill came from, and updating it from there.

use super::sources::*;
use super::*;

/// The place in a GitHub repository that a skill was installed from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct Origin {
    pub(crate) owner: String,
    pub(crate) repository: String,
    /// Branch, tag or commit as written in the link; empty for the default branch.
    pub(crate) reference: String,
    /// The skill's folder in the repository, with forward slashes.
    pub(crate) folder: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillUpdate {
    pub(crate) skill_id: String,
    pub(crate) skill_name: String,
    pub(crate) source: String,
    /// "current", "update", or "error".
    pub(crate) status: String,
    pub(crate) detail: String,
    /// The library copy was edited after it was installed; updating replaces the edits.
    pub(crate) local_changes: bool,
    /// Files that differ, each marked "added", "removed" or "changed".
    pub(crate) files: Vec<(String, String)>,
    /// Inspection of the new version, before it is installed.
    pub(crate) security_report: Option<SecurityReport>,
}

/// The note about one repository in a preview; a shared group can have several.
fn origin_file(staged: &Path) -> Option<PathBuf> {
    let mut parts = staged.components();
    let (preview, repository) = (parts.next()?, parts.next()?);
    let name = format!("{}.origin.json", repository.as_os_str().to_string_lossy());
    Some(Path::new(&preview).join(name))
}

fn update_staging() -> Result<PathBuf, String> {
    Ok(app_dir()?.join(cli::staging_name("update-staging")))
}

/// Notes next to staged skills which repository they are all from.
pub(crate) fn note_staged_origin(staged: &[StagedSkill], origin: &Origin) -> Result<(), String> {
    let staging = app_dir()?.join(cli::staging_name("source-staging"));
    let Some(file) = staged
        .first()
        .and_then(|item| origin_file(Path::new(&item.skill.path).strip_prefix(&staging).ok()?))
    else {
        return Ok(());
    };
    let json = serde_json::to_vec(origin).map_err(|error| error.to_string())?;
    fs::write(staging.join(file), json).map_err(|error| error.to_string())
}

/// `relative` is the staged skill's path inside the staging folder: preview, name, folders.
pub(crate) fn staged_origin(staging: &Path, relative: &Path) -> Option<Origin> {
    let bytes = fs::read(staging.join(origin_file(relative)?)).ok()?;
    let mut origin: Origin = serde_json::from_slice(&bytes).ok()?;
    origin.folder = relative
        .components()
        .skip(2)
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    Some(origin)
}

pub(crate) fn save_origin(skill_id: &str, origin: &Origin, hash: &str) -> Result<(), String> {
    db()?
        .execute(
            "INSERT OR REPLACE INTO skill_origins(skill_id, owner, repository, reference, folder, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                skill_id,
                origin.owner,
                origin.repository,
                origin.reference,
                origin.folder,
                hash
            ],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Origins by skill ID, with the content hash of the version that was installed.
pub(crate) fn skill_origins(
    conn: &Connection,
) -> Result<HashMap<String, (Origin, String)>, String> {
    let mut statement = conn
        .prepare("SELECT skill_id, owner, repository, reference, folder, hash FROM skill_origins")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| {
            let origin = Origin {
                owner: row.get(1)?,
                repository: row.get(2)?,
                reference: row.get(3)?,
                folder: row.get(4)?,
            };
            Ok((row.get(0)?, (origin, row.get(5)?)))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

fn files_in(root: &Path) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut files = Vec::new();
    collect_zip_files(root, root, "", &mut files)?;
    files
        .into_iter()
        .map(|(name, path)| {
            let name = name.trim_start_matches('/').to_string();
            Ok((name, fs::read(path).map_err(|error| error.to_string())?))
        })
        .collect()
}

fn changed_files(old: &Path, new: &Path) -> Result<Vec<(String, String)>, String> {
    let (old, new) = (files_in(old)?, files_in(new)?);
    let mut changes = Vec::new();
    for (name, contents) in &new {
        match old.get(name) {
            None => changes.push((name.clone(), "added".to_string())),
            Some(previous) if previous != contents => {
                changes.push((name.clone(), "changed".to_string()))
            }
            Some(_) => {}
        }
    }
    for name in old.keys().filter(|name| !new.contains_key(*name)) {
        changes.push((name.clone(), "removed".to_string()));
    }
    changes.sort();
    Ok(changes)
}

/// Compares one skill with its repository, extracted at `repository`. A new version is
/// kept in the update staging folder until the user installs it.
fn compare_with_repository(
    skill: &Skill,
    origin: &Origin,
    installed_hash: &str,
    repository: &Path,
    update: &mut SkillUpdate,
) -> Result<(), String> {
    let mut upstream = repository.to_path_buf();
    for part in origin.folder.split('/').filter(|part| !part.is_empty()) {
        if !matches!(
            Path::new(part).components().next(),
            Some(Component::Normal(_))
        ) {
            return Err("The recorded repository folder is invalid".into());
        }
        upstream.push(part);
    }
    if !upstream.join("SKILL.md").is_file() {
        return Err("The skill is no longer in this repository; your copy is unchanged".into());
    }
    let library = Path::new(&skill.path);
    let new_hash = directory_hash(&upstream)?;
    let local_hash = directory_hash(library)?;
    update.local_changes = local_hash != installed_hash;
    if new_hash == local_hash {
        update.local_changes = false;
        return save_origin(&skill.id, origin, &new_hash);
    }
    if new_hash == installed_hash {
        return Ok(());
    }
    update.files = changed_files(library, &upstream)?;
    let staged = update_staging()?.join(&skill.id);
    copy_directory(&upstream, &staged)?;
    update.security_report = Some(inspect_skill_path(&staged)?);
    update.status = "update".into();
    Ok(())
}

/// Checks every skill with a known origin. Each repository is downloaded once.
pub(crate) fn check_updates_with(
    download: impl Fn(&Origin) -> Result<Vec<u8>, String>,
) -> Result<Vec<SkillUpdate>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let origins = skill_origins(&db()?)?;
    let staging = update_staging()?;
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| error.to_string())?;
    }
    let mut repositories: HashMap<Origin, Vec<(Skill, Origin, String)>> = HashMap::new();
    for skill in scan_directory(&skills_root(&storage)) {
        if let Some((origin, hash)) = origins.get(&skill.id) {
            let mut repository = origin.clone();
            repository.folder = String::new();
            repositories
                .entry(repository)
                .or_default()
                .push((skill, origin.clone(), hash.clone()));
        }
    }
    let mut updates = Vec::new();
    for (index, (repository, skills)) in repositories.into_iter().enumerate() {
        let extracted = staging.join(format!("repository-{index}"));
        let ready = download(&repository).and_then(|bytes| {
            fs::create_dir_all(&extracted).map_err(|error| error.to_string())?;
            extract_zip_archive(&bytes, &extracted, true)
        });
        for (skill, origin, hash) in skills {
            let mut update = SkillUpdate {
                skill_id: skill.id.clone(),
                skill_name: skill.name.clone(),
                source: format!("{}/{}", origin.owner, origin.repository),
                status: "current".into(),
                detail: String::new(),
                local_changes: false,
                files: Vec::new(),
                security_report: None,
            };
            let compared = ready.clone().and_then(|()| {
                compare_with_repository(&skill, &origin, &hash, &extracted, &mut update)
            });
            if let Err(error) = compared {
                update.status = "error".into();
                update.detail = error;
            }
            updates.push(update);
        }
        let _ = fs::remove_dir_all(&extracted);
    }
    updates.sort_by_key(|update| (update.status != "update", update.skill_name.to_lowercase()));
    Ok(updates)
}

pub(crate) fn download_origin(origin: &Origin) -> Result<Vec<u8>, String> {
    let reference = origin
        .reference
        .split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    download_github_archive(&origin.owner, &origin.repository, &reference)
}

#[tauri::command(async)]
pub(crate) fn check_skill_updates() -> Result<Vec<SkillUpdate>, String> {
    check_updates_with(download_origin)
}

/// Installs the version that the last check found. The replaced version is kept in
/// `Backups`, and connected agents get the new one at once.
#[tauri::command(async)]
pub(crate) fn apply_skill_update(
    skill_id: String,
    replace_local_changes: bool,
) -> Result<Vec<Skill>, String> {
    let _guard = lock_library();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skill = scan_directory(&skills_root(&storage))
        .into_iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| "The selected skill is not in central storage".to_string())?;
    let (origin, installed_hash) = skill_origins(&db()?)?
        .remove(&skill_id)
        .ok_or_else(|| "UASM does not know where this skill came from".to_string())?;
    let staged = update_staging()?.join(&skill.id);
    if !staged.join("SKILL.md").is_file() {
        return Err("Check for updates again before installing this one".into());
    }
    let library = PathBuf::from(&skill.path);
    // Edits can also have been made after the check.
    if !replace_local_changes && directory_hash(&library)? != installed_hash {
        return Err(format!(
            "\"{}\" was edited since it was installed; confirm that the edits may be replaced",
            skill.name
        ));
    }
    let new_hash = directory_hash(&staged)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let name = library.file_name().unwrap_or_default();
    let incoming = storage
        .join("Cache")
        .join(format!("update-{nonce}"))
        .join(name);
    let backup = storage.join("Backups").join(format!("update-{nonce}"));
    let result = copy_directory(&staged, &incoming).and_then(|()| {
        fs::create_dir_all(&backup).map_err(|error| error.to_string())?;
        fs::rename(&library, backup.join(name)).map_err(|error| error.to_string())?;
        fs::rename(&incoming, &library).map_err(|error| {
            let _ = fs::rename(backup.join(name), &library);
            error.to_string()
        })
    });
    let _ = fs::remove_dir_all(incoming.parent().unwrap_or(&incoming));
    result.map_err(|error| format!("Could not update \"{}\": {error}", skill.name))?;
    save_origin(&skill.id, &origin, &new_hash)?;
    persist_security_report(&inspect_skill_path(&library)?)?;
    let _ = fs::remove_dir_all(&staged);
    record_activity("update", &format!("Updated {}", skill.name));
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    scan_central_skills(&skills_root(&storage))
}

/// Reads the instructions of a library skill or of a skill that is being previewed.
#[tauri::command(async)]
pub(crate) fn read_skill_document(skill_path: String) -> Result<String, String> {
    const MAX_BYTES: u64 = 256 * 1024;
    let path = Path::new(&skill_path)
        .join("SKILL.md")
        .canonicalize()
        .map_err(|error| format!("SKILL.md could not be opened: {error}"))?;
    let mut roots = vec![app_dir()?.join(cli::staging_name("source-staging"))];
    if let Some(storage) = storage_path()? {
        roots.push(skills_root(&storage));
    }
    if !roots
        .iter()
        .any(|root| root.canonicalize().is_ok_and(|root| path.starts_with(root)))
    {
        return Err("Only library skills and previewed skills can be read".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}
