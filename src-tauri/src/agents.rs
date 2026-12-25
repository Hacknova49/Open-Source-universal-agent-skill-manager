//! Finding coding agents and choosing their skill directories.

use super::*;

/// How to recognize an installed agent. A configuration folder is not proof: it stays
/// behind after uninstalling, and other tools create it too.
pub(crate) struct AgentDefinition {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) config: PathBuf,
    pub(crate) skills: PathBuf,
    pub(crate) commands: &'static [&'static str],
    /// Program files, relative to a folder that applications are installed in.
    pub(crate) apps: &'static [&'static str],
    /// Editor extension IDs, in lower case.
    pub(crate) extensions: &'static [&'static str],
    /// VS Code includes the agent, so it counts once its configuration folder exists.
    pub(crate) bundled_with_vscode: bool,
}

/// The places that are searched for installed agents.
pub(crate) struct InstallLocations {
    pub(crate) commands: Vec<PathBuf>,
    pub(crate) apps: Vec<PathBuf>,
    pub(crate) extensions: Vec<PathBuf>,
}

impl InstallLocations {
    pub(crate) fn system() -> Self {
        let home = home_directory();
        let mut commands = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
            .unwrap_or_default();
        // An app started from the desktop can have an older PATH than a terminal.
        commands.push(home.join(".local").join("bin"));
        commands.push(home.join(".bun").join("bin"));
        commands.push(app_data_directory().join("npm"));
        let mut apps = Vec::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            apps.push(local.join("Programs"));
            apps.push(local);
        }
        apps.extend(std::env::var_os("ProgramFiles").map(PathBuf::from));
        if cfg!(target_os = "macos") {
            apps.push(PathBuf::from("/Applications"));
        }
        let extensions = [".vscode", ".vscode-insiders", ".cursor", ".windsurf"]
            .iter()
            .map(|editor| home.join(editor).join("extensions"))
            .collect();
        Self {
            commands,
            apps,
            extensions,
        }
    }

    /// Searches in-process; spawning `where` would flash a console window.
    pub(crate) fn command(&self, name: &str) -> Option<PathBuf> {
        let extensions = if cfg!(windows) {
            std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
        } else {
            String::new()
        };
        self.commands
            .iter()
            // VS Code adds a `copilot` placeholder to PATH even if Copilot is never used.
            .filter(|directory| !directory.ends_with("copilot-shim"))
            .flat_map(|directory| {
                extensions
                    .split(';')
                    .map(|extension| directory.join(format!("{name}{}", extension.to_lowercase())))
                    .collect::<Vec<_>>()
            })
            // symlink_metadata also sees Microsoft Store app execution aliases.
            .find(|path| fs::symlink_metadata(path).is_ok_and(|metadata| !metadata.is_dir()))
    }

    pub(crate) fn app(&self, relative: &str) -> Option<PathBuf> {
        self.apps
            .iter()
            .map(|root| root.join(relative))
            .find(|path| path.exists())
    }

    pub(crate) fn extension(&self, id: &str) -> Option<PathBuf> {
        self.extensions.iter().find_map(|root| {
            // Editors list removed extensions here until their folders are deleted.
            let removed = fs::read_to_string(root.join(".obsolete"))
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .unwrap_or_default();
            fs::read_dir(root).ok()?.flatten().find_map(|entry| {
                let folder = entry.file_name().to_string_lossy().to_string();
                let version = folder
                    .to_lowercase()
                    .strip_prefix(id)?
                    .strip_prefix('-')?
                    .to_string();
                let installed = version.starts_with(|first: char| first.is_ascii_digit())
                    && removed.get(&folder).is_none()
                    && entry.path().join("package.json").is_file();
                installed.then(|| entry.path())
            })
        })
    }

    pub(crate) fn has_vscode(&self) -> bool {
        self.command("code").is_some()
            || self.app("Microsoft VS Code/Code.exe").is_some()
            || self.app("Visual Studio Code.app").is_some()
    }

    /// Describes what proves that the agent is installed.
    pub(crate) fn find(&self, agent: &AgentDefinition) -> Option<String> {
        if let Some(path) = agent.commands.iter().find_map(|name| self.command(name)) {
            return Some(format!("Command: {}", path.display()));
        }
        if let Some(path) = agent.apps.iter().find_map(|app| self.app(app)) {
            return Some(format!("Application: {}", path.display()));
        }
        if let Some(path) = agent.extensions.iter().find_map(|id| self.extension(id)) {
            return Some(format!("Editor extension: {}", path.display()));
        }
        (agent.bundled_with_vscode && agent.config.is_dir() && self.has_vscode())
            .then(|| format!("Built into VS Code, used in {}", agent.config.display()))
    }
}

