//! Importing and exporting skills as ZIP archives and folders.

use super::*;

pub(crate) fn collect_zip_files(
    root: &Path,
    directory: &Path,
    prefix: &str,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "Skill contains a symbolic link and cannot be exported: {}",
                path.display()
            ));
        }
        if metadata.is_dir() {
            collect_zip_files(root, &path, prefix, files)?;
        } else if metadata.is_file() {
            let relative = path.strip_prefix(root).map_err(|error| error.to_string())?;
            let relative = relative
                .to_str()
                .ok_or_else(|| {
                    format!(
                        "Skill contains a non-Unicode file name: {}",
                        relative.display()
                    )
                })?
                .replace('\\', "/");
            let name = if prefix.is_empty() {
                relative
            } else {
                format!("{prefix}/{relative}")
            };
            files.push((name, path));
        }
    }
    Ok(())
}

pub(crate) fn write_zip_files(
    files: &mut [(String, PathBuf)],
    output: fs::File,
    collection_metadata: Option<&serde_json::Value>,
) -> Result<(), String> {
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let options = zip::write::SimpleFileOptions::default();
    let mut archive = zip::ZipWriter::new(output);
    for (name, path) in files {
        archive
            .start_file(name.as_str(), options)
            .map_err(|error| error.to_string())?;
        let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
        std::io::copy(&mut file, &mut archive).map_err(|error| error.to_string())?;
    }
    if let Some(metadata) = collection_metadata {
        archive
            .start_file("uasm-collection.json", options)
            .map_err(|error| error.to_string())?;
        archive
            .write_all(&serde_json::to_vec_pretty(metadata).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    }
    archive.finish().map_err(|error| error.to_string())?;
    Ok(())
}

pub(crate) fn write_skill_zip(source: &Path, output: fs::File) -> Result<(), String> {
    let mut files = Vec::new();
    collect_zip_files(source, source, "", &mut files)?;
    write_zip_files(&mut files, output, None)
}

pub(crate) fn write_skill_collection_zip(
    skills: &[(String, PathBuf, String)],
    group: Option<&str>,
    output: fs::File,
) -> Result<(), String> {
    let mut files = Vec::new();
    let mut metadata = Vec::new();
    for (name, source, category) in skills {
        collect_zip_files(source, source, name, &mut files)?;
        let skill = read_skill_metadata(source)
            .ok_or_else(|| format!("Could not read metadata for skill '{name}'"))?;
        metadata.push(serde_json::json!({
            "folder": name,
            "name": skill.name,
            "description": skill.description,
            "category": category,
            "version": skill.version,
            "author": skill.author,
            "compatibility": skill.compatibility,
            "dependencies": skill.dependencies,
        }));
    }
    let mut manifest = serde_json::json!({
        "formatVersion": 1,
        "skills": metadata,
    });
    if let Some(group) = group {
        manifest["group"] = group.into();
    }
    write_zip_files(&mut files, output, Some(&manifest))
}

pub(crate) fn save_zip_file(
    destination: &Path,
    write_archive: impl FnOnce(fs::File) -> Result<(), String>,
) -> Result<String, String> {
    if destination
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("zip"))
    {
        return Err("Choose a destination ending in .zip".into());
    }
    // The save dialog already asked before replacing a file.
    if destination.is_dir() {
        return Err("A folder with that name already exists; choose a different name".into());
    }
    let parent = destination
        .parent()
        .ok_or_else(|| "Export destination has no parent directory".to_string())?;
    if !parent.is_dir() {
        return Err("Export destination folder does not exist".into());
    }
    let file_name = destination
        .file_name()
        .ok_or_else(|| "Export destination has no file name".to_string())?
        .to_string_lossy();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let staging = parent.join(format!(".{file_name}.uasm-export-{nonce}.tmp"));
    let output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)
        .map_err(|error| error.to_string())?;
    if let Err(error) = write_archive(output) {
        let _ = fs::remove_file(&staging);
        return Err(format!("Could not write ZIP archive: {error}"));
    }
    if let Err(error) = fs::rename(&staging, &destination) {
        let _ = fs::remove_file(&staging);
        return Err(format!("Could not save exported ZIP: {error}"));
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command(async)]
pub(crate) fn export_skill_zip(skill_path: String, destination: String) -> Result<String, String> {
    let storage = storage_path()?.ok_or_else(|| "No central storage configured".to_string())?;
    let canonical_root = skills_root(&storage)
        .canonicalize()
        .map_err(|error| format!("Central skill storage is unavailable: {error}"))?;
    let source = PathBuf::from(skill_path)
        .canonicalize()
        .map_err(|error| format!("Skill is unavailable: {error}"))?;
    if !source.starts_with(&canonical_root) || !source.join("SKILL.md").is_file() {
        return Err("Only a centrally managed skill with a SKILL.md file can be exported".into());
    }
    save_zip_file(Path::new(&destination), |output| {
        write_skill_zip(&source, output)
    })
}

