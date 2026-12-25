//! Editing MCP configuration files.

use super::*;

pub(crate) fn known_mcp_config_paths() -> Vec<(String, PathBuf)> {
    let home = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("C:\\"));
    let appdata = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join("AppData").join("Roaming"));
    vec![
        (
            "OpenAI Codex".into(),
            home.join(".codex").join("config.toml"),
        ),
        ("Claude Code".into(), home.join(".claude.json")),
        (
            "Claude Code settings".into(),
            home.join(".claude").join("settings.json"),
        ),
        (
            "Claude Desktop".into(),
            appdata.join("Claude").join("claude_desktop_config.json"),
        ),
        ("Cursor".into(), home.join(".cursor").join("mcp.json")),
        (
            "GitHub Copilot".into(),
            home.join(".copilot").join("mcp-config.json"),
        ),
        (
            "Windsurf".into(),
            home.join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
        ),
        (
            "Cline".into(),
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")
                .join("settings")
                .join("cline_mcp_settings.json"),
        ),
    ]
}

pub(crate) fn read_mcp_configuration(path: &Path) -> Result<Vec<String>, String> {
    let text = read_mcp_text(path)?;
    if is_toml_mcp_path(path) {
        let value: toml_edit::DocumentMut = text
            .parse()
            .map_err(|error| format!("Invalid TOML in {}: {error}", path.display()))?;
        let servers = value.get("mcp_servers").or_else(|| value.get("mcpServers"));
        return match servers {
            Some(servers) => {
                let servers = servers
                    .as_table_like()
                    .ok_or_else(|| "MCP server configuration must be a TOML table".to_string())?;
                let mut names = servers
                    .iter()
                    .map(|(name, _)| name.to_string())
                    .collect::<Vec<_>>();
                names.sort();
                Ok(names)
            }
            None => Ok(Vec::new()),
        };
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid JSON in {}: {error}", path.display()))?;
    let Some(root) = value.as_object() else {
        return Err("MCP configuration root must be a JSON object".into());
    };
    match root.get("mcpServers") {
        Some(servers) => {
            let servers = servers
                .as_object()
                .ok_or_else(|| "`mcpServers` must be a JSON object".to_string())?;
            let mut names = servers.keys().cloned().collect::<Vec<_>>();
            names.sort();
            Ok(names)
        }
        None => Ok(Vec::new()),
    }
}

/// Server details with the user's own command, even when UASM starts the server to pass it
/// a saved credential.
pub(crate) fn read_mcp_server_details(
    path: &Path,
    label: &str,
) -> Result<Vec<McpServerDetail>, String> {
    let mut details = read_configured_mcp_servers(path, label)?;
    for detail in &mut details {
        let launcher = detail.command.clone().unwrap_or_default();
        if let Some(server) = CredentialLauncher::parse(&detail.args) {
            if !Path::new(&launcher).is_file() {
                detail.status =
                    "UASM has moved, so this server cannot start; save its credential again".into();
            }
            detail.credential_variable = Some(server.variable);
            detail.command = Some(server.command);
            detail.args = server.args;
        }
    }
    Ok(details)
}

/// Server details exactly as written in the configuration file.
pub(crate) fn read_configured_mcp_servers(
    path: &Path,
    label: &str,
) -> Result<Vec<McpServerDetail>, String> {
    let text = read_mcp_text(path)?;
    let mut details = Vec::new();
    if is_toml_mcp_path(path) {
        let document: toml_edit::DocumentMut = text
            .parse()
            .map_err(|error| format!("Invalid TOML in {}: {error}", path.display()))?;
        let servers = document
            .get("mcp_servers")
            .or_else(|| document.get("mcpServers"))
            .and_then(toml_edit::Item::as_table_like);
        if let Some(servers) = servers {
            let mut names = servers
                .iter()
                .map(|(name, _)| name.to_string())
                .collect::<Vec<_>>();
            names.sort();
            for name in names {
                let server = servers.get(&name).and_then(toml_edit::Item::as_table_like);
                details.push(mcp_detail_from_toml(name, server, label));
            }
        }
        return Ok(details);
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid JSON in {}: {error}", path.display()))?;
    if let Some(servers) = value
        .get("mcpServers")
        .and_then(serde_json::Value::as_object)
    {
        let mut names = servers.keys().cloned().collect::<Vec<_>>();
        names.sort();
        for name in names {
            let server = servers.get(&name).and_then(serde_json::Value::as_object);
            details.push(mcp_detail_from_json(name, server, label));
        }
    }
    Ok(details)
}

pub(crate) fn mcp_detail_from_json(
    name: String,
    server: Option<&serde_json::Map<String, serde_json::Value>>,
    label: &str,
) -> McpServerDetail {
    let permissions = mcp_permissions_from_json(server);
    McpServerDetail {
        name,
        status: "Configured; connection not tested".into(),
        tools: Vec::new(),
        permissions,
        duplicate: false,
        compatible_agents: mcp_compatible_agents(label),
        credential_stored: false,
        credential_variable: None,
        remote: server.is_some_and(|server| is_remote_mcp_server(|key| server.contains_key(key))),
        command: server
            .and_then(|server| server.get("command"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        args: server
            .and_then(|server| server.get("args"))
            .and_then(serde_json::Value::as_array)
            .map(|args| {
                args.iter()
                    .map(|arg| {
                        arg.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| arg.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

pub(crate) fn mcp_detail_from_toml(
    name: String,
    server: Option<&dyn toml_edit::TableLike>,
    label: &str,
) -> McpServerDetail {
    let mut permissions = Vec::new();
    if let Some(server) = server {
        for key in [
            "enabled",
            "disabled",
            "allowed_tools",
            "allowedTools",
            "permissions",
        ] {
            if let Some(value) = server.get(key) {
                permissions.push(format!("{key}: {}", value));
            }
        }
    }
    if permissions.is_empty() {
        permissions.push("No explicit permission policy".into());
    }
    McpServerDetail {
        name,
        status: "Configured; connection not tested".into(),
        tools: Vec::new(),
        permissions,
        duplicate: false,
        compatible_agents: mcp_compatible_agents(label),
        credential_stored: false,
        credential_variable: None,
        remote: server.is_some_and(|server| is_remote_mcp_server(|key| server.contains_key(key))),
        command: server
            .and_then(|server| server.get("command"))
            .and_then(toml_edit::Item::as_str)
            .map(str::to_string),
        args: server
            .and_then(|server| server.get("args"))
            .and_then(toml_edit::Item::as_array)
            .map(|args| {
                args.iter()
                    .map(|arg| {
                        arg.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| arg.to_string().trim().to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

pub(crate) fn mcp_permissions_from_json(
    server: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Vec<String> {
    let mut permissions = Vec::new();
    if let Some(server) = server {
        for key in [
            "enabled",
            "disabled",
            "allowedTools",
            "allowed-tools",
            "permissions",
        ] {
            if let Some(value) = server.get(key) {
                permissions.push(format!("{key}: {}", value));
            }
        }
    }
    if permissions.is_empty() {
        permissions.push("No explicit permission policy".into());
    }
    permissions
}

pub(crate) fn mcp_compatible_agents(label: &str) -> Vec<String> {
    let lower = label.to_ascii_lowercase();
    if lower.contains("codex") {
        vec!["OpenAI Codex".into()]
    } else if lower.contains("claude") {
        vec!["Claude Code".into()]
    } else if lower.contains("cursor") {
        vec!["Cursor".into()]
    } else if lower.contains("copilot") {
        vec!["GitHub Copilot".into()]
    } else if lower.contains("windsurf") {
        vec!["Windsurf".into()]
    } else if lower.contains("cline") {
        vec!["Cline".into()]
    } else {
        Vec::new()
    }
}

/// Changes how a server is started. `edit` receives the configured command and arguments,
/// and returns no arguments to leave them exactly as they are.
pub(crate) fn edit_mcp_server_command(
    path: &Path,
    name: &str,
    edit: impl FnOnce(String, Vec<String>) -> Result<(String, Option<Vec<String>>), String>,
) -> Result<(), String> {
    let server = read_configured_mcp_servers(path, "")?
        .into_iter()
        .find(|server| server.name == name)
        .ok_or_else(|| format!("MCP server '{name}' was not found"))?;
    if server.remote {
        return Err(remote_mcp_server_error(name));
    }
    let (command, args) = edit(server.command.unwrap_or_default(), server.args)?;
    if is_toml_mcp_path(path) {
        let mut value: toml_edit::DocumentMut = read_mcp_text(path)?
            .parse()
            .map_err(|error| format!("Invalid MCP TOML configuration: {error}"))?;
        let server = toml_mcp_servers_mut(&mut value)?
            .get_mut(name)
            .and_then(toml_edit::Item::as_table_like_mut)
            .ok_or_else(|| format!("MCP server '{name}' was not found or is not a table"))?;
        server.insert("command", toml_edit::value(command));
        if let Some(args) = args {
            server.insert(
                "args",
                toml_edit::value(args.into_iter().collect::<toml_edit::Array>()),
            );
        }
        return backup_and_write_toml(path, &value);
    }
    edit_mcp_servers_json(path, false, |servers| {
        let server = servers
            .get(name)
            .and_then(|property| property.object_value())
            .ok_or_else(|| format!("MCP server '{name}' was not found or is not an object"))?;
        set_json_property(&server, "command", CstInputValue::String(command));
        if let Some(args) = &args {
            set_json_property(&server, "args", json_strings(args));
        }
        Ok(())
    })
}

pub(crate) fn is_toml_mcp_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("toml"))
}

pub(crate) fn toml_mcp_servers_mut(
    value: &mut toml_edit::DocumentMut,
) -> Result<&mut dyn toml_edit::TableLike, String> {
    let key = if value.contains_key("mcpServers") {
        "mcpServers"
    } else {
        "mcp_servers"
    };
    if !value.contains_key(key) {
        value[key] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    value[key]
        .as_table_like_mut()
        .ok_or_else(|| "MCP server configuration must be a TOML table".to_string())
}

pub(crate) fn ensure_registered_mcp_path(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("Selected MCP configuration file does not exist".into());
    }
    if fs::symlink_metadata(path)
        .map_err(|error| error.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err("Symbolic-link MCP configuration files cannot be edited safely".into());
    }
    let registered: Option<i64> = db()?
        .query_row(
            "SELECT 1 FROM mcp_config_paths WHERE path=?1",
            [path.to_string_lossy().to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if registered.is_some()
        || known_mcp_config_paths()
            .iter()
            .any(|(_, known)| known == path)
    {
        Ok(())
    } else {
        Err("Select and register this MCP configuration in UASM before editing it".into())
    }
}

pub(crate) const REMOTE_SERVER_KEYS: [&str; 3] = ["url", "serverUrl", "httpUrl"];

pub(crate) fn is_remote_mcp_server(has_key: impl Fn(&str) -> bool) -> bool {
    !has_key("command") && REMOTE_SERVER_KEYS.into_iter().any(has_key)
}

pub(crate) fn remote_mcp_server_error(name: &str) -> String {
    format!(
        "MCP server '{name}' connects to a URL, so it has no command to edit; change it in the configuration file"
    )
}

/// Reads a configuration without the byte order mark that some Windows editors add.
pub(crate) fn read_mcp_text(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_string)
        .unwrap_or(text))
}

/// Edits `mcpServers` in place, so the rest of the file keeps its order, formatting, and
/// exact numbers.
pub(crate) fn edit_mcp_servers_json(
    path: &Path,
    create_missing: bool,
    edit: impl FnOnce(&CstObject) -> Result<(), String>,
) -> Result<(), String> {
    let text = read_mcp_text(path)?;
    // The editing parser is lenient; reject anything the configuration's owner may not read.
    serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("Invalid MCP configuration: {error}"))?;
    let document = CstRootNode::parse(&text, &ParseOptions::default())
        .map_err(|error| format!("Invalid MCP configuration: {error}"))?;
    let root = document
        .object_value()
        .ok_or_else(|| "MCP configuration root must be a JSON object".to_string())?;
    let servers = match root.get("mcpServers") {
        Some(property) => property
            .object_value()
            .ok_or_else(|| "`mcpServers` must be a JSON object".to_string())?,
        None if create_missing => root.object_value_or_set("mcpServers"),
        None => return Err("No `mcpServers` object was found".into()),
    };
    edit(&servers)?;
    backup_and_write_contents(path, document.to_string().as_bytes())
}

pub(crate) fn set_json_property(object: &CstObject, name: &str, value: CstInputValue) {
    match object.get(name) {
        Some(property) => property.set_value(value),
        None => {
            object.append(name, value);
        }
    }
}

pub(crate) fn json_strings(values: &[String]) -> CstInputValue {
    CstInputValue::Array(values.iter().cloned().map(CstInputValue::String).collect())
}

pub(crate) fn backup_and_write_toml(
    path: &Path,
    value: &toml_edit::DocumentMut,
) -> Result<(), String> {
    let serialized = value.to_string();
    backup_and_write_contents(path, serialized.as_bytes())
}

pub(crate) fn backup_and_write_contents(path: &Path, serialized: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Configuration file has no parent directory".to_string())?;
    let file_name = path
        .file_name()
        .ok_or_else(|| "Configuration file has no name".to_string())?
        .to_string_lossy();
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis();
    let backup = parent.join(format!(".{file_name}.uasm-backup-{timestamp}"));
    let temp = parent.join(format!(".{file_name}.uasm-temp-{timestamp}"));
    let displaced = parent.join(format!(".{file_name}.uasm-old-{timestamp}"));
    fs::copy(path, &backup)
        .map_err(|error| format!("Could not back up MCP configuration: {error}"))?;
    const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
    let has_byte_order_mark =
        fs::read(&backup).is_ok_and(|original| original.starts_with(BYTE_ORDER_MARK));
    let contents = if has_byte_order_mark {
        [BYTE_ORDER_MARK, serialized].concat()
    } else {
        serialized.to_vec()
    };
    if let Err(error) = fs::write(&temp, contents) {
        let _ = fs::remove_file(&backup);
        return Err(format!("Could not stage MCP configuration update: {error}"));
    }
    if let Err(error) = fs::rename(path, &displaced) {
        let _ = fs::remove_file(&temp);
        let _ = fs::remove_file(&backup);
        return Err(format!(
            "Could not prepare MCP configuration update: {error}"
        ));
    }
    if let Err(error) = fs::rename(&temp, path) {
        let restore_error = fs::rename(&displaced, path).err();
        let _ = fs::remove_file(&temp);
        return Err(match restore_error {
            Some(restore) => format!(
                "Could not replace MCP configuration ({error}) or restore original ({restore}); backup remains at {}",
                backup.display()
            ),
            None => format!("Could not replace MCP configuration; original was restored: {error}"),
        });
    }
    fs::remove_file(displaced)
        .map_err(|error| format!("MCP configuration updated, but cleanup failed: {error}"))?;
    prune_config_backups(parent, &file_name);
    Ok(())
}

/// Backups can contain secrets from the configuration, so only the newest are kept.
pub(crate) const MAX_CONFIG_BACKUPS: usize = 5;

pub(crate) fn prune_config_backups(parent: &Path, file_name: &str) {
    let prefix = format!(".{file_name}.uasm-backup-");
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let mut backups = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let created = name.to_str()?.strip_prefix(&prefix)?.parse::<u128>().ok()?;
            Some((created, entry.path()))
        })
        .collect::<Vec<_>>();
    backups.sort_by(|left, right| right.0.cmp(&left.0));
    for (_, path) in backups.into_iter().skip(MAX_CONFIG_BACKUPS) {
        if let Err(error) = fs::remove_file(&path) {
            eprintln!("Could not delete an old MCP configuration backup: {error}");
        }
    }
}

#[tauri::command]
pub(crate) fn get_mcp_configurations() -> Result<Vec<McpConfiguration>, String> {
    let mut paths = known_mcp_config_paths()
        .into_iter()
        .filter(|(_, path)| path.exists())
        .map(|(label, path)| (label, path, false))
        .collect::<Vec<_>>();
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT label, path FROM mcp_config_paths ORDER BY label")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| error.to_string())?;
    for row in rows {
        let (label, path) = row.map_err(|error| error.to_string())?;
        let path = PathBuf::from(path);
        if !paths.iter().any(|(_, current, _)| current == &path) {
            paths.push((label, path, true));
        }
    }
    let mut configurations = Vec::new();
    for (label, path, custom) in paths {
        let (servers, error) = match read_mcp_configuration(&path) {
            Ok(servers) => (servers, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let mut server_details = if error.is_none() {
            read_mcp_server_details(&path, &label).unwrap_or_default()
        } else {
            Vec::new()
        };
        let duplicate_counts: HashMap<String, usize> =
            server_details
                .iter()
                .fold(HashMap::new(), |mut counts, detail| {
                    *counts.entry(detail.name.clone()).or_insert(0) += 1;
                    counts
                });
        for detail in &mut server_details {
            detail.duplicate = duplicate_counts.get(&detail.name).copied().unwrap_or(0) > 1;
            detail.credential_stored = mcp_credential_entry(&path, &detail.name)
                .and_then(|entry| {
                    entry
                        .get_password()
                        .map(|_| true)
                        .map_err(|error| error.to_string())
                })
                .unwrap_or(false);
        }
        configurations.push(McpConfiguration {
            id: format!("{:x}", simple_hash(&path.to_string_lossy())),
            label,
            path: path.to_string_lossy().to_string(),
            servers,
            server_details,
            custom,
            error,
        });
    }
    let mut global_counts: HashMap<String, usize> = HashMap::new();
    for configuration in &configurations {
        for detail in &configuration.server_details {
            *global_counts.entry(detail.name.clone()).or_insert(0) += 1;
        }
    }
    for configuration in &mut configurations {
        for detail in &mut configuration.server_details {
            detail.duplicate = global_counts.get(&detail.name).copied().unwrap_or(0) > 1;
        }
    }
    Ok(configurations)
}

#[tauri::command]
pub(crate) fn register_mcp_configuration(
    path: String,
    label: String,
) -> Result<Vec<McpConfiguration>, String> {
    let path = PathBuf::from(path);
    if !path.is_file() {
        return Err("Choose an existing MCP JSON or TOML configuration file".into());
    }
    if fs::symlink_metadata(&path)
        .map_err(|error| error.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err(
            "Symbolic-link MCP configuration files cannot be registered for editing".into(),
        );
    }
    read_mcp_configuration(&path)?;
    db()?
        .execute(
            "INSERT INTO mcp_config_paths(path, label) VALUES (?1, ?2)
         ON CONFLICT(path) DO UPDATE SET label=excluded.label",
            params![
                path.to_string_lossy().to_string(),
                if label.trim().is_empty() {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                } else {
                    label.trim().to_string()
                }
            ],
        )
        .map_err(|error| error.to_string())?;
    get_mcp_configurations()
}

#[tauri::command]
pub(crate) fn forget_mcp_configuration(path: String) -> Result<Vec<McpConfiguration>, String> {
    let changed = db()?
        .execute("DELETE FROM mcp_config_paths WHERE path=?1", [&path])
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("Only manually registered MCP configurations can be forgotten".into());
    }
    get_mcp_configurations()
}

#[tauri::command]
pub(crate) fn add_mcp_server(
    path: String,
    name: String,
    command: String,
    args: Vec<String>,
) -> Result<Vec<McpConfiguration>, String> {
    if name.trim().is_empty() || command.trim().is_empty() {
        return Err("Server name and executable command are required".into());
    }
    let path = PathBuf::from(path);
    ensure_registered_mcp_path(&path)?;
    if is_toml_mcp_path(&path) {
        let text = read_mcp_text(&path)?;
        let mut value: toml_edit::DocumentMut = text
            .parse()
            .map_err(|error| format!("Invalid MCP TOML configuration: {error}"))?;
        let servers = toml_mcp_servers_mut(&mut value)?;
        if servers.contains_key(name.trim()) {
            return Err(format!(
                "MCP server '{}' already exists in this configuration",
                name.trim()
            ));
        }
        let mut server = toml_edit::Table::new();
        server.insert("command", toml_edit::value(command.trim()));
        let mut toml_args = toml_edit::Array::new();
        for arg in &args {
            toml_args.push(arg.as_str());
        }
        server.insert("args", toml_edit::value(toml_args));
        servers.insert(name.trim(), toml_edit::Item::Table(server));
        backup_and_write_toml(&path, &value)?;
        return get_mcp_configurations();
    }
    edit_mcp_servers_json(&path, true, |servers| {
        if servers.get(name.trim()).is_some() {
            return Err(format!(
                "MCP server '{}' already exists in this configuration",
                name.trim()
            ));
        }
        servers.append(
            name.trim(),
            CstInputValue::Object(vec![
                (
                    "command".into(),
                    CstInputValue::String(command.trim().into()),
                ),
                ("args".into(), json_strings(&args)),
            ]),
        );
        Ok(())
    })?;
    get_mcp_configurations()
}

#[tauri::command]
pub(crate) fn update_mcp_server(
    path: String,
    name: String,
    command: String,
    // None leaves the configured arguments unchanged.
    args: Option<Vec<String>>,
) -> Result<Vec<McpConfiguration>, String> {
    let command = command.trim().to_string();
    if command.is_empty() {
        return Err("Server executable command is required".into());
    }
    let path = PathBuf::from(path);
    ensure_registered_mcp_path(&path)?;
    edit_mcp_server_command(&path, &name, |configured, configured_args| {
        Ok(match CredentialLauncher::parse(&configured_args) {
            // Keep passing the saved credential to the edited server.
            Some(server) => {
                let launcher = CredentialLauncher {
                    command,
                    args: args.unwrap_or(server.args),
                    ..server
                };
                (configured, Some(launcher.to_args()))
            }
            None => (command, args),
        })
    })?;
    get_mcp_configurations()
}

#[tauri::command]
pub(crate) fn remove_mcp_server(
    path: String,
    name: String,
) -> Result<Vec<McpConfiguration>, String> {
    let path = PathBuf::from(path);
    ensure_registered_mcp_path(&path)?;
    if is_toml_mcp_path(&path) {
        let text = read_mcp_text(&path)?;
        let mut value: toml_edit::DocumentMut = text
            .parse()
            .map_err(|error| format!("Invalid MCP TOML configuration: {error}"))?;
        let servers = toml_mcp_servers_mut(&mut value)?;
        if servers.remove(&name).is_none() {
            return Err(format!("MCP server '{}' was not found", name));
        }
        backup_and_write_toml(&path, &value)?;
        delete_removed_server_credential(&path, &name)?;
        return get_mcp_configurations();
    }
    edit_mcp_servers_json(&path, false, |servers| {
        servers
            .get(&name)
            .ok_or_else(|| format!("MCP server '{name}' was not found"))?
            .remove();
        Ok(())
    })?;
    delete_removed_server_credential(&path, &name)?;
    get_mcp_configurations()
}