pub(crate) fn home_directory() -> PathBuf {
    if cfg!(windows) {
        std::env::var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("C:\\"))
    } else {
        std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/tmp"))
    }
}

pub(crate) fn app_data_directory() -> PathBuf {
    let home = home_directory();
    if cfg!(windows) {
        std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".config"))
    }
}

pub(crate) fn agent_definitions() -> Vec<AgentDefinition> {
    let home = home_directory();
    let agent = |id, name, folder: &str| AgentDefinition {
        id,
        name,
        config: home.join(folder),
        skills: home.join(folder).join("skills"),
        commands: &[],
        apps: &[],
        extensions: &[],
        bundled_with_vscode: false,
    };
    vec![
        AgentDefinition {
            commands: &["codex"],
            extensions: &["openai.chatgpt"],
            ..agent("codex", "OpenAI Codex", ".codex")
        },
        AgentDefinition {
            commands: &["claude"],
            extensions: &["anthropic.claude-code"],
            ..agent("claude", "Claude Code", ".claude")
        },
        AgentDefinition {
            commands: &["cursor", "cursor-agent"],
            apps: &["cursor/Cursor.exe", "Cursor.app"],
            ..agent("cursor", "Cursor", ".cursor")
        },
        AgentDefinition {
            commands: &["windsurf"],
            apps: &["Windsurf/Windsurf.exe", "Windsurf.app"],
            config: home.join(".codeium").join("windsurf"),
            skills: home.join(".codeium").join("windsurf").join("skills"),
            ..agent("windsurf", "Windsurf", ".codeium")
        },
        AgentDefinition {
            commands: &["gemini"],
            ..agent("gemini", "Gemini CLI", ".gemini")
        },
        AgentDefinition {
            commands: &["copilot"],
            extensions: &["github.copilot", "github.copilot-chat"],
            bundled_with_vscode: true,
            ..agent("copilot", "GitHub Copilot", ".copilot")
        },
        AgentDefinition {
            commands: &["cline"],
            extensions: &["saoudrizwan.claude-dev"],
            ..agent("cline", "Cline", ".cline")
        },
        AgentDefinition {
            commands: &["cn"],
            extensions: &["continue.continue"],
            ..agent("continue", "Continue", ".continue")
        },
        AgentDefinition {
            commands: &["goose"],
            config: app_data_directory().join("Block").join("goose"),
            skills: home.join(".config").join("goose").join("skills"),
            ..agent("goose", "Goose", ".config")
        },
        AgentDefinition {
            commands: &["opencode"],
            apps: &["OpenCode/OpenCode.exe", "OpenCode.app"],
            config: home.join(".config").join("opencode"),
            skills: home.join(".config").join("opencode").join("skills"),
            ..agent("opencode", "OpenCode", ".config/opencode")
        },
        AgentDefinition {
            commands: &["antigravity", "agy"],
            apps: &["Antigravity/Antigravity.exe", "Antigravity.app"],
            config: home.join(".gemini").join("antigravity"),
            skills: home.join(".gemini").join("config").join("skills"),
            ..agent("antigravity", "Antigravity", ".gemini/antigravity")
        },
        AgentDefinition {
            commands: &["qwen"],
            ..agent("qwen", "Qwen Code", ".qwen")
        },
        AgentDefinition {
            commands: &["kiro", "kiro-cli"],
            apps: &["Kiro/Kiro.exe", "Kiro.app"],
            ..agent("kiro", "Kiro", ".kiro")
        },
        AgentDefinition {
            commands: &["trae"],
            apps: &["Trae/Trae.exe", "Trae.app"],
            ..agent("trae", "TRAE", ".trae")
        },
        AgentDefinition {
            extensions: &["rooveterinaryinc.roo-cline"],
            ..agent("roo", "Roo Code", ".roo")
        },
        AgentDefinition {
            commands: &["kilocode"],
            extensions: &["kilocode.kilo-code"],
            ..agent("kilo", "Kilo Code", ".kilocode")
        },
        AgentDefinition {
            commands: &["droid"],
            ..agent("droid", "Factory Droid", ".factory")
        },
        AgentDefinition {
            commands: &["openclaw"],
            ..agent("openclaw", "OpenClaw", ".openclaw")
        },
        AgentDefinition {
            commands: &["auggie"],
            extensions: &["augment.vscode-augment"],
            ..agent("augment", "Augment", ".augment")
        },
        AgentDefinition {
            commands: &["junie"],
            ..agent("junie", "Junie", ".junie")
        },
        AgentDefinition {
            commands: &["codebuddy"],
            ..agent("codebuddy", "CodeBuddy", ".codebuddy")
        },
        AgentDefinition {
            commands: &["iflow"],
            ..agent("iflow", "iFlow CLI", ".iflow")
        },
        AgentDefinition {
            commands: &["grok"],
            ..agent("grok", "Grok Build CLI", ".grok")
        },
        AgentDefinition {
            commands: &["amp"],
            extensions: &["sourcegraph.amp"],
            config: home.join(".config").join("agents"),
            skills: home.join(".config").join("agents").join("skills"),
            ..agent("amp", "Amp", ".config/agents")
        },
    ]
}