/// `group` is the name of the skill group that is shared this way.
#[tauri::command(async)]
pub(crate) fn export_skill_collection_zip(
    skill_paths: Vec<String>,
    destination: String,
    group: Option<String>,
) -> Result<String, String> {
    let group = presets::chosen_group(group.as_deref())?;
    if skill_paths.is_empty() {
        return Err("Select at least one skill to export".into());
    }
    let storage = storage_path()?.ok_or_else(|| "No central storage configured".to_string())?;
    let canonical_root = skills_root(&storage)
        .canonicalize()
        .map_err(|error| format!("Central skill storage is unavailable: {error}"))?;
    let central_skills = scan_central_skills(&skills_root(&storage))?;
    let mut paths_seen = HashSet::new();
    let mut names_seen = HashSet::new();
    let mut skills = Vec::new();
    for skill_path in skill_paths {
        let source = PathBuf::from(skill_path)
            .canonicalize()
            .map_err(|error| format!("A selected skill is unavailable: {error}"))?;
        if !source.starts_with(&canonical_root) || !source.join("SKILL.md").is_file() {
            return Err(
                "Only centrally managed skills with a SKILL.md file can be exported".into(),
            );
        }
        if !paths_seen.insert(source.clone()) {
            return Err("A skill was selected more than once".into());
        }
        let name = source
            .file_name()
            .ok_or_else(|| "A selected skill has an invalid folder name".to_string())?
            .to_string_lossy()
            .to_string();
        let category = central_skills
            .iter()
            .find(|skill| PathBuf::from(&skill.path).canonicalize().ok().as_ref() == Some(&source))
            .map(|skill| skill.category.clone())
            .ok_or_else(|| "A selected skill is no longer in central storage".to_string())?;
        if !names_seen.insert(name.to_lowercase()) {
            return Err(format!(
                "More than one selected skill uses the folder name '{name}'"
            ));
        }
        skills.push((name, source, category));
    }
    save_zip_file(Path::new(&destination), |output| {
        write_skill_collection_zip(&skills, group, output)
    })
}

/// The name of the group that an exported collection was shared as.
fn shared_group_name(bytes: &[u8]) -> Option<String> {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut text = Vec::new();
    archive
        .by_name("uasm-collection.json")
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut text)
        .ok()?;
    let manifest: serde_json::Value = serde_json::from_slice(&text).ok()?;
    let name = presets::chosen_group(manifest["group"].as_str()).ok()??;
    Some(name.to_string())
}

