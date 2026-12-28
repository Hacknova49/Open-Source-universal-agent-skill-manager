//! Managing the central skill library: moving, backup, and restore.

use super::*;

#[tauri::command(async)]
pub(crate) fn get_app_state() -> Result<AppState, String> {
    let storage = storage_path()?;
    let skills = if let Some(path) = storage.as_deref() {
        scan_central_skills(&skills_root(path))?
    } else {
        Vec::new()
    };
    let storage_size_bytes = storage
        .as_deref()
        .map(|storage| storage_usage_bytes(storage).saturating_sub(mirrored_bytes(storage)))
        .unwrap_or(0);
    let agents = detect_agents()?;
    Ok(AppState {
        initialized: storage.is_some(),
        missing_storage_path: configured_storage_path()?
            .filter(|path| !path.exists())
            .map(|path| path.to_string_lossy().to_string()),
        skills_path: storage
            .as_deref()
            .map(|path| skills_root(path).to_string_lossy().to_string()),
        downloads_path: app_dir()?
            .join(cli::staging_name("source-staging"))
            .to_string_lossy()
            .to_string(),
        storage_path: storage.map(|p| p.to_string_lossy().to_string()),
        storage_size_bytes,
        auto_connect: auto_connect_enabled(&db()?)?,
        agents,
        skills,
    })
}

#[tauri::command(async)]
pub(crate) fn set_storage_directory(
    app: tauri::AppHandle,
    path: String,
) -> Result<AppState, String> {
    let _guard = lock_library();
    let path = PathBuf::from(path);
    initialize_storage_layout(&path)?;
    save_storage_path(&path)?;
    if let Err(error) = update_storage_watcher(&app) {
        eprintln!("{error}");
    }
    get_app_state()
}

#[tauri::command(async)]
pub(crate) fn set_skill_category(skill_id: String, category: String) -> Result<Vec<Skill>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    if !scan_directory(&skills_root(&storage))
        .iter()
        .any(|skill| skill.id == skill_id)
    {
        return Err("The selected skill is not in central storage".into());
    }
    let category = category.trim();
    if category.chars().count() > 48 || category.chars().any(char::is_control) {
        return Err(
            "Category names must be at most 48 characters and contain no control characters".into(),
        );
    }
    let conn = db()?;
    if category.is_empty() {
        conn.execute(
            "DELETE FROM skill_category_overrides WHERE skill_id=?1",
            [&skill_id],
        )
        .map_err(|error| error.to_string())?;
    } else {
        conn.execute(
            "INSERT INTO skill_category_overrides(skill_id, category) VALUES (?1, ?2)
             ON CONFLICT(skill_id) DO UPDATE SET category=excluded.category",
            params![skill_id, category],
        )
        .map_err(|error| error.to_string())?;
    }
    scan_central_skills(&skills_root(&storage))
}

/// Plans (source, target, current skill ID) for each skill. `old_root` must be the
/// configured path, not a canonicalized one: skill IDs are hashes of the path text,
/// and Windows canonicalization adds a `\\?\` prefix that would change them.
pub(crate) fn relocation_plans(
    old_root: &Path,
    target_root: &Path,
) -> Result<Vec<(PathBuf, PathBuf, String)>, String> {
    let mut plans = Vec::new();
    for skill in scan_directory(old_root) {
        let source = PathBuf::from(&skill.path);
        let relative = source
            .strip_prefix(old_root)
            .map_err(|error| error.to_string())?;
        let target = target_root.join(relative);
        if target.exists() {
            return Err(format!(
                "Storage move stopped because '{}' already exists at the destination",
                target.display()
            ));
        }
        plans.push((source, target, skill.id));
    }
    Ok(plans)
}

