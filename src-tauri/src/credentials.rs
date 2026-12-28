//! Passing saved credentials to MCP servers.

use super::*;

pub(crate) fn mcp_credential_account(path: &Path, server_name: &str) -> String {
    format!(
        "{}|{}",
        simple_hash(&path.to_string_lossy()).to_string(),
        server_name
    )
}

pub(crate) fn mcp_credential_entry(
    path: &Path,
    server_name: &str,
) -> Result<keyring::Entry, String> {
    keyring::Entry::new(
        "Universal Agent Skill Manager",
        &mcp_credential_account(path, server_name),
    )
    .map_err(|error| error.to_string())
}

pub(crate) const CREDENTIAL_LAUNCHER_FLAG: &str = "--run-mcp-server";

/// A server that is started through UASM, which reads the saved credential and passes it to
/// the server in an environment variable. The configuration never contains the secret.
#[derive(Debug, PartialEq)]
pub(crate) struct CredentialLauncher {
    pub(crate) account: String,
    pub(crate) variable: String,
    pub(crate) command: String,
    pub(crate) args: Vec<String>,
}

impl CredentialLauncher {
    pub(crate) fn parse(args: &[String]) -> Option<Self> {
        match args {
            [flag, account, variable, separator, command, args @ ..]
                if flag == CREDENTIAL_LAUNCHER_FLAG && separator == "--" =>
            {
                Some(Self {
                    account: account.clone(),
                    variable: variable.clone(),
                    command: command.clone(),
                    args: args.to_vec(),
                })
            }
            _ => None,
        }
    }

    pub(crate) fn to_args(&self) -> Vec<String> {
        let mut args = vec![
            CREDENTIAL_LAUNCHER_FLAG.to_string(),
            self.account.clone(),
            self.variable.clone(),
            "--".to_string(),
            self.command.clone(),
        ];
        args.extend(self.args.iter().cloned());
        args
    }

    /// Runs the server until it exits, connected to this process's input and output.
    pub(crate) fn run(&self) -> Result<i32, String> {
        if self.command.trim().is_empty() {
            return Err("the server command is empty".into());
        }
        if !is_environment_variable_name(&self.variable) {
            return Err("the environment variable name is not allowed".into());
        }
        let secret = keyring::Entry::new("Universal Agent Skill Manager", &self.account)
            .and_then(|entry| entry.get_password())
            .map_err(|error| format!("could not read the saved credential: {error}"))?;
        let mut command = std::process::Command::new(find_program(&self.command));
        command.args(&self.args).env(&self.variable, secret);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let status = command
            .status()
            .map_err(|error| format!("could not start '{}': {error}", self.command))?;
        Ok(status.code().unwrap_or(1))
    }
}

/// Runs an MCP server when an agent started UASM for that, and returns its exit code.
pub(crate) fn run_credential_launcher(arguments: &[String]) -> Option<i32> {
    if arguments.first().map(String::as_str) != Some(CREDENTIAL_LAUNCHER_FLAG) {
        return None;
    }
    let result = CredentialLauncher::parse(arguments)
        .ok_or_else(|| "the server command is incomplete".to_string())
        .and_then(|launcher| launcher.run());
    Some(result.unwrap_or_else(|error| {
        eprintln!("UASM: {error}");
        1
    }))
}

/// Windows starts only `.exe` files by bare name, but many servers use `npx.cmd` and similar.
pub(crate) fn find_program(command: &str) -> PathBuf {
    let plain = PathBuf::from(command);
    if !cfg!(windows) || plain.extension().is_some() || plain.components().count() != 1 {
        return plain;
    }
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders)
        .flat_map(|folder| {
            ["exe", "com", "cmd", "bat"]
                .map(|extension| folder.join(command).with_extension(extension))
        })
        .find(|candidate| candidate.is_file())
        .unwrap_or(plain)
}

pub(crate) fn is_environment_variable_name(name: &str) -> bool {
    const BLOCKED: &[&str] = &[
        "PATH",
        "PATHEXT",
        "COMSPEC",
        "SYSTEMROOT",
        "WINDIR",
        "NODE_OPTIONS",
        "NODE_PATH",
        "LD_PRELOAD",
        "LD_LIBRARY_PATH",
        "LD_AUDIT",
        "DYLD_INSERT_LIBRARIES",
        "DYLD_LIBRARY_PATH",
        "DYLD_FRAMEWORK_PATH",
        "PYTHONSTARTUP",
        "PYTHONPATH",
        "PYTHONHOME",
        "RUBYOPT",
        "RUBYLIB",
        "PERL5OPT",
        "PERL5LIB",
        "BASH_ENV",
        "ENV",
        "PROMPT_COMMAND",
        "IFS",
        "GIT_SSH_COMMAND",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_EXEC_PATH",
        "GIT_ASKPASS",
        "SSH_ASKPASS",
    ];
    !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !BLOCKED.contains(&name.to_ascii_uppercase().as_str())
}