/// Extracts the skill folders of an archive: each folder with a SKILL.md, and everything
/// in it. Other files of a repository are never used, and there can be thousands.
/// `strip_root` drops the single wrapper folder that GitHub puts around a repository.
pub(crate) fn extract_zip_archive(
    bytes: &[u8],
    destination: &Path,
    strip_root: bool,
) -> Result<(), String> {
    // Large skill collections have well over 10,000 files. The size limits below are what
    // protects the disk; this one only stops archives made of endless empty files.
    const MAX_ENTRIES: usize = 50_000;
    const MAX_ENTRY_SIZE: u64 = 50 * 1024 * 1024;
    const MAX_TOTAL_SIZE: u64 = 200 * 1024 * 1024;
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|error| format!("Downloaded file is not a ZIP archive: {error}"))?;
    if archive.len() > MAX_ENTRIES {
        return Err(format!(
            "Archive contains {} files and folders; the safety limit is {MAX_ENTRIES}",
            archive.len()
        ));
    }
    let mut files = Vec::new();
    let mut skill_folders = HashSet::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|error| error.to_string())?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let path: PathBuf = path.components().skip(usize::from(strip_root)).collect();
        if entry.is_dir() || path.as_os_str().is_empty() {
            continue;
        }
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("SKILL.md"))
        {
            skill_folders.extend(path.parent().map(Path::to_path_buf));
        }
        files.push((index, path, entry.size()));
    }
    files.retain(|(_, path, _)| {
        path.ancestors()
            .skip(1)
            .any(|folder| skill_folders.contains(folder))
    });
    let mut total_size = 0u64;
    for (_, _, size) in &files {
        if *size > MAX_ENTRY_SIZE {
            return Err("Archive contains a file larger than the 50 MB safety limit".into());
        }
        total_size = total_size.saturating_add(*size);
    }
    if total_size > MAX_TOTAL_SIZE {
        return Err("Archive exceeds the 200 MB extracted size safety limit".into());
    }
    in_parallel("extract", &files, |(index, path, size)| {
        // Copies share the list of entries and the downloaded bytes.
        let mut archive = archive.clone();
        let entry = archive
            .by_index(*index)
            .map_err(|error| error.to_string())?;
        let out_path = destination.join(path);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut output = fs::File::create(out_path).map_err(|error| error.to_string())?;
        let written = std::io::copy(&mut entry.take(size + 1), &mut output)
            .map_err(|error| error.to_string())?;
        // The limits were checked against the declared sizes, so those must be true.
        if written > *size {
            return Err("Archive contains a file that is larger than it declares".into());
        }
        Ok(())
    })
    .map(|_| ())
}

/// Deletes staged previews, except `keep`. Only one preview is reviewed at a time.
pub(crate) fn prune_staging(keep: Option<&Path>) {
    let Ok(entries) = app_dir().and_then(|directory| {
        fs::read_dir(directory.join(cli::staging_name("source-staging")))
            .map_err(|error| error.to_string())
    }) else {
        return;
    };
    for entry in entries.flatten() {
        if keep != Some(entry.path().as_path()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Runs `stage` in a new staging folder. The folder is deleted if staging fails, and
/// earlier previews are deleted once it succeeds.
pub(crate) fn with_staging_folder(
    stage: impl FnOnce(&Path) -> Result<Vec<StagedSkill>, String>,
) -> Result<Vec<StagedSkill>, String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let folder = app_dir()?
        .join(cli::staging_name("source-staging"))
        .join(nonce.to_string());
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    match stage(&folder) {
        Ok(skills) => {
            prune_staging(Some(&folder));
            Ok(skills)
        }
        Err(error) => match fs::remove_dir_all(&folder) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{error}; staging cleanup also failed: {cleanup_error}"
            )),
        },
    }
}

/// `name` becomes the folder name of a skill at the archive root, and so its name when
/// SKILL.md does not declare one. `repository_folder` is set for GitHub archives and
/// limits the preview to that folder of the repository.
pub(crate) fn stage_archive_bytes(
    bytes: &[u8],
    name: &str,
    repository_folder: Option<&Path>,
) -> Result<Vec<StagedSkill>, String> {
    stage_matching_skills(bytes, name, repository_folder, None)
}

/// Like `stage_archive_bytes`, but `only` limits the preview to the skill with this folder
/// name or declared name, so the other skills are not inspected.
pub(crate) fn stage_matching_skills(
    bytes: &[u8],
    name: &str,
    repository_folder: Option<&Path>,
    only: Option<&str>,
) -> Result<Vec<StagedSkill>, String> {
    let name = match safe_destination_name(name) {
        name if name.is_empty() => "skill".to_string(),
        name => name,
    };
    // Only exported collections have this note, not repositories.
    let group = match repository_folder {
        None => shared_group_name(bytes),
        Some(_) => None,
    };
    with_staging_folder(|folder| {
        let root = folder.join(name);
        fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        extract_zip_archive(bytes, &root, repository_folder.is_some())?;
        let search_root = root.join(repository_folder.unwrap_or(Path::new("")));
        if !search_root.is_dir() {
            return Err("The folder in this GitHub link does not exist or has no skills".into());
        }
        let directories = find_skill_directories(&search_root)?;
        let inspected = in_parallel("inspect", &directories, |directory| {
            let Some(skill) = read_skill_metadata(directory) else {
                return Ok(None);
            };
            let wanted = only.is_none_or(|only| {
                skill.name.eq_ignore_ascii_case(only)
                    || directory
                        .file_name()
                        .is_some_and(|folder| folder.eq_ignore_ascii_case(only))
            });
            if !wanted {
                return Ok(None);
            }
            let security_report = inspect_skill_path(directory)?;
            Ok(Some(StagedSkill {
                skill,
                security_report,
                group: group.clone(),
            }))
        })?;
        let skills = inspected.into_iter().flatten().collect::<Vec<_>>();
        if let (true, Some(only)) = (skills.is_empty(), only) {
            return Err(format!(
                "\"{only}\" was not found in the repository; it may have been renamed or removed"
            ));
        }
        if skills.is_empty() {
            return Err("Archive does not contain any skill folders with SKILL.md".into());
        }
        Ok(skills)
    })
}