#[tauri::command(async)]
pub(crate) fn move_storage_directory(
    app: tauri::AppHandle,
    path: String,
) -> Result<AppState, String> {
    let _guard = lock_library();
    let old_storage =
        storage_path()?.ok_or_else(|| "No central storage is configured".to_string())?;
    let destination = PathBuf::from(path);
    fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let destination_root = destination
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let old_storage_root = old_storage
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if old_storage_root == destination_root {
        return get_app_state();
    }
    release_missing_integrations(None)?;
    let active_integrations: i64 = db()?
        .query_row("SELECT COUNT(*) FROM installations", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if active_integrations > 0 {
        return Err(
            "Uninstall managed agent integrations before relocating central storage, then synchronize them again at the new location".into(),
        );
    }
    let old_root = skills_root(&old_storage)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if old_root.starts_with(&destination_root) || destination_root.starts_with(&old_root) {
        return Err(
            "The new storage location cannot be inside or contain the current skill directory"
                .into(),
        );
    }
    initialize_storage_layout(&destination)?;
    let target_root = skills_root(&destination);
    let plans = relocation_plans(&skills_root(&old_storage), &target_root)?;
    for (_, target, _) in &plans {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    let mut created = Vec::new();
    for (source, target, _) in &plans {
        created.push(target.clone());
        if let Err(error) = copy_directory(source, target) {
            for created_path in created.iter().rev() {
                let _ = fs::remove_dir_all(created_path);
            }
            return Err(format!(
                "Could not copy skill to new storage; the old library remains unchanged: {error}"
            ));
        }
    }
    let update_result = (|| -> Result<(), String> {
        let mut connection = db()?;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        for (_, target, old_skill_id) in &plans {
            let skill = read_skill_metadata(target).ok_or_else(|| {
                format!("Could not verify relocated skill at {}", target.display())
            })?;
            transaction
                .execute(
                    "UPDATE OR REPLACE shortcut_bindings SET skill_id=?1 WHERE skill_id=?2",
                    params![skill.id, old_skill_id],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "UPDATE OR REPLACE skill_origins SET skill_id=?1 WHERE skill_id=?2",
                    params![skill.id, old_skill_id],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "UPDATE OR REPLACE security_reports SET skill_id=?1 WHERE skill_id=?2",
                    params![skill.id, old_skill_id],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "UPDATE OR REPLACE invocation_profiles SET skill_id=?1 WHERE skill_id=?2",
                    params![skill.id, old_skill_id],
                )
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "UPDATE OR REPLACE skill_category_overrides SET skill_id=?1 WHERE skill_id=?2",
                    params![skill.id, old_skill_id],
                )
                .map_err(|error| error.to_string())?;
        }
        save_storage_path(&destination)?;
        transaction.commit().map_err(|error| error.to_string())
    })();
    if let Err(error) = update_result {
        let _ = save_storage_path(&old_storage);
        for created_path in created.iter().rev() {
            let _ = fs::remove_dir_all(created_path);
        }
        return Err(format!(
            "Could not activate the new storage location; the old library remains active: {error}"
        ));
    }
    // Connected agents follow the library to its new place.
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    if let Err(error) = update_storage_watcher(&app) {
        eprintln!("{error}");
    }
    get_app_state()
}

#[tauri::command(async)]
pub(crate) fn create_storage_backup() -> Result<String, String> {
    let _guard = lock_library();
    let storage = storage_path()?.ok_or_else(|| "No central storage is configured".to_string())?;
    let skills_root = skills_root(&storage);
    let backups = storage.join("Backups");
    fs::create_dir_all(&backups).map_err(|error| error.to_string())?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let backup_root = backups.join(format!("uasm-backup-{timestamp}"));
    fs::create_dir(&backup_root).map_err(|error| error.to_string())?;
    let result = (|| {
        let mut categories = HashMap::new();
        for skill in scan_central_skills(&skills_root)? {
            let source = PathBuf::from(&skill.path);
            let relative = source
                .strip_prefix(&skills_root)
                .map_err(|error| error.to_string())?;
            categories.insert(relative.to_string_lossy().to_string(), skill.category);
            let destination = backup_root.join(relative);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            copy_directory(&source, &destination)?;
        }
        fs::write(
            backup_root.join("uasm-metadata.json"),
            serde_json::to_vec_pretty(&categories).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        fs::remove_dir_all(&backup_root)
            .map_err(|cleanup| format!("{error}; backup cleanup failed: {cleanup}"))?;
        return Err(error);
    }
    Ok(backup_root.to_string_lossy().to_string())
}

#[tauri::command(async)]
pub(crate) fn restore_storage_backup(backup_path: String) -> Result<RestoreResult, String> {
    let _guard = lock_library();
    let storage = storage_path()?.ok_or_else(|| "No central storage is configured".to_string())?;
    let backup = PathBuf::from(backup_path)
        .canonicalize()
        .map_err(|error| error.to_string())?;
    // Backups can come from another location, such as a library that was moved.
    let in_backups_folder = storage
        .join("Backups")
        .canonicalize()
        .is_ok_and(|root| backup.starts_with(&root) && backup != root);
    if !backup.is_dir() || !(in_backups_folder || backup.join("uasm-metadata.json").is_file()) {
        return Err("Choose a UASM backup folder, such as uasm-backup-1234567890".into());
    }
    let skill_storage = skills_root(&storage);
    let category_manifest_path = backup.join("uasm-metadata.json");
    let category_manifest: HashMap<String, String> =
        match fs::symlink_metadata(&category_manifest_path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
            Err(error) => return Err(error.to_string()),
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                return Err("Backup category metadata must be a regular file".into());
            }
            Ok(_) => serde_json::from_slice(
                &fs::read(&category_manifest_path).map_err(|error| error.to_string())?,
            )
            .map_err(|error| format!("Backup category metadata is invalid: {error}"))?,
        };
    let staged_skills = scan_directory(&backup);
    if staged_skills.is_empty() {
        return Err("This backup does not contain any skills".into());
    }
    let mut skipped = 0;
    let mut plans = Vec::new();
    for skill in staged_skills {
        let source = PathBuf::from(&skill.path);
        let relative = source
            .strip_prefix(&backup)
            .map_err(|error| error.to_string())?;
        // Links could bring in files from outside the backup.
        if source
            .ancestors()
            .take_while(|folder| *folder != backup.as_path())
            .any(is_link)
        {
            return Err(format!(
                "The backup contains a link instead of a folder: {}",
                relative.display()
            ));
        }
        let category = category_manifest
            .get(&relative.to_string_lossy().to_string())
            .cloned()
            .unwrap_or_else(|| skill.category.clone());
        let category = if category.trim().is_empty() {
            skill.category.clone()
        } else {
            category.trim().to_string()
        };
        if category.chars().count() > 48 || category.chars().any(char::is_control) {
            return Err("Backup contains an invalid category name".into());
        }
        let destination = skill_storage.join(relative);
        if destination.exists() {
            skipped += 1;
            continue;
        }
        plans.push((source, destination, category));
    }
    for (_, destination, _) in &plans {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    let mut created = Vec::new();
    for (source, destination, _) in &plans {
        created.push(destination.clone());
        if let Err(error) = copy_directory(&source, &destination) {
            for created_path in created.iter().rev() {
                let _ = fs::remove_dir_all(created_path);
            }
            return Err(format!(
                "Restore failed; previously copied skills were rolled back: {error}"
            ));
        }
    }
    let category_result = (|| -> Result<(), String> {
        let mut connection = db()?;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;
        for (_, destination, category) in &plans {
            let skill = read_skill_metadata(destination).ok_or_else(|| {
                format!(
                    "Could not verify restored skill at {}",
                    destination.display()
                )
            })?;
            transaction
                .execute(
                    "INSERT INTO skill_category_overrides(skill_id, category) VALUES (?1, ?2)
                     ON CONFLICT(skill_id) DO UPDATE SET category=excluded.category",
                    params![skill.id, category],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction.commit().map_err(|error| error.to_string())
    })();
    if let Err(error) = category_result {
        for created_path in created.iter().rev() {
            let _ = fs::remove_dir_all(created_path);
        }
        return Err(format!(
            "Restore failed; copied skills were rolled back: {error}"
        ));
    }
    // The skills are restored; a problem from here on must not look like a failure to do so.
    let restored = plans
        .iter()
        .map(|(_, destination, _)| destination)
        .collect::<Vec<_>>();
    let reports = in_parallel("inspect", &restored, |path| Ok(inspect_skill_path(path)));
    for report in reports.into_iter().flatten() {
        if let Err(error) = report.and_then(|report| persist_security_report(&report)) {
            eprintln!("{error}");
        }
    }
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    Ok(RestoreResult {
        state: get_app_state()?,
        restored: plans.len(),
        skipped,
    })
}
