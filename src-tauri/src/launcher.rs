//! Invocation prompts and the active application.

use super::*;

pub(crate) static LAST_ACTIVE: Mutex<Option<ActiveAgent>> = Mutex::new(None);

#[tauri::command(async)]
pub(crate) fn get_invocation_prompt(skill_id: String, agent_id: String) -> Result<String, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skills = scan_central_skills(&skills_root(&storage))?;
    let skill = skills
        .iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| "The selected skill is no longer available".to_string())?;
    let agent = detect_agents()?
        .into_iter()
        .find(|agent| agent.id == agent_id)
        .ok_or_else(|| "Select a supported coding agent".to_string())?;
    let skill_directory = skill.path.replace('\\', "/");
    let uses_global_directory = agent.uses_global_directory;
    let agent_directory = if uses_global_directory {
        None
    } else {
        installed_skill_path(&installed_paths(&db()?)?, &agent, skill)
    };
    let (reference, access_note) = match agent_directory {
        Some(path) => (
            path.to_string_lossy().replace('\\', "/"),
            format!(
                "The skill is installed in {}'s configured skill directory.",
                agent.name
            ),
        ),
        None if uses_global_directory => (
            skill_directory,
            format!(
                "The skill is in the global skill directory that UASM uses for {}.",
                agent.name
            ),
        ),
        None => (
            skill_directory,
            format!(
                "The skill is in UASM central storage and is not confirmed as installed for {}. If you cannot access this path, use UASM to sync it first.",
                agent.name
            ),
        ),
    };
    Ok(format!(
        "Use the UASM skill \"{}\" for the current task.\n\nRead the complete skill instructions at `{}/SKILL.md` and any relevant files in that skill directory before responding. Follow those instructions only where they are relevant to the current task. Do not claim to have loaded the skill if you cannot access the files.\n\n{}",
        skill.name, reference, access_note
    ))
}

#[tauri::command]
pub(crate) async fn get_active_agent() -> Result<ActiveAgent, String> {
    tauri::async_runtime::spawn_blocking(get_active_agent_blocking)
        .await
        .map_err(|error| format!("Active agent detection task failed: {error}"))?
}

pub(crate) fn get_active_agent_blocking() -> Result<ActiveAgent, String> {
    match LAST_ACTIVE.lock().ok().and_then(|last| last.clone()) {
        Some(active) => Ok(active),
        None => detect_active_agent(),
    }
}

/// Editors put their name in the title as a part of its own, such as "main.rs - app - Cursor".
/// Other windows can mention the word, such as a web page about the CSS cursor.
pub(crate) fn agent_in_title(title: &str) -> Option<(&'static str, &'static str)> {
    [("cursor", "Cursor"), ("windsurf", "Windsurf")]
        .into_iter()
        .find(|(_, name)| title.split(" - ").any(|part| part.trim() == *name))
}

pub(crate) fn detect_active_agent() -> Result<ActiveAgent, String> {
    Ok(active_agent_in(&typing::focused_window()))
}

pub(crate) fn active_agent_in(window: &typing::FocusedWindow) -> ActiveAgent {
    if !typing::SUPPORTED {
        return ActiveAgent {
            application: "Active application detection is unavailable on this platform".into(),
            agent_id: None,
            agent_name: None,
            project: None,
        };
    }
    let agent = typing::agent_in_window(window);
    ActiveAgent {
        application: if window.title.is_empty() {
            "Unknown application".into()
        } else {
            window.title.clone()
        },
        agent_name: agent.and_then(|id| {
            agent_definitions()
                .into_iter()
                .find(|agent| agent.id == id)
                .map(|agent| agent.name.to_string())
        }),
        agent_id: agent.map(str::to_string),
        project: window
            .title
            .split(" - ")
            .next()
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    }
}
