//! Data shared with the user interface.

use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Agent {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) custom: bool,
    pub(crate) detected: bool,
    /// What proves the agent is installed, such as the path of its command.
    pub(crate) detected_by: Option<String>,
    /// The agent is not installed, but its configuration folder still exists.
    pub(crate) leftover_config: bool,
    /// The user's correction: "shown", "hidden", or None for automatic detection.
    pub(crate) presence: Option<String>,
    pub(crate) config_path: Option<String>,
    pub(crate) skill_path: Option<String>,
    pub(crate) manual_path: Option<String>,
    pub(crate) native_path: Option<String>,
    pub(crate) uses_global_directory: bool,
    /// The agent's own skill folder is a link into the global directory, so the agent
    /// finds every library skill by itself.
    pub(crate) connected: bool,
    /// Why a connected agent cannot reach the global directory right now.
    pub(crate) connection_problem: Option<String>,
    /// How a connected agent's folder shows skills: "mirror" (real files) or "link".
    pub(crate) link_style: Option<String>,
    /// Skills in a connected agent's folder that are copies: the library's drive refused
    /// hard links, so they take their space a second time.
    pub(crate) copied_skills: usize,
    pub(crate) skill_count: usize,
    pub(crate) supports_native_skills: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Skill {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) category: String,
    pub(crate) path: String,
    pub(crate) source: String,
    pub(crate) version: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) compatibility: Vec<String>,
    pub(crate) dependencies: Vec<String>,
    /// Tags in UASM. For a skill outside the library, the tags it would get.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppState {
    pub(crate) initialized: bool,
    pub(crate) storage_path: Option<String>,
    /// The folder in the library that installed skills are saved in.
    pub(crate) skills_path: Option<String>,
    /// Where downloads are kept while the user reviews them.
    pub(crate) downloads_path: String,
    /// The configured library when it cannot be found, for example on an unplugged drive.
    pub(crate) missing_storage_path: Option<String>,
    pub(crate) storage_size_bytes: u64,
    /// Installed agents are connected to the global directory automatically.
    pub(crate) auto_connect: bool,
    pub(crate) agents: Vec<Agent>,
    pub(crate) skills: Vec<Skill>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillShortcut {
    pub(crate) skill_id: String,
    pub(crate) accelerator: String,
    pub(crate) registered: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShortcutSettings {
    pub(crate) launcher_accelerator: String,
    pub(crate) launcher_registered: bool,
    pub(crate) default_agent_id: String,
    /// Shortcuts of skills by skill ID, and of groups by "group:" and their ID.
    pub(crate) skill_shortcuts: Vec<SkillShortcut>,
    /// A shortcut types the command of its skill into the active app.
    pub(crate) types_commands: bool,
    pub(crate) typing_supported: bool,
    pub(crate) skill_agent_targets: HashMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillSource {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) description: String,
    pub(crate) category: String,
    pub(crate) built_in: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecurityFinding {
    pub(crate) category: String,
    pub(crate) severity: String,
    pub(crate) file: String,
    /// Where in the file it is, counted from 1, when it is in one place.
    #[serde(default)]
    pub(crate) line: Option<usize>,
    pub(crate) description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecurityReport {
    pub(crate) skill_id: String,
    pub(crate) skill_name: String,
    pub(crate) risk_level: String,
    pub(crate) findings: Vec<SecurityFinding>,
    pub(crate) disclaimer: String,
    /// Recognizes the inspected files, to notice when they change. Empty when they could not
    /// be read as a whole.
    #[serde(default)]
    pub(crate) content_hash: String,
}

/// Whether the inspection of a library skill still says something about its files.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecurityStatus {
    pub(crate) skill_id: String,
    /// Seconds since 1970.
    pub(crate) inspected_at: i64,
    /// The files are not the ones that were inspected.
    pub(crate) changed: bool,
    /// The user read the findings for exactly these files.
    pub(crate) reviewed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectionResult {
    pub(crate) reports: Vec<SecurityReport>,
    /// Skills that could not be inspected, with the reason.
    pub(crate) failed: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StagedSkill {
    pub(crate) skill: Skill,
    pub(crate) security_report: SecurityReport,
    /// The group these skills were shared as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct McpConfiguration {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) servers: Vec<String>,
    pub(crate) server_details: Vec<McpServerDetail>,
    pub(crate) custom: bool,
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct McpServerDetail {
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) tools: Vec<String>,
    pub(crate) permissions: Vec<String>,
    pub(crate) duplicate: bool,
    pub(crate) compatible_agents: Vec<String>,
    pub(crate) credential_stored: bool,
    /// The environment variable that passes the saved credential to the server.
    pub(crate) credential_variable: Option<String>,
    /// Connects to a URL instead of starting a command.
    pub(crate) remote: bool,
    pub(crate) command: Option<String>,
    pub(crate) args: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CapabilityEntry {
    pub(crate) skill_id: String,
    pub(crate) skill_name: String,
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) status: String,
    pub(crate) managed: bool,
    /// The agent is connected to the global directory, so the skill can be switched.
    pub(crate) connected: bool,
    pub(crate) detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActiveAgent {
    pub(crate) application: String,
    pub(crate) agent_id: Option<String>,
    pub(crate) agent_name: Option<String>,
    pub(crate) project: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreResult {
    pub(crate) state: AppState,
    pub(crate) restored: usize,
    pub(crate) skipped: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitHubAuthStatus {
    pub(crate) token_stored: bool,
}