pub(crate) struct AgentDirectory {
    pub(crate) path: String,
    pub(crate) manual: Option<String>,
    pub(crate) global: bool,
}

/// `saved` is the user's choice for this agent: a path, or an empty string for the
/// global directory. Resolving it here keeps agents correct when the library moves.
pub(crate) fn resolve_agent_directory(
    saved: Option<&str>,
    global_by_default: bool,
    library: Option<&Path>,
    own: &str,
) -> AgentDirectory {
    match (saved, library) {
        (Some(path), _) if !path.is_empty() => AgentDirectory {
            path: path.to_string(),
            manual: Some(path.to_string()),
            global: false,
        },
        (saved, Some(library)) if saved.is_some() || global_by_default => AgentDirectory {
            path: library.to_string_lossy().to_string(),
            manual: None,
            global: true,
        },
        _ => AgentDirectory {
            path: own.to_string(),
            manual: None,
            global: false,
        },
    }
}

pub(crate) const PRESENCE_PREFIX: &str = "agent_presence:";

/// The user's corrections to agent detection, by agent ID.
pub(crate) fn agent_presence(conn: &Connection) -> Result<HashMap<String, String>, String> {
    let mut statement = conn
        .prepare("SELECT substr(key, length(?1) + 1), value FROM settings WHERE substr(key, 1, length(?1))=?1")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([PRESENCE_PREFIX], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

pub(crate) fn is_present(presence: Option<&str>, found: bool) -> bool {
    match presence {
        Some("shown") => true,
        Some("hidden") => false,
        _ => found,
    }
}

pub(crate) fn detect_agents() -> Result<Vec<Agent>, String> {
    let conn = db()?;
    let storage = storage_path()?;
    let library = storage.as_deref().map(skills_root);
    let links = global_links(&conn)?;
    let copied = copied_skill_counts(&conn)?;
    // A connected agent uses its folder inside the library, whatever was chosen before.
    let connection = |id: &str| {
        let link = links.iter().find(|link| link.agent_id == id)?;
        let view = agent_view(storage.as_deref()?, id);
        let problem = (!is_directory_link_to(&link.own_path, &view)).then(|| {
            format!(
                "{} is no longer linked to the global directory. Synchronize to repair it.",
                link.own_path.display()
            )
        });
        Some((
            view.to_string_lossy().to_string(),
            problem,
            link.style.clone(),
        ))
    };
    let global_by_default = conn
        .query_row(
            "SELECT 1 FROM settings WHERE key=?1",
            [GLOBAL_DIRECTORY_DEFAULT],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .is_some();
    let mut manual = HashMap::new();
    let mut stmt = conn
        .prepare("SELECT agent_id, path FROM agent_paths")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    for row in rows.flatten() {
        manual.insert(row.0, row.1);
    }

    let presence = agent_presence(&conn)?;
    let locations = InstallLocations::system();
    let mut result = Vec::new();
    for definition in agent_definitions() {
        let id = definition.id.to_string();
        let native_path = definition.skills.to_string_lossy().to_string();
        let mut directory = resolve_agent_directory(
            manual.get(&id).map(String::as_str),
            global_by_default,
            library.as_deref(),
            &native_path,
        );
        let connection = connection(&id);
        if let Some((view, _, _)) = &connection {
            directory = AgentDirectory {
                path: view.clone(),
                manual: None,
                global: true,
            };
        }
        let skill_count = scan_directory(Path::new(&directory.path)).len();
        let detected_by = locations.find(&definition);
        let presence = presence.get(&id).cloned();
        let detected = is_present(presence.as_deref(), detected_by.is_some());
        let copied_skills = copied.get(&id).copied().unwrap_or(0);
        result.push(Agent {
            id,
            name: definition.name.into(),
            custom: false,
            detected,
            leftover_config: detected_by.is_none() && definition.config.is_dir(),
            detected_by,
            presence,
            config_path: Some(definition.config.to_string_lossy().to_string()),
            skill_path: Some(directory.path),
            manual_path: directory.manual,
            native_path: Some(native_path),
            uses_global_directory: directory.global,
            connected: connection.is_some(),
            link_style: connection.as_ref().map(|(_, _, style)| style.clone()),
            copied_skills,
            connection_problem: connection.and_then(|(_, problem, _)| problem),
            skill_count,
            supports_native_skills: true,
        });
    }
    let mut statement = conn
        .prepare("SELECT agent_id, name, skill_path FROM custom_agents ORDER BY name")
        .map_err(|error| error.to_string())?;
    let custom_rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    for (id, name, registered_path) in custom_rows {
        let registered_path = plain_path(&registered_path);
        let mut directory = resolve_agent_directory(
            manual.get(&id).map(String::as_str),
            false,
            library.as_deref(),
            &registered_path,
        );
        let connection = connection(&id);
        if let Some((view, _, _)) = &connection {
            directory = AgentDirectory {
                path: view.clone(),
                manual: None,
                global: true,
            };
        }
        let path = PathBuf::from(&directory.path);
        let detected = path.is_dir();
        let copied_skills = copied.get(&id).copied().unwrap_or(0);
        result.push(Agent {
            id,
            name,
            custom: true,
            detected,
            detected_by: None,
            leftover_config: false,
            presence: None,
            config_path: None,
            manual_path: (!directory.global).then(|| directory.path.clone()),
            skill_path: Some(directory.path),
            native_path: None,
            uses_global_directory: directory.global,
            connected: connection.is_some(),
            link_style: connection.as_ref().map(|(_, _, style)| style.clone()),
            copied_skills,
            connection_problem: connection.and_then(|(_, problem, _)| problem),
            skill_count: if detected {
                scan_directory(&path).len()
            } else {
                0
            },
            supports_native_skills: false,
        });
    }
    Ok(result)
}

/// Sets an agent's own skill directory, or the global directory when `path` is None.
#[tauri::command(async)]
pub(crate) fn set_agent_skill_directory(
    agent_id: String,
    path: Option<String>,
) -> Result<Vec<Agent>, String> {
    let _guard = lock_library();
    if global_links(&db()?)?
        .iter()
        .any(|link| link.agent_id == agent_id)
    {
        return Err(
            "This agent is connected to the global directory; disconnect it before choosing another skill directory"
                .into(),
        );
    }
    release_missing_integrations(Some(&agent_id))?;
    let active_integrations: i64 = db()?
        .query_row(
            "SELECT COUNT(*) FROM installations WHERE agent_id=?1",
            [&agent_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if active_integrations > 0 {
        return Err(
            "Remove this agent's UASM-managed integrations before changing its skill directory"
                .into(),
        );
    }
    let saved = match path {
        None => String::new(),
        Some(path) => {
            fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            let chosen = Path::new(&path).canonicalize().map_err(|e| e.to_string())?;
            // Choosing the library folder itself means the global directory.
            let is_global = storage_path()?.is_some_and(|storage| {
                [skills_root(&storage), storage]
                    .iter()
                    .any(|folder| folder.canonicalize().is_ok_and(|folder| folder == chosen))
            });
            if is_global { String::new() } else { path }
        }
    };
    // An explicit choice of another folder is respected by automatic connection.
    skip_auto_connect(&db()?, &agent_id, !saved.is_empty())?;
    db()?
        .execute(
            "INSERT INTO agent_paths(agent_id, path) VALUES (?1, ?2)
         ON CONFLICT(agent_id) DO UPDATE SET path=excluded.path",
            params![agent_id, saved],
        )
        .map_err(|e| e.to_string())?;
    detect_agents()
}

#[tauri::command]
pub(crate) fn register_custom_agent(name: String, path: String) -> Result<Vec<Agent>, String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 80
        || name.chars().any(char::is_control)
        || agent_definitions()
            .iter()
            .any(|agent| agent.name.eq_ignore_ascii_case(name))
    {
        return Err("Enter a unique agent name of 1-80 characters".into());
    }

    let conn = db()?;
    let name_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM custom_agents WHERE name=?1 COLLATE NOCASE)",
            [name],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if name_exists {
        return Err("An agent with that name is already registered".into());
    }

    let path = PathBuf::from(path);
    fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    if !path.is_dir() {
        return Err("The selected skill directory is not a folder".into());
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let agent_id = format!("custom-{nonce}");
    conn.execute(
        "INSERT INTO custom_agents(agent_id, name, skill_path) VALUES (?1, ?2, ?3)",
        params![agent_id, name, plain_path(&path.to_string_lossy())],
    )
    .map_err(|error| error.to_string())?;
    detect_agents()
}

/// Corrects the detection of a built-in agent, or returns to automatic detection.
#[tauri::command]
pub(crate) fn set_agent_presence(
    agent_id: String,
    presence: Option<String>,
) -> Result<Vec<Agent>, String> {
    if !agent_definitions().iter().any(|agent| agent.id == agent_id) {
        return Err("Choose a supported coding agent".into());
    }
    let key = format!("{PRESENCE_PREFIX}{agent_id}");
    match presence.as_deref() {
        None => db()?.execute("DELETE FROM settings WHERE key=?1", [key]),
        Some(value @ ("shown" | "hidden")) => db()?.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key.as_str(), value],
        ),
        Some(_) => return Err("Unknown agent setting".into()),
    }
    .map_err(|error| error.to_string())?;
    detect_agents()
}

/// Forgets a custom agent. Its skill directory is left unchanged.
#[tauri::command]
pub(crate) fn remove_custom_agent(agent_id: String) -> Result<Vec<Agent>, String> {
    release_missing_integrations(Some(&agent_id))?;
    let mut conn = db()?;
    if global_links(&conn)?
        .iter()
        .any(|link| link.agent_id == agent_id)
    {
        return Err("Disconnect this agent from the global directory before removing it".into());
    }
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    let integrations: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM installations WHERE agent_id=?1",
            [&agent_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if integrations > 0 {
        return Err(
            "Remove this agent's UASM-managed integrations in Capabilities before removing the agent"
                .into(),
        );
    }
    let removed = transaction
        .execute("DELETE FROM custom_agents WHERE agent_id=?1", [&agent_id])
        .map_err(|error| error.to_string())?;
    if removed == 0 {
        return Err("Only agents you registered can be removed".into());
    }
    for statement in [
        "DELETE FROM agent_paths WHERE agent_id=?1",
        "DELETE FROM invocation_profiles WHERE agent_id=?1",
        "DELETE FROM settings WHERE key='default_agent_id' AND value=?1",
    ] {
        transaction
            .execute(statement, [&agent_id])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    detect_agents()
}