/// Makes the configuration start `name` through UASM, so it receives the saved credential.
pub(crate) fn use_credential_launcher(
    path: &Path,
    name: &str,
    variable: &str,
) -> Result<(), String> {
    let uasm = std::env::current_exe()
        .map_err(|error| format!("Could not find the UASM program: {error}"))?;
    edit_mcp_server_command(path, name, |command, args| {
        let (command, args) = match CredentialLauncher::parse(&args) {
            Some(server) => (server.command, server.args),
            None => (command, args),
        };
        if command.trim().is_empty() {
            return Err(format!("MCP server '{name}' has no command to start"));
        }
        let launcher = CredentialLauncher {
            account: mcp_credential_account(path, name),
            variable: variable.to_string(),
            command,
            args,
        };
        Ok((uasm.to_string_lossy().to_string(), Some(launcher.to_args())))
    })
}

/// Restores the user's own command. Does nothing if UASM does not start the server.
pub(crate) fn stop_using_credential_launcher(path: &Path, name: &str) -> Result<(), String> {
    let launched = read_configured_mcp_servers(path, "")?
        .into_iter()
        .find(|server| server.name == name)
        .and_then(|server| CredentialLauncher::parse(&server.args));
    match launched {
        Some(server) => {
            edit_mcp_server_command(path, name, |_, _| Ok((server.command, Some(server.args))))
        }
        None => Ok(()),
    }
}

#[tauri::command]
pub(crate) fn set_mcp_credential(
    path: String,
    server_name: String,
    variable: String,
    secret: String,
) -> Result<Vec<McpConfiguration>, String> {
    if secret.is_empty() {
        return Err("Credential cannot be empty".into());
    }
    let variable = variable.trim();
    if !is_environment_variable_name(variable) {
        return Err("Enter the environment variable the server reads, such as GITHUB_TOKEN".into());
    }
    let path = PathBuf::from(path);
    ensure_registered_mcp_path(&path)?;
    let entry = mcp_credential_entry(&path, &server_name)?;
    let previous = match entry.get_password() {
        Ok(previous) => Some(previous),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => return Err(format!("Could not read the saved credential: {error}")),
    };
    entry
        .set_password(&secret)
        .map_err(|error| format!("Could not store credential securely: {error}"))?;
    if let Err(error) = use_credential_launcher(&path, &server_name, variable) {
        let restored = match &previous {
            Some(previous) => entry.set_password(previous),
            None => entry.delete_credential(),
        };
        return Err(match restored {
            Ok(()) => format!("The credential was not saved: {error}"),
            Err(restore) => format!(
                "The server was not changed: {error}. The new credential could not be undone: {restore}"
            ),
        });
    }
    get_mcp_configurations()
}

#[tauri::command]
pub(crate) fn delete_mcp_credential(
    path: String,
    server_name: String,
) -> Result<Vec<McpConfiguration>, String> {
    let path = PathBuf::from(path);
    ensure_registered_mcp_path(&path)?;
    stop_using_credential_launcher(&path, &server_name)?;
    match mcp_credential_entry(&path, &server_name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => get_mcp_configurations(),
        Err(error) => Err(format!("Could not remove the stored credential: {error}")),
    }
}

pub(crate) fn delete_removed_server_credential(path: &Path, name: &str) -> Result<(), String> {
    let entry = match keyring::Entry::new(
        "Universal Agent Skill Manager",
        &mcp_credential_account(path, name),
    ) {
        Ok(entry) => entry,
        // Without a credential store, nothing can have been saved.
        Err(keyring::Error::NoDefaultStore) => return Ok(()),
        Err(error) => return Err(removed_server_credential_error(name, &error)),
    };
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(removed_server_credential_error(name, &error)),
    }
}

pub(crate) fn removed_server_credential_error(name: &str, error: &keyring::Error) -> String {
    format!(
        "MCP server '{name}' was removed, but its saved credential could not be deleted: {error}"
    )
}
