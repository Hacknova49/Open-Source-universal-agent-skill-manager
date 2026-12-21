use reqwest::blocking::Client;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::ZipArchive;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Agent {
    id: String,
    name: String,
    detected: bool,
    executable_found: bool,
    config_path: Option<String>,
    skill_path: Option<String>,
    manual_path: Option<String>,
    skill_count: usize,
    supports_native_skills: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Skill {
    id: String,
    name: String,
    description: String,
    category: String,
    path: String,
    source: String,
    version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppState {
    initialized: bool,
    storage_path: Option<String>,
    agents: Vec<Agent>,
    skills: Vec<Skill>,
}

fn app_dir() -> Result<PathBuf, String> {
    let base = std::env::var("APPDATA")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("USERPROFILE").ok().map(|p| PathBuf::from(p).join("AppData").join("Roaming")))
        .ok_or_else(|| "Could not resolve application data directory".to_string())?;
    let dir = base.join("Universal Agent Skill Manager");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn settings_path() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("settings.json"))
}

fn db_path() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("uasm.sqlite"))
}

fn storage_path() -> Result<Option<PathBuf>, String> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let raw = value.get("storagePath").and_then(|v| v.as_str());
    Ok(raw.map(PathBuf::from).filter(|p| p.exists()))
}

fn save_storage_path(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    let json = serde_json::json!({ "storagePath": path.to_string_lossy() });
    fs::write(settings_path()?, serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn db() -> Result<Connection, String> {
    let conn = Connection::open(db_path()?).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE IF NOT EXISTS agent_paths (
            agent_id TEXT PRIMARY KEY,
            path TEXT NOT NULL
         );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn is_executable(name: &str) -> bool {
    Command::new("where")
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn agent_definitions() -> Vec<(String, String, PathBuf, PathBuf, bool, Option<&'static str>)> {
    let home = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("C:\\"));
    let appdata = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join("AppData").join("Roaming"));
    vec![
        ("codex".into(), "OpenAI Codex".into(), home.join(".codex"), home.join(".codex").join("skills"), true, Some("codex")),
        ("claude".into(), "Claude Code".into(), home.join(".claude"), home.join(".claude").join("skills"), true, Some("claude")),
        ("cursor".into(), "Cursor".into(), appdata.join("Cursor").join("User"), appdata.join("Cursor").join("User").join("skills"), true, Some("cursor")),
        ("windsurf".into(), "Windsurf".into(), home.join(".windsurf"), home.join(".windsurf").join("skills"), true, Some("windsurf")),
        ("gemini".into(), "Gemini CLI".into(), home.join(".gemini"), home.join(".gemini").join("skills"), true, Some("gemini")),
        ("cline".into(), "Cline".into(), appdata.join("Code").join("User"), appdata.join("Code").join("User").join("globalStorage").join("saoudrizwan.claude-dev").join("skills"), false, None),
        ("continue".into(), "Continue".into(), home.join(".continue"), home.join(".continue").join("skills"), true, None),
        ("goose".into(), "Goose".into(), appdata.join("Block").join("goose"), appdata.join("Block").join("goose").join("skills"), true, Some("goose")),
    ]
}

fn read_skill_metadata(dir: &Path) -> Option<Skill> {
    let skill_file = dir.join("SKILL.md");
    if !dir.is_dir() {
        return None;
    }
    let folder_name = dir.file_name()?.to_string_lossy().to_string();
    let text = fs::read_to_string(&skill_file).unwrap_or_default();
    let mut name = folder_name.clone();
    let mut description = String::new();
    let mut category = "General".to_string();
    let mut version = None;

    if text.starts_with("---") {
        if let Some(end) = text[3..].find("---") {
            let frontmatter = &text[3..3 + end];
            for line in frontmatter.lines() {
                let (key, value) = line.split_once(':').map(|(k, v)| (k.trim(), v.trim())).unwrap_or(("", ""));
                match key {
                    "name" => if !value.is_empty() { name = value.trim_matches('"').to_string(); }
                    "description" => description = value.trim_matches('"').to_string(),
                    "category" => category = value.trim_matches('"').to_string(),
                    "version" => version = Some(value.trim_matches('"').to_string()),
                    _ => {}
                }
            }
        }
    }

    if description.is_empty() {
        description = text
            .lines()
            .find(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#') && !line.trim_start().starts_with('-'))
            .unwrap_or("No description provided")
            .trim()
            .to_string();
    }

    let id = format!("{:x}", simple_hash(&dir.to_string_lossy()));
    Some(Skill {
        id,
        name,
        description,
        category,
        path: dir.to_string_lossy().to_string(),
        source: "Local".to_string(),
        version,
    })
}

fn simple_hash(value: &str) -> u64 {
    value.bytes().fold(0xcbf29ce484222325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100000001b3))
}

fn scan_directory(root: &Path) -> Vec<Skill> {
    let mut skills = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.join("SKILL.md").exists() {
                    if let Some(skill) = read_skill_metadata(&path) {
                        skills.push(skill);
                    }
                } else if let Ok(nested) = fs::read_dir(&path) {
                    for child in nested.flatten() {
                        if child.path().is_dir() && child.path().join("SKILL.md").exists() {
                            if let Some(skill) = read_skill_metadata(&child.path()) {
                                skills.push(skill);
                            }
                        }
                    }
                }
            }
        }
    }
    skills.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    skills
}

