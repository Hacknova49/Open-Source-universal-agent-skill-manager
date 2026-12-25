//! Settings, the database, and the location of the skill library.

use super::*;

pub(crate) static STORAGE_WATCHER: OnceLock<Mutex<Option<RecommendedWatcher>>> = OnceLock::new();

pub(crate) fn update_storage_watcher(app: &tauri::AppHandle) -> Result<(), String> {
    let watcher_state = STORAGE_WATCHER.get_or_init(|| Mutex::new(None));
    let mut current = watcher_state
        .lock()
        .map_err(|error| format!("Could not update storage watcher: {error}"))?;
    *current = None;
    let Some(storage) = storage_path()? else {
        return Ok(());
    };
    let root = skills_root(&storage);
    if !root.is_dir() {
        return Ok(());
    }
    let app = app.clone();
    let mut watcher = RecommendedWatcher::new(
        move |result: notify::Result<notify::Event>| match result {
            Ok(event)
                if matches!(
                    event.kind,
                    EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                ) =>
            {
                if let Err(error) = app.emit("uasm://storage-changed", ()) {
                    eprintln!("Could not notify the UI about a skill storage change: {error}");
                }
            }
            Ok(_) => {}
            Err(error) => eprintln!("Skill storage watcher error: {error}"),
        },
        Config::default(),
    )
    .map_err(|error| format!("Could not watch skill storage: {error}"))?;
    watcher
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|error| format!("Could not watch skill storage: {error}"))?;
    *current = Some(watcher);
    Ok(())
}

/// Settings key: agents without their own choice use the central library directly.
pub(crate) const GLOBAL_DIRECTORY_DEFAULT: &str = "agents_use_global_directory";

pub(crate) fn app_dir() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let base = std::env::var("APPDATA")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("USERPROFILE")
                .ok()
                .map(|p| PathBuf::from(p).join("AppData").join("Roaming"))
        })
        .ok_or_else(|| "Could not resolve application data directory".to_string())?;
    #[cfg(target_os = "macos")]
    let base = std::env::var("HOME")
        .map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
        .map_err(|_| "Could not resolve the macOS application support directory".to_string())?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| "Could not resolve the Linux configuration directory".to_string())?;
    let dir = base.join("Universal Agent Skill Manager");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(crate) fn settings_path() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("settings.json"))
}

pub(crate) fn db_path() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("uasm.sqlite"))
}

/// The library chosen by the user, whether or not it can be reached right now.
pub(crate) fn configured_storage_path() -> Result<Option<PathBuf>, String> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let raw = value.get("storagePath").and_then(|v| v.as_str());
    Ok(raw.map(PathBuf::from))
}

pub(crate) fn storage_path() -> Result<Option<PathBuf>, String> {
    Ok(configured_storage_path()?.filter(|path| path.exists()))
}

/// Replaces the settings file in one step, so a crash or a concurrent read never sees
/// half of it.
pub(crate) fn save_storage_path(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    let json = serde_json::json!({ "storagePath": path.to_string_lossy() });
    let settings = settings_path()?;
    let staged = settings.with_extension("json.tmp");
    fs::write(
        &staged,
        serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&staged, &settings).map_err(|e| e.to_string())
}

/// Held by commands that change the library or its integrations. They run outside the
/// main thread, so without it two of them could change the same files at once.
pub(crate) fn lock_library() -> std::sync::MutexGuard<'static, ()> {
    static LIBRARY: Mutex<()> = Mutex::new(());
    LIBRARY.lock().unwrap_or_else(|error| error.into_inner())
}

pub(crate) fn skills_root(storage: &Path) -> PathBuf {
    let nested = storage.join("Skills");
    if nested.is_dir() {
        nested
    } else {
        storage.to_path_buf()
    }
}

pub(crate) fn initialize_storage_layout(storage: &Path) -> Result<(), String> {
    fs::create_dir_all(storage).map_err(|error| error.to_string())?;
    let has_legacy_skills = !storage.join("Skills").is_dir() && !scan_directory(storage).is_empty();
    for folder in ["Imports", "Exports", "Backups", "Cache", "Config"] {
        fs::create_dir_all(storage.join(folder)).map_err(|error| error.to_string())?;
    }
    if !has_legacy_skills {
        for category in [
            "Development",
            "AI-ML",
            "Data-Science",
            "Design",
            "DevOps",
            "Research",
            "Automation",
        ] {
            fs::create_dir_all(storage.join("Skills").join(category))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Unreadable entries are skipped: the size is informational and must not stop the app
/// from loading, for example when the library is a drive root with protected folders.
pub(crate) fn storage_usage_bytes(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            if metadata.is_dir() {
                pending.push(entry.path());
            } else {
                total = total.saturating_add(metadata.len());
            }
        }
    }
    total
}

pub(crate) fn db() -> Result<Connection, String> {
    let conn = Connection::open(db_path()?).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE IF NOT EXISTS agent_paths (
            agent_id TEXT PRIMARY KEY,
            path TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS custom_agents (
            agent_id TEXT PRIMARY KEY,
            name TEXT NOT NULL COLLATE NOCASE UNIQUE,
            skill_path TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS shortcut_bindings (
            skill_id TEXT PRIMARY KEY,
            accelerator TEXT NOT NULL UNIQUE
         );
         CREATE TABLE IF NOT EXISTS invocation_profiles (
            skill_id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS skill_category_overrides (
            skill_id TEXT PRIMARY KEY,
            category TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS skill_sources (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            url TEXT NOT NULL UNIQUE,
            description TEXT NOT NULL,
            category TEXT NOT NULL,
            built_in INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS security_reports (
            skill_id TEXT PRIMARY KEY,
            inspected_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            risk_level TEXT NOT NULL,
            findings_json TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS mcp_config_paths (
            path TEXT PRIMARY KEY,
            label TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS installations (
            skill_id TEXT NOT NULL,
            agent_id TEXT NOT NULL,
            path TEXT NOT NULL,
            source_path TEXT NOT NULL,
            method TEXT NOT NULL,
            central_hash TEXT NOT NULL,
            installed_hash TEXT NOT NULL,
            PRIMARY KEY(skill_id, agent_id)
         );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}
