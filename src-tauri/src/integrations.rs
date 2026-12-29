//! Installing library skills into agent directories.

use super::*;

pub(crate) struct InstallationRecord {
    pub(crate) path: PathBuf,
    pub(crate) source_path: PathBuf,
    pub(crate) method: String,
    pub(crate) central_hash: String,
    pub(crate) installed_hash: String,
}

pub(crate) fn create_directory_link(source: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(source, target).map_err(|error| {
            format!("Could not create a directory symbolic link: {error}. Windows Developer Mode or elevated permissions may be required.")
        })
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(source, target).map_err(|error| error.to_string())
    }
}

pub(crate) fn is_directory_link_to(target: &Path, source: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(target) else {
        return false;
    };
    if !metadata.file_type().is_symlink() {
        return false;
    }
    let Ok(linked) = fs::read_link(target) else {
        return false;
    };
    let linked = if linked.is_absolute() {
        linked
    } else {
        target
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(linked)
    };
    let linked = linked.canonicalize().unwrap_or(linked);
    let expected = source
        .canonicalize()
        .unwrap_or_else(|_| source.to_path_buf());
    #[cfg(windows)]
    {
        linked
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        linked == expected
    }
}

pub(crate) fn remove_directory_link(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        fs::remove_dir(path).map_err(|error| error.to_string())
    }
    #[cfg(unix)]
    {
        fs::remove_file(path).map_err(|error| error.to_string())
    }
}

/// Managed integrations as (skill ID, agent ID, installed path).
pub(crate) fn installed_paths(conn: &Connection) -> Result<Vec<(String, String, PathBuf)>, String> {
    let mut statement = conn
        .prepare("SELECT skill_id, agent_id, path FROM installations")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                PathBuf::from(plain_path(&row.get::<_, String>(2)?)),
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

/// Finds this skill in the agent's directory. A different skill can use the same folder
/// name, so the folder must belong to this skill's integration or declare its name.
pub(crate) fn installed_skill_path(
    installations: &[(String, String, PathBuf)],
    agent: &Agent,
    skill: &Skill,
) -> Option<PathBuf> {
    let path = Path::new(agent.skill_path.as_ref()?).join(Path::new(&skill.path).file_name()?);
    if !path.exists() {
        return None;
    }
    let owners = installations
        .iter()
        .filter(|(_, agent_id, installed)| *agent_id == agent.id && *installed == path)
        .map(|(skill_id, _, _)| skill_id)
        .collect::<Vec<_>>();
    let matches = if owners.is_empty() {
        read_skill_metadata(&path).is_some_and(|installed| installed.name == skill.name)
    } else {
        owners.contains(&&skill.id)
    };
    matches.then_some(path)
}

/// Whether an agent has a library skill: "enabled" or "installed" when it does.
pub(crate) fn skill_status(
    installations: &[(String, String, PathBuf)],
    agent: &Agent,
    skill: &Skill,
) -> &'static str {
    let linked = agent.connected
        && agent.skill_path.as_ref().is_some_and(|view| {
            let source = Path::new(&skill.path);
            let entry = Path::new(view).join(source.file_name().unwrap_or_default());
            // A hard-linked folder, or a link to the library skill.
            is_directory_link_to(&entry, source)
                || (!is_link(&entry) && entry.join("SKILL.md").is_file())
        });
    if linked {
        return "enabled";
    } else if agent.connected {
        return "available";
    } else if agent.uses_global_directory {
        return "global";
    }
    let installed = installed_skill_path(installations, agent, skill).is_some();
    let managed = installations
        .iter()
        .any(|(skill_id, agent_id, _)| *skill_id == skill.id && *agent_id == agent.id);
    match (managed, installed) {
        (true, true) => "enabled",
        (true, false) => "broken",
        (false, true) => "installed",
        (false, false) => "available",
    }
}