pub(crate) fn stage_local_skill(source: &Path) -> Result<Vec<StagedSkill>, String> {
    if !source.is_dir() || !source.join("SKILL.md").is_file() {
        return Err("Select a skill directory containing SKILL.md".into());
    }
    with_staging_folder(|folder| {
        // Keep the folder name: it is the skill's name when SKILL.md does not declare one.
        let staged = folder.join(source.file_name().unwrap_or("skill".as_ref()));
        copy_directory(source, &staged)?;
        let skill = read_skill_metadata(&staged)
            .ok_or_else(|| "Could not read skill metadata".to_string())?;
        let security_report = inspect_skill_path(&staged)?;
        Ok(vec![StagedSkill {
            skill,
            security_report,
            group: None,
        }])
    })
}

/// The largest number of skills that are looked at in one archive.
const MAX_SKILLS: usize = 5_000;

pub(crate) fn find_skill_directories(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn visit(path: &Path, depth: usize, found: &mut Vec<PathBuf>) -> Result<(), String> {
        if path.join("SKILL.md").is_file() {
            found.push(path.to_path_buf());
            return Ok(());
        }
        if depth >= 5 || found.len() >= MAX_SKILLS {
            return Ok(());
        }
        for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
            if metadata.is_dir() && !metadata.file_type().is_symlink() {
                visit(&entry.path(), depth + 1, found)?;
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    visit(root, 0, &mut found)?;
    Ok(found)
}

#[tauri::command]
pub(crate) async fn preview_local_skill(source_path: String) -> Result<Vec<StagedSkill>, String> {
    tauri::async_runtime::spawn_blocking(move || stage_local_skill(Path::new(&source_path)))
        .await
        .map_err(|error| format!("Local skill preview task failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn preview_local_archive(source_path: String) -> Result<Vec<StagedSkill>, String> {
    tauri::async_runtime::spawn_blocking(move || preview_local_archive_blocking(source_path))
        .await
        .map_err(|error| format!("Local archive preview task failed: {error}"))?
}

pub(crate) fn preview_local_archive_blocking(
    source_path: String,
) -> Result<Vec<StagedSkill>, String> {
    let path = PathBuf::from(source_path);
    if !path.is_file()
        || !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
    {
        return Err("Select a ZIP archive file".into());
    }
    let metadata = fs::metadata(&path).map_err(|error| error.to_string())?;
    if metadata.len() > 50 * 1024 * 1024 {
        return Err("Archive exceeds the 50 MB import safety limit".into());
    }
    let bytes = fs::read(&path).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > 50 * 1024 * 1024 {
        return Err("Archive exceeds the 50 MB import safety limit".into());
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    stage_archive_bytes(&bytes, &name, None)
}

#[tauri::command]
pub(crate) async fn install_staged_skill(
    staged_path: String,
    group: Option<String>,
) -> Result<Vec<Skill>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        install_staged_skill_blocking(staged_path, group.as_deref())
    })
    .await
    .map_err(|error| format!("Skill installation task failed: {error}"))?
}

/// Copies a reviewed skill into the library. Returns its folder there, and whether it is
/// new: the same skill may already be in the library.
fn copy_staged_skill(
    staged_path: &str,
    skill_storage: &Path,
) -> Result<(Skill, PathBuf, bool), String> {
    let staging_root = app_dir()?
        .join(cli::staging_name("source-staging"))
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let source = PathBuf::from(staged_path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !source.starts_with(&staging_root) || !source.is_dir() || !source.join("SKILL.md").is_file()
    {
        return Err("Selected item is not a valid staged skill".into());
    }
    let skill = read_skill_metadata(&source)
        .ok_or_else(|| "Could not read staged skill metadata".to_string())?;
    let origin = source
        .strip_prefix(&staging_root)
        .ok()
        .and_then(|relative| staged_origin(&staging_root, relative));
    let source_hash = directory_hash(&source)?;
    if let Some(origin) = &origin {
        // The same skill is already here: remember its source, so it can be updated.
        let same = skill_storage.join(safe_destination_name(&skill.name));
        if directory_hash(&same).is_ok_and(|hash| hash == source_hash) {
            let id = format!("{:x}", simple_hash(&same.to_string_lossy()));
            save_origin(&id, origin, &source_hash)?;
            let _ = fs::remove_dir_all(&source);
            return Ok((skill, same, false));
        }
    }
    let destination = new_skill_destination(skill_storage, &skill.name)?;
    if let Err(error) = copy_directory(&source, &destination) {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    if let Some(origin) = &origin {
        let id = format!("{:x}", simple_hash(&destination.to_string_lossy()));
        save_origin(&id, origin, &source_hash)?;
    }
    let _ = fs::remove_dir_all(&source);
    Ok((skill, destination, true))
}

pub(crate) fn install_staged_skill_blocking(
    staged_path: String,
    group: Option<&str>,
) -> Result<Vec<Skill>, String> {
    let group = presets::chosen_group(group)?;
    let _guard = lock_library();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skill_storage = skills_root(&storage);
    let (skill, destination, new) = copy_staged_skill(&staged_path, &skill_storage)?;
    let grouped = add_installed_to_group(group, std::slice::from_ref(&destination));
    if new {
        let report = inspect_skill_path(&destination)?;
        persist_security_report(&report)?;
        // Connected agents get the new skill at once.
        if let Err(error) = reconcile_locked(SETTLE) {
            eprintln!("{error}");
        }
        record_activity("install", &format!("Installed {}", skill.name));
    }
    grouped?;
    scan_central_skills(&skill_storage)
}

fn add_installed_to_group(group: Option<&str>, folders: &[PathBuf]) -> Result<(), String> {
    match group {
        Some(group) if !folders.is_empty() => presets::add_to_group(group, folders)
            .map_err(|error| format!("Installed, but not added to \"{group}\": {error}")),
        _ => Ok(()),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FailedInstall {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BatchInstall {
    pub(crate) skills: Vec<Skill>,
    /// Ids of the skills that are new in the library.
    pub(crate) installed: Vec<String>,
    /// How many were already in the library without a difference.
    pub(crate) unchanged: usize,
    pub(crate) failed: Vec<FailedInstall>,
}

/// Installs several reviewed skills. One that cannot be installed does not stop the others.
/// With a group, the skills are put into it, also those that were already in the library.
#[tauri::command(async)]
pub(crate) fn install_staged_skills(
    staged_paths: Vec<String>,
    group: Option<String>,
) -> Result<BatchInstall, String> {
    let group = presets::chosen_group(group.as_deref())?;
    let _guard = lock_library();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skill_storage = skills_root(&storage);
    let mut destinations = Vec::new();
    let mut known = Vec::new();
    let mut failed = Vec::new();
    for path in staged_paths {
        match copy_staged_skill(&path, &skill_storage) {
            Ok((_, destination, true)) => destinations.push(destination),
            Ok((_, folder, false)) => known.push(folder),
            Err(error) => failed.push(FailedInstall {
                name: Path::new(&path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                path,
                error,
            }),
        }
    }
    let grouped = destinations
        .iter()
        .chain(&known)
        .cloned()
        .collect::<Vec<_>>();
    let grouped = add_installed_to_group(group, &grouped);
    // The skills are installed; a problem from here on must not look like a failed install.
    let reports = in_parallel("inspect", &destinations, |path| {
        Ok(inspect_skill_path(path))
    })?;
    for report in reports {
        if let Err(error) = report.and_then(|report| persist_security_report(&report)) {
            eprintln!("{error}");
        }
    }
    if !destinations.is_empty() {
        if let Err(error) = reconcile_locked(SETTLE) {
            eprintln!("{error}");
        }
        let count = destinations.len();
        let noun = if count == 1 { "skill" } else { "skills" };
        record_activity("install", &format!("Installed {count} {noun}"));
    }
    grouped?;
    Ok(BatchInstall {
        skills: scan_central_skills(&skill_storage)?,
        installed: destinations
            .iter()
            .map(|path| format!("{:x}", simple_hash(&path.to_string_lossy())))
            .collect(),
        unchanged: known.len(),
        failed,
    })
}