fn detect_agents() -> Result<Vec<Agent>, String> {
    let conn = db()?;
    let mut manual = HashMap::new();
    let mut stmt = conn.prepare("SELECT agent_id, path FROM agent_paths").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?;
    for row in rows.flatten() {
        manual.insert(row.0, row.1);
    }

    let mut result = Vec::new();
    for (id, name, config, default_skill, supports, executable) in agent_definitions() {
        let manual_path = manual.get(&id).cloned();
        let skill_path = manual_path.clone().or_else(|| Some(default_skill.to_string_lossy().to_string()));
        let skill_count = skill_path.as_deref().map(|p| scan_directory(Path::new(p)).len()).unwrap_or(0);
        let config_exists = config.exists();
        let skill_exists = skill_path.as_deref().map(|p| Path::new(p).exists()).unwrap_or(false);
        let executable_found = executable.map(is_executable).unwrap_or_else(|| config_exists);
        result.push(Agent {
            id,
            name,
            detected: executable_found || config_exists || skill_exists,
            executable_found,
            config_path: Some(config.to_string_lossy().to_string()),
            skill_path,
            manual_path,
            skill_count,
            supports_native_skills: supports,
        });
    }
    Ok(result)
}

fn copy_directory(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())?.flatten() {
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
            copy_directory(&source_path, &destination_path)?;
        } else {
            fs::copy(&source_path, &destination_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn safe_destination_name(skill_name: &str) -> String {
    let mut result = skill_name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
        .collect::<String>();
    while result.contains("--") { result = result.replace("--", "-"); }
    result.trim_matches('-').to_string().to_lowercase()
}

#[tauri::command]
fn get_app_state() -> Result<AppState, String> {
    let storage = storage_path()?;
    let skills = storage.as_deref().map(scan_directory).unwrap_or_default();
    let agents = detect_agents()?;
    Ok(AppState {
        initialized: storage.is_some(),
        storage_path: storage.map(|p| p.to_string_lossy().to_string()),
        agents,
        skills,
    })
}

#[tauri::command]
fn set_storage_directory(path: String) -> Result<AppState, String> {
    let path = PathBuf::from(path);
    save_storage_path(&path)?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    get_app_state()
}

#[tauri::command]
fn set_agent_skill_directory(agent_id: String, path: String) -> Result<Vec<Agent>, String> {
    let path = PathBuf::from(path);
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    db()?.execute(
        "INSERT INTO agent_paths(agent_id, path) VALUES (?1, ?2)
         ON CONFLICT(agent_id) DO UPDATE SET path=excluded.path",
        params![agent_id, path.to_string_lossy().to_string()],
    ).map_err(|e| e.to_string())?;
    detect_agents()
}

#[tauri::command]
fn import_skill(source_path: String) -> Result<Vec<Skill>, String> {
    let storage = storage_path()?.ok_or_else(|| "Choose a central skill directory first".to_string())?;
    let source = PathBuf::from(source_path);
    if !source.is_dir() {
        return Err("Selected path is not a skill directory".to_string());
    }
    if !source.join("SKILL.md").exists() {
        return Err("The selected directory does not contain SKILL.md".to_string());
    }
    let skill = read_skill_metadata(&source).ok_or_else(|| "Could not read skill metadata".to_string())?;
    let destination = storage.join(safe_destination_name(&skill.name));
    if destination.exists() {
        return Err(format!("A skill named '{}' already exists in central storage", skill.name));
    }
    copy_directory(&source, &destination)?;
    Ok(scan_directory(&storage))
}

#[tauri::command]
fn download_skill(url: String) -> Result<Vec<Skill>, String> {
    let storage = storage_path()?.ok_or_else(|| "Choose a central skill directory first".to_string())?;
    let response = Client::new().get(&url).send().map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Download failed with status {}", response.status()));
    }
    let bytes = response.bytes().map_err(|e| e.to_string())?;
    let temp = app_dir()?.join("downloads");
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let archive_path = temp.join("uasm-download.zip");
    fs::write(&archive_path, &bytes).map_err(|e| e.to_string())?;
    let extract_root = temp.join("extracted");
    if extract_root.exists() {
        fs::remove_dir_all(&extract_root).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&extract_root).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(fs::File::open(&archive_path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Downloaded file is not a ZIP archive: {e}"))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let out = match file.enclosed_name() {
            Some(path) => extract_root.join(path),
            None => continue,
        };
        if file.is_dir() {
            fs::create_dir_all(out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut output = fs::File::create(out).map_err(|e| e.to_string())?;
            let mut buffer = Vec::new();
            file.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
            output.write_all(&buffer).map_err(|e| e.to_string())?;
        }
    }
    let candidate = if extract_root.join("SKILL.md").exists() {
        extract_root.clone()
    } else {
        fs::read_dir(&extract_root)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_dir() && p.join("SKILL.md").exists())
            .unwrap_or(extract_root)
    };
    if !candidate.join("SKILL.md").exists() {
        return Err("Downloaded archive does not contain SKILL.md".to_string());
    }
    let skill = read_skill_metadata(&candidate).ok_or_else(|| "Could not read downloaded skill".to_string())?;
    let destination = storage.join(safe_destination_name(&skill.name));
    if destination.exists() {
        return Err(format!("A skill named '{}' already exists", skill.name));
    }
    copy_directory(&candidate, &destination)?;
    Ok(scan_directory(&storage))
}

#[tauri::command]
fn sync_skill(skill_path: String, agent_ids: Vec<String>, mode: String) -> Result<Vec<Agent>, String> {
    let source = PathBuf::from(skill_path);
    if !source.exists() {
        return Err("Skill source no longer exists".to_string());
    }
    let skill_name = source.file_name().ok_or_else(|| "Invalid skill path".to_string())?
        .to_string_lossy().to_string();
    let agents = detect_agents()?;
    for agent_id in agent_ids {
        let agent = agents.iter().find(|a| a.id == agent_id)
            .ok_or_else(|| format!("Unknown agent: {agent_id}"))?;
        let target_root = agent.skill_path.as_ref().ok_or_else(|| format!("No skill directory configured for {}", agent.name))?;
        let target = PathBuf::from(target_root).join(&skill_name);
        fs::create_dir_all(target_root).map_err(|e| e.to_string())?;
        if target.exists() {
            continue;
        }
        if mode == "link" {
            let output = Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&target)
                .arg(&source)
                .output()
                .map_err(|e| e.to_string())?;
            if !output.status.success() {
                return Err(format!("Could not create junction: {}", String::from_utf8_lossy(&output.stderr)));
            }
        } else {
            copy_directory(&source, &target)?;
        }
    }
    detect_agents()
}

#[tauri::command]
fn remove_skill(skill_path: String) -> Result<Vec<Skill>, String> {
    let storage = storage_path()?.ok_or_else(|| "No central storage configured".to_string())?;
    let path = PathBuf::from(skill_path);
    if !path.starts_with(&storage) {
        return Err("Only centrally managed skills can be removed".to_string());
    }
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| e.to_string())?;
    }
    Ok(scan_directory(&storage))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            set_storage_directory,
            set_agent_skill_directory,
            import_skill,
            download_skill,
            sync_skill,
            remove_skill
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