#[tauri::command(async)]
pub(crate) fn get_capability_matrix() -> Result<Vec<CapabilityEntry>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "No central skill storage configured".to_string())?;
    let skills = scan_central_skills(&skills_root(&storage))?;
    let agents = detect_agents()?;
    let conn = db()?;
    let installations = installed_paths(&conn)?;
    let mut entries = Vec::new();
    for skill in skills {
        for agent in &agents {
            let global = agent.uses_global_directory;
            let installed_path = installed_skill_path(&installations, agent, &skill);
            let installed = installed_path.is_some();
            let managed = installations
                .iter()
                .any(|(skill_id, agent_id, _)| *skill_id == skill.id && *agent_id == agent.id);
            let status = skill_status(&installations, agent, &skill);
            let linked = agent.connected && status == "enabled";
            entries.push(CapabilityEntry {
                skill_id: skill.id.clone(),
                skill_name: skill.name.clone(),
                agent_id: agent.id.clone(),
                agent_name: agent.name.clone(),
                status: status.into(),
                managed,
                connected: agent.connected,
                detail: if linked {
                    format!(
                        "Linked from the global directory. {} finds it in its own skill folder; nothing is copied.",
                        agent.name
                    )
                } else if agent.connected {
                    format!("Turned off for {}. The skill stays in the global directory.", agent.name)
                } else if global {
                    "This agent is set to the global skill directory. Most agents do not look there on their own; use the agent's own folder so it finds skills automatically.".into()
                } else if managed && !installed {
                    "UASM integration is recorded, but its destination is missing or broken; synchronize again to repair it.".into()
                } else if installed {
                    format!(
                        "{} at {}. Runtime access is not verified.",
                        if managed {
                            "Enabled UASM integration"
                        } else {
                            "Unmanaged skill directory"
                        },
                        installed_path.unwrap_or_default().display()
                    )
                } else {
                    "Skill is in central storage but has not been detected in this agent's configured directory. Runtime use is not verified.".into()
                },
            });
        }
    }
    Ok(entries)
}

/// Forgets integrations whose central skill was deleted outside UASM; nothing in the app
/// could remove them. Copies stay in the agent's directory, and dangling links are deleted.
pub(crate) fn release_missing_integrations(only_agent: Option<&str>) -> Result<(), String> {
    if storage_path()?.is_none() {
        return Ok(());
    }
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT skill_id, agent_id, path, source_path, method FROM installations")
        .map_err(|error| error.to_string())?;
    let records = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                PathBuf::from(row.get::<_, String>(2)?),
                PathBuf::from(row.get::<_, String>(3)?),
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    for (skill_id, agent_id, path, source, method) in records {
        if only_agent.is_some_and(|only| only != agent_id) || source.exists() {
            continue;
        }
        if method == "link" && is_directory_link_to(&path, &source) {
            remove_directory_link(&path)?;
        }
        conn.execute(
            "DELETE FROM installations WHERE skill_id=?1 AND agent_id=?2",
            params![skill_id, agent_id],
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub(crate) fn sync_skill(
    skill_path: String,
    agent_ids: Vec<String>,
    mode: String,
) -> Result<Vec<Agent>, String> {
    let _guard = lock_library();
    if mode != "copy" && mode != "link" {
        return Err("Choose either a managed copy or a directory symbolic link".to_string());
    }
    if agent_ids.is_empty() {
        return Err("Select at least one agent to synchronize with".to_string());
    }
    let storage = storage_path()?.ok_or_else(|| "No central storage configured".to_string())?;
    let skill_root = skills_root(&storage);
    let input_source = PathBuf::from(&skill_path);
    let skill_id = format!("{:x}", simple_hash(&input_source.to_string_lossy()));
    let source = input_source
        .canonicalize()
        .map_err(|error| format!("Skill source is unavailable: {error}"))?;
    let canonical_root = skill_root
        .canonicalize()
        .map_err(|error| format!("Central skill storage is unavailable: {error}"))?;
    if !source.starts_with(&canonical_root) || !source.join("SKILL.md").is_file() {
        return Err(
            "Only a centrally managed skill with a SKILL.md file can be synchronized".to_string(),
        );
    }
    let skill_name = source
        .file_name()
        .ok_or_else(|| "Invalid skill path".to_string())?
        .to_string_lossy()
        .to_string();
    let source_hash = directory_hash(&source)?;
    let agents = detect_agents()?;
    let conn = db()?;
    let mut plans = Vec::new();
    let mut seen_agents = HashSet::new();
    for agent_id in agent_ids {
        if !seen_agents.insert(agent_id.clone()) {
            continue;
        }
        let agent = agents
            .iter()
            .find(|a| a.id == agent_id)
            .ok_or_else(|| format!("Unknown agent: {agent_id}"))?;
        if agent.connected {
            return Err(format!(
                "{} is connected to the global directory and receives skills automatically",
                agent.name
            ));
        }
        if agent.uses_global_directory {
            return Err(format!(
                "{} is set to the global skill directory; switch it to its own folder in Coding Agents to synchronize skills to it",
                agent.name
            ));
        }
        let target_root = agent
            .skill_path
            .as_ref()
            .ok_or_else(|| format!("No skill directory configured for {}", agent.name))?;
        let target = PathBuf::from(target_root).join(&skill_name);
        let record = conn
            .query_row(
                "SELECT path, source_path, method, central_hash, installed_hash FROM installations
                 WHERE skill_id=?1 AND agent_id=?2",
                params![skill_id, agent_id],
                |row| {
                    Ok(InstallationRecord {
                        path: PathBuf::from(plain_path(&row.get::<_, String>(0)?)),
                        source_path: PathBuf::from(row.get::<_, String>(1)?),
                        method: row.get(2)?,
                        central_hash: row.get(3)?,
                        installed_hash: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(record) = &record {
            if record.path != target
                || record.method != mode
                || record.source_path.canonicalize().ok().as_ref() != Some(&source)
            {
                return Err(format!(
                    "{} has an existing UASM integration at a different path or using a different method; remove it before changing the integration",
                    agent.name
                ));
            }
        } else if fs::symlink_metadata(&target).is_ok() {
            return Err(format!(
                "{} already has a skill named '{skill_name}' that UASM does not manage; it was left unchanged",
                agent.name
            ));
        }
        fs::create_dir_all(target_root).map_err(|error| error.to_string())?;
        plans.push((agent_id, agent.name.clone(), target, record));
    }

    for (_, agent_name, target, record) in &plans {
        if let Some(record) = record {
            if record.source_path.canonicalize().ok().as_ref() != Some(&source) {
                return Err(format!(
                    "{agent_name}'s recorded integration points to a different central skill"
                ));
            }
            if fs::symlink_metadata(target).is_ok() {
                if mode == "link" {
                    if !is_directory_link_to(target, &source) {
                        return Err(format!(
                            "{agent_name}'s recorded symbolic link was changed; it was left untouched"
                        ));
                    }
                } else {
                    if !target.is_dir() {
                        return Err(format!(
                            "{agent_name}'s recorded managed copy is not a directory; it was left untouched"
                        ));
                    }
                    let installed_hash = directory_hash(target).map_err(|error| {
                        format!("{agent_name}'s installed skill could not be verified: {error}")
                    })?;
                    if installed_hash != record.installed_hash {
                        return Err(format!(
                            "{agent_name}'s installed copy has local changes; UASM will not overwrite it"
                        ));
                    }
                }
            }
        }
    }

    for (agent_id, agent_name, target, record) in plans {
        if mode == "link" {
            if fs::symlink_metadata(&target).is_ok() {
                if !is_directory_link_to(&target, &source) {
                    return Err(format!(
                        "{agent_name}'s recorded symbolic link was changed; it was left untouched"
                    ));
                }
                continue;
            }
            create_directory_link(&source, &target)?;
            let result = conn.execute(
                "INSERT INTO installations(skill_id, agent_id, path, source_path, method, central_hash, installed_hash)
                 VALUES (?1, ?2, ?3, ?4, 'link', ?5, '')
                 ON CONFLICT(skill_id, agent_id) DO UPDATE SET
                    path=excluded.path, source_path=excluded.source_path, method=excluded.method,
                    central_hash=excluded.central_hash, installed_hash=excluded.installed_hash",
                params![
                    skill_id,
                    agent_id,
                    target.to_string_lossy().to_string(),
                    source.to_string_lossy().to_string(),
                    source_hash
                ],
            );
            if let Err(error) = result {
                let _ = remove_directory_link(&target);
                return Err(format!("Could not record the integration: {error}"));
            }
            continue;
        }

        if let Some(record) = &record {
            if target.is_dir() {
                let installed_hash = directory_hash(&target).map_err(|error| {
                    format!("{agent_name}'s installed skill could not be verified: {error}")
                })?;
                if installed_hash != record.installed_hash {
                    return Err(format!(
                        "{agent_name}'s installed copy has local changes; UASM will not overwrite it"
                    ));
                }
                if source_hash == record.central_hash {
                    continue;
                }
            }
        }

        let parent = target
            .parent()
            .ok_or_else(|| "Invalid integration destination".to_string())?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos();
        let staging = parent.join(format!(".{skill_name}.uasm-stage-{nonce}"));
        if let Err(error) = copy_directory(&source, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        let staged_hash = match directory_hash(&staging) {
            Ok(hash) => hash,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        if staged_hash != source_hash {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Staged copy verification failed for {agent_name}"));
        }

        let mut backup_path = None;
        let mut cleanup_error = None;
        if target.is_dir() {
            let backup = storage
                .join("Backups")
                .join(format!("sync-{nonce}"))
                .join(&agent_id)
                .join(&skill_name);
            if let Err(error) = copy_directory(&target, &backup) {
                let _ = fs::remove_dir_all(&staging);
                let _ = fs::remove_dir_all(&backup);
                return Err(format!("Could not back up the previous copy: {error}"));
            }
            backup_path = Some(backup);
            let displaced = parent.join(format!(".{skill_name}.uasm-old-{nonce}"));
            fs::rename(&target, &displaced).map_err(|error| {
                let _ = fs::remove_dir_all(&staging);
                format!("Could not stage the previous copy for replacement: {error}")
            })?;
            if let Err(error) = fs::rename(&staging, &target) {
                let rollback = fs::rename(&displaced, &target);
                let _ = fs::remove_dir_all(&staging);
                return Err(format!(
                    "Could not install the updated copy: {error}{}",
                    rollback
                        .err()
                        .map(|rollback| format!("; rollback also failed: {rollback}"))
                        .unwrap_or_default()
                ));
            }
            if let Err(error) = fs::remove_dir_all(&displaced) {
                cleanup_error = Some(format!(
                    "The copy was updated, but its temporary old directory could not be removed: {error}"
                ));
            }
        } else {
            fs::rename(&staging, &target).map_err(|error| {
                let _ = fs::remove_dir_all(&staging);
                error.to_string()
            })?;
        }

        let result = conn.execute(
            "INSERT INTO installations(skill_id, agent_id, path, source_path, method, central_hash, installed_hash)
             VALUES (?1, ?2, ?3, ?4, 'copy', ?5, ?6)
             ON CONFLICT(skill_id, agent_id) DO UPDATE SET
                path=excluded.path, source_path=excluded.source_path, method=excluded.method,
                central_hash=excluded.central_hash, installed_hash=excluded.installed_hash",
            params![
                skill_id,
                agent_id,
                target.to_string_lossy().to_string(),
                source.to_string_lossy().to_string(),
                source_hash,
                staged_hash
            ],
        );
        if let Err(error) = result {
            let rollback = if let Some(backup) = &backup_path {
                fs::remove_dir_all(&target).and_then(|_| {
                    copy_directory(backup, &target)
                        .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error))
                })
            } else {
                fs::remove_dir_all(&target)
            };
            return Err(format!(
                "The copy management record could not be saved: {error}.{} Recovery backup: {}",
                rollback
                    .err()
                    .map(|rollback| format!(" Rollback also failed: {rollback}."))
                    .unwrap_or_default(),
                backup_path
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "none".to_string())
            ));
        }
        if let Some(error) = cleanup_error {
            return Err(format!(
                "{error}. Recovery backup: {}",
                backup_path
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "none".to_string())
            ));
        }
    }
    detect_agents()
}

#[tauri::command(async)]
pub(crate) fn uninstall_skill(agent_id: String, skill_id: String) -> Result<Vec<Agent>, String> {
    let _guard = lock_library();
    let conn = db()?;
    let record = conn
        .query_row(
            "SELECT path, source_path, method, central_hash, installed_hash FROM installations
             WHERE skill_id=?1 AND agent_id=?2",
            params![skill_id, agent_id],
            |row| {
                Ok(InstallationRecord {
                    path: PathBuf::from(plain_path(&row.get::<_, String>(0)?)),
                    source_path: PathBuf::from(row.get::<_, String>(1)?),
                    method: row.get(2)?,
                    central_hash: row.get(3)?,
                    installed_hash: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "UASM has no managed integration record for this skill".to_string())?;
    let source = record.source_path;
    let agent = detect_agents()?
        .into_iter()
        .find(|agent| agent.id == agent_id)
        .ok_or_else(|| "The configured agent no longer exists".to_string())?;
    let expected_path = agent
        .skill_path
        .as_ref()
        .map(|path| PathBuf::from(path).join(source.file_name().unwrap_or_default()))
        .ok_or_else(|| "The agent has no configured skill directory".to_string())?;
    if expected_path != record.path {
        return Err(
            "The agent's configured skill directory changed; UASM left the integration untouched"
                .to_string(),
        );
    }
    match fs::symlink_metadata(&record.path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not verify the integration path: {error}")),
        Ok(_) if record.method == "link" => {
            if !is_directory_link_to(&record.path, &source) {
                return Err(
                    "The recorded symbolic link was changed; UASM left it untouched".to_string(),
                );
            }
            remove_directory_link(&record.path)?;
        }
        Ok(_) => {
            if !record.path.is_dir() || directory_hash(&record.path)? != record.installed_hash {
                return Err(
                    "The installed copy has local changes; UASM left it untouched".to_string(),
                );
            }
            fs::remove_dir_all(&record.path).map_err(|error| error.to_string())?;
        }
    }
    conn.execute(
        "DELETE FROM installations WHERE skill_id=?1 AND agent_id=?2",
        params![skill_id, agent_id],
    )
    .map_err(|error| {
        format!("Removed the integration, but could not clear its management record: {error}")
    })?;
    detect_agents()
}

/// Removes a library skill and what UASM knows about it. The caller holds the library lock.
pub(crate) fn remove_skill_locked(skill_path: String) -> Result<Vec<Skill>, String> {
    let storage = storage_path()?.ok_or_else(|| "No central storage configured".to_string())?;
    let path = PathBuf::from(skill_path);
    let skill_storage = skills_root(&storage);
    if !path.starts_with(&skill_storage) {
        return Err("Only centrally managed skills can be removed".to_string());
    }
    let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("The selected skill is not a regular managed directory".into());
    }
    let mut conn = db()?;
    let skill_id = format!("{:x}", simple_hash(&path.to_string_lossy()));
    let active_integrations: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM installations WHERE skill_id=?1",
            [&skill_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if active_integrations > 0 {
        return Err("Uninstall this skill from its agent integrations before removing it from central storage".to_string());
    }
    let parent = path
        .parent()
        .ok_or_else(|| "The selected skill has no parent directory".to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let tombstone = parent.join(format!(".uasm-remove-{skill_id}-{nonce}"));
    fs::rename(&path, &tombstone)
        .map_err(|error| format!("Could not stage skill removal: {error}"))?;
    let result = (|| -> Result<(), String> {
        let transaction = conn.transaction().map_err(|error| error.to_string())?;
        transaction
            .execute(
                "DELETE FROM shortcut_bindings WHERE skill_id=?1",
                [&skill_id],
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "DELETE FROM invocation_profiles WHERE skill_id=?1",
                [&skill_id],
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute("DELETE FROM skill_origins WHERE skill_id=?1", [&skill_id])
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "DELETE FROM skill_tags WHERE skill_folder=?1",
                [folder_key(&path)],
            )
            .map_err(|error| error.to_string())?;
        tagging::forget_tagged(&transaction, &folder_key(&path))?;
        transaction
            .execute(
                "DELETE FROM security_reports WHERE skill_id=?1",
                [&skill_id],
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute(
                "DELETE FROM skill_category_overrides WHERE skill_id=?1",
                [&skill_id],
            )
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())
    })();
    if let Err(error) = result {
        let rollback = fs::rename(&tombstone, &path);
        return Err(format!(
            "Could not remove the skill from UASM: {error}{}",
            rollback
                .err()
                .map(|rollback| format!("; restoring the skill folder also failed: {rollback}"))
                .unwrap_or_default()
        ));
    }
    fs::remove_dir_all(&tombstone).map_err(|error| {
        format!(
            "Skill was removed from UASM, but cleanup failed at {}: {error}",
            tombstone.display()
        )
    })?;
    let removed = path.file_name().unwrap_or_default().to_string_lossy();
    record_activity("remove", &format!("Removed {removed} from the library"));
    // Connected agents lose their link to the removed skill.
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    Ok(scan_central_skills(&skill_storage)?)
}

#[tauri::command(async)]
pub(crate) fn remove_skill<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    skill_path: String,
) -> Result<Vec<Skill>, String> {
    let _guard = lock_library();
    let skill_id = format!("{:x}", simple_hash(&skill_path));
    let shortcut: Option<String> = db()?
        .query_row(
            "SELECT accelerator FROM shortcut_bindings WHERE skill_id=?1",
            [&skill_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let skills = remove_skill_locked(skill_path)?;
    // The shortcut of a removed skill does nothing, so a failure here is harmless.
    if let Some(accelerator) = shortcut {
        let _ = app.global_shortcut().unregister(accelerator.as_str());
    }
    Ok(skills)
}
