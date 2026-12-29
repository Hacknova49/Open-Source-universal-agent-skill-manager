//! The command-line tool `uasm-cli`, for coding agents and scripts.
//!
//! It works on the same library, settings and database as the app, whether or not the app
//! is open. It never connects or disconnects agents and never runs skill files.

use super::marketplace::search_marketplace;
use super::presets::{Preset, apply_preset, get_presets};
use super::sources::{github_repo_parts, preview_repository};
use super::updates::{
    Origin, SkillUpdate, apply_skill_update, check_skill_updates, check_updates_with,
    download_origin,
};
use super::*;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const LIBRARY_LOCK: &str = "library.lock";
const COMMAND_LOCK: &str = "cli.lock";

/// How long a command waits for the app, or for another command, before it gives up.
const PATIENCE: Duration = Duration::from_secs(60);

const EXIT_FAILED: i32 = 1;
const EXIT_USAGE: i32 = 2;
const EXIT_NEEDS_APPROVAL: i32 = 3;

/// Set in the command-line tool, not in the app.
static COMMAND_LINE: OnceLock<()> = OnceLock::new();

/// The app and the command-line tool keep separate previews, so neither deletes or
/// replaces a download that the other one has shown to the user.
pub(crate) fn staging_name(name: &str) -> String {
    if COMMAND_LINE.get().is_some() {
        format!("cli-{name}")
    } else {
        name.into()
    }
}

fn open_lock_file(name: &str) -> Result<fs::File, String> {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(app_dir()?.join(name))
        .map_err(|error| error.to_string())
}

/// Keeps threads and other UASM processes away from the library. The operating system
/// releases a file lock when its process ends, also after a crash, so the lock file that
/// stays behind blocks nobody. Threads are always locked first, so two holders can never
/// wait for each other.
pub(crate) struct LibraryGuard {
    // Fields are dropped in this order.
    _processes: Option<fs::File>,
    _threads: std::sync::MutexGuard<'static, ()>,
}

impl LibraryGuard {
    pub(crate) fn new(threads: std::sync::MutexGuard<'static, ()>) -> Self {
        let processes = open_lock_file(LIBRARY_LOCK).and_then(|file| {
            file.lock().map_err(|error| error.to_string())?;
            Ok(file)
        });
        // Some network drives have no file locks; the library must stay usable there.
        if let Err(error) = &processes {
            eprintln!("Could not lock the library for other programs: {error}");
        }
        Self {
            _processes: processes.ok(),
            _threads: threads,
        }
    }
}

/// Takes a lock file, or gives up after `patience`.
pub(crate) fn lock_file(
    name: &str,
    patience: Duration,
    busy: &str,
) -> Result<Option<fs::File>, Failure> {
    let file = open_lock_file(name)?;
    let deadline = Instant::now() + patience;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(fs::TryLockError::WouldBlock) => return Err(Failure::new("busy", busy)),
            Err(fs::TryLockError::Error(error)) => {
                eprintln!("Could not use the lock file {name}: {error}");
                return Ok(None);
            }
        }
    }
}

/// Gives up with a clear message when the app is busy for long. The change itself takes
/// the lock again, because the lock cannot be taken twice.
fn wait_for_library() -> Result<(), Failure> {
    lock_file(
        LIBRARY_LOCK,
        PATIENCE,
        "UASM is busy with the library. Try again in a moment.",
    )
    .map(drop)
}

#[derive(Debug)]
pub(crate) struct Output {
    pub(crate) text: String,
    pub(crate) data: Value,
}

#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) code: &'static str,
    pub(crate) message: String,
    pub(crate) exit_code: i32,
    /// What was found before the failure, such as an inspection.
    pub(crate) text: String,
    pub(crate) details: Value,
}

impl Failure {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            exit_code: EXIT_FAILED,
            text: String::new(),
            details: Value::Null,
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self {
            exit_code: EXIT_USAGE,
            ..Self::new("usage", message)
        }
    }

    fn with(self, text: String, details: Value) -> Self {
        Self {
            text,
            details,
            ..self
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::new("failed", message)
    }
}

struct Command {
    name: &'static str,
    arguments: &'static str,
    options: &'static [&'static str],
    about: &'static str,
    /// Changes something or uses the download folder, so only one runs at a time.
    exclusive: bool,
}

const fn command(
    name: &'static str,
    arguments: &'static str,
    options: &'static [&'static str],
    exclusive: bool,
    about: &'static str,
) -> Command {
    Command {
        name,
        arguments,
        options,
        about,
        exclusive,
    }
}

const COMMANDS: &[Command] = &[
    command(
        "list",
        "",
        &["--tag <tag>"],
        false,
        "Skills in the library, and the agents that have them",
    ),
    command(
        "show",
        "<skill>",
        &[],
        false,
        "One skill: description, location, inspection and agents",
    ),
    command(
        "search",
        "<words>",
        &[],
        false,
        "Search the public skills.sh directory",
    ),
    command(
        "install",
        "<GitHub link | owner/repo@skill | folder>",
        &[
            "--skill <name>",
            "--all",
            "--yes",
            "--accept-high-risk",
            "--dry-run",
        ],
        true,
        "Inspect a skill, then add it to the library",
    ),
    command(
        "enable",
        "<skill>",
        &["--for <agent>", "--dry-run"],
        true,
        "Turn a skill on for a connected agent",
    ),
    command(
        "disable",
        "<skill>",
        &["--for <agent>", "--dry-run"],
        true,
        "Turn a skill off for a connected agent",
    ),
    command("agents", "", &[], false, "Coding agents on this computer"),
    command(
        "status",
        "",
        &[],
        false,
        "The library, connected agents and problems",
    ),
    command("doctor", "", &[], false, "The same as status"),
    command(
        "sync",
        "",
        &["--dry-run"],
        true,
        "Bring connected agents in step with the library",
    ),
    command(
        "updates",
        "",
        &[],
        true,
        "Check for new versions; installs nothing",
    ),
    command(
        "update",
        "<skill> | --all",
        &[
            "--all",
            "--yes",
            "--accept-high-risk",
            "--replace-edits",
            "--dry-run",
        ],
        true,
        "Inspect a new version, then install it",
    ),
    command(
        "remove",
        "<skill>",
        &["--yes", "--dry-run"],
        true,
        "Remove a skill from the library; a copy stays in Backups",
    ),
    command("presets", "", &[], false, "Named groups of skills"),
    command(
        "preset",
        "apply|remove <preset>",
        &["--for <agent>", "--dry-run"],
        true,
        "Turn the skills of a preset on or off for an agent",
    ),
    command("help", "", &[], false, "This text"),
    command("version", "", &[], false, "The version of UASM"),
];

#[derive(Debug, Default)]
pub(crate) struct Request {
    pub(crate) words: Vec<String>,
    dry_run: bool,
    yes: bool,
    accept_high_risk: bool,
    replace_edits: bool,
    all: bool,
    skill: Option<String>,
    tag: Option<String>,
    agents: Vec<String>,
}

impl Request {
    /// The flags that are needed but were not given.
    fn missing(&self, needed: &[&'static str]) -> Vec<&'static str> {
        needed
            .iter()
            .copied()
            .filter(|flag| match *flag {
                "--yes" => !self.yes,
                "--accept-high-risk" => !self.accept_high_risk,
                "--replace-edits" => !self.replace_edits,
                _ => true,
            })
            .collect()
    }
}

/// Unknown options, and options that a command does not use, are errors: a mistyped
/// `--dry-run` must not make a change.
pub(crate) fn parse(arguments: &[String]) -> Result<Request, Failure> {
    let mut request = Request::default();
    let mut used = Vec::new();
    let mut help = false;
    let mut version = false;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if !argument.starts_with('-') {
            request.words.push(argument.clone());
            continue;
        }
        let (name, inline) = match argument.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (argument.as_str(), None),
        };
        if ["--for", "--skill", "--tag"].contains(&name) {
            let value = inline
                .or_else(|| arguments.next().cloned())
                .filter(|value| !value.trim().is_empty() && !value.starts_with('-'))
                .ok_or_else(|| Failure::usage(format!("{name} needs a name after it")))?;
            match name {
                "--for" => request.agents.push(value),
                "--skill" => request.skill = Some(value),
                _ => request.tag = Some(value),
            }
            used.push(name);
            continue;
        }
        if inline.is_some() {
            return Err(Failure::usage(format!("{name} does not take a value")));
        }
        match name {
            "--json" => continue,
            "--help" | "-h" => help = true,
            "--version" | "-V" => version = true,
            "--dry-run" => request.dry_run = true,
            "--yes" => request.yes = true,
            "--accept-high-risk" => request.accept_high_risk = true,
            "--replace-edits" => request.replace_edits = true,
            "--all" => request.all = true,
            _ => return Err(Failure::usage(format!("Unknown option: {name}"))),
        }
        used.push(name);
    }
    if help || version || request.words.is_empty() {
        let word = if version && !help { "version" } else { "help" };
        request.words = vec![word.into()];
        return Ok(request);
    }
    let command = find_command(&request.words[0])?;
    let unused = used.iter().find(|name| {
        !command
            .options
            .iter()
            .any(|option| option.split(' ').next() == Some(**name))
    });
    match unused {
        Some(name) => Err(Failure::usage(format!(
            "\"{}\" does not use {name}",
            command.name
        ))),
        None => Ok(request),
    }
}

fn find_command(name: &str) -> Result<&'static Command, Failure> {
    COMMANDS
        .iter()
        .find(|command| command.name == name)
        .ok_or_else(|| {
            Failure::usage(format!(
                "Unknown command: {name}. \"uasm-cli help\" lists the commands."
            ))
        })
}

pub(crate) fn run_arguments(arguments: &[String]) -> Result<Output, Failure> {
    let request = parse(arguments)?;
    let command = find_command(&request.words[0])?;
    let _only_command = if command.exclusive {
        lock_file(
            COMMAND_LOCK,
            PATIENCE,
            "Another uasm-cli command is still running. Try again when it is done.",
        )?
    } else {
        None
    };
    let words = request.words.iter().map(String::as_str).collect::<Vec<_>>();
    match words.as_slice() {
        ["help", ..] => Ok(help()),
        ["version"] => Ok(Output {
            text: format!("uasm-cli {}", env!("CARGO_PKG_VERSION")),
            data: json!({ "version": env!("CARGO_PKG_VERSION") }),
        }),
        ["list"] => list(request.tag.as_deref()),
        ["show", skill] => show(skill),
        ["search", words @ ..] if !words.is_empty() => search(&words.join(" ")),
        ["install", source] => install(source, &request),
        ["enable", skill] => switch(skill, true, &request),
        ["disable", skill] => switch(skill, false, &request),
        ["agents"] => agents(),
        ["status" | "doctor"] => status(),
        ["sync"] => synchronize(&request),
        ["updates"] => updates(),
        ["update"] if request.all => update_with(None, &request, download_origin),
        ["update", skill] if !request.all => update_with(Some(*skill), &request, download_origin),
        ["remove", skill] => remove(skill, &request),
        ["presets"] => list_presets(),
        ["preset", "apply", name] => switch_preset(name, true, &request),
        ["preset", "remove", name] => switch_preset(name, false, &request),
        _ => Err(Failure::usage(format!(
            "Use it like this: uasm-cli {} {}. Put a name with spaces in quotes.",
            command.name, command.arguments
        ))),
    }
}

/// What to print to stdout and to stderr, and the exit code.
pub(crate) fn render(result: Result<Output, Failure>, as_json: bool) -> (String, String, i32) {
    let object = |ok: bool, value: Value| {
        let mut fields = match value {
            Value::Object(fields) => fields,
            _ => serde_json::Map::new(),
        };
        fields.insert("ok".into(), json!(ok));
        fields
    };
    match result {
        Ok(output) if as_json => (
            format!("{}\n", Value::Object(object(true, output.data))),
            String::new(),
            0,
        ),
        Ok(output) => (printable(&output.text), String::new(), 0),
        Err(failure) if as_json => {
            let mut fields = object(false, failure.details);
            fields.insert("code".into(), json!(failure.code));
            fields.insert("message".into(), json!(failure.message));
            let line = format!("{}\n", Value::Object(fields));
            (String::new(), line, failure.exit_code)
        }
        Err(failure) => (
            printable(&failure.text),
            printable(&format!("Error: {}", failure.message)),
            failure.exit_code,
        ),
    }
}

/// Text from skills must not control the terminal or reorder what is shown.
fn printable(text: &str) -> String {
    let text = text
        .chars()
        .filter(|c| {
            let reorders = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            *c == '\n' || (!c.is_control() && !reorders)
        })
        .collect::<String>();
    match text.trim_end() {
        "" => String::new(),
        text => format!("{text}\n"),
    }
}

/// Runs the command line of this process and returns its exit code.
pub fn run_cli() -> i32 {
    let _ = COMMAND_LINE.set(());
    let arguments = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().to_string())
        .collect::<Vec<_>>();
    let as_json = arguments.iter().any(|argument| argument == "--json");
    let (output, error, code) = render(run_arguments(&arguments), as_json);
    // The reader can have closed the pipe, which is not a failure of the command.
    let _ = std::io::stdout().write_all(output.as_bytes());
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().write_all(error.as_bytes());
    code
}

fn help() -> Output {
    let mut text = String::from(
        "uasm-cli manages the skill library of Universal Agent Skill Manager.\n\nCommands:\n",
    );
    for command in COMMANDS {
        let usage = format!("{} {}", command.name, command.arguments);
        text.push_str(&format!("  {}\n      {}\n", usage.trim(), command.about));
        if !command.options.is_empty() {
            text.push_str(&format!("      Options: {}\n", command.options.join(", ")));
        }
    }
    text.push_str(
        "\nEvery command accepts --json. The start of a name is enough when only one name begins with it; \"remove\" needs the whole name.\n\
         --yes allows medium risk and removal. High risk needs --yes and --accept-high-risk. --replace-edits allows an update to replace your own edits.\n\
         Exit codes: 0 done, 1 failed, 2 wrong usage, 3 needs approval.\n",
    );
    let commands = COMMANDS
        .iter()
        .map(|command| {
            json!({
                "name": command.name,
                "arguments": command.arguments,
                "options": command.options,
                "about": command.about,
            })
        })
        .collect::<Vec<_>>();
    Output {
        text,
        data: json!({ "commands": commands }),
    }
}

struct Library {
    storage: PathBuf,
    root: PathBuf,
    skills: Vec<Skill>,
}

fn open_library() -> Result<Library, Failure> {
    let Some(storage) = storage_path()? else {
        return Err(match configured_storage_path()? {
            Some(path) => Failure::new(
                "library_missing",
                format!(
                    "The skill library at {} cannot be found. Is its drive connected?",
                    path.display()
                ),
            ),
            None => Failure::new(
                "no_library",
                "No skill library is set up. Open UASM and choose a folder first.",
            ),
        });
    };
    let root = skills_root(&storage);
    let skills = scan_central_skills(&root)?;
    Ok(Library {
        storage,
        root,
        skills,
    })
}

fn folder_name(skill: &Skill) -> String {
    Path::new(&skill.path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

fn skill_names(skill: &Skill) -> (String, Vec<String>) {
    (
        skill.id.clone(),
        vec![skill.name.clone(), folder_name(skill)],
    )
}

fn agent_names(agent: &Agent) -> (String, Vec<String>) {
    (agent.id.clone(), vec![agent.name.clone(), agent.id.clone()])
}

/// Finds the item with this ID or name, or the only one whose name starts with it.
fn pick<'a, T>(
    kind: &str,
    query: &str,
    items: &'a [T],
    names: impl Fn(&T) -> (String, Vec<String>),
) -> Result<&'a T, Failure> {
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return Err(Failure::usage(format!("Enter the name of a {kind}")));
    }
    let matching = |exact: bool| {
        items
            .iter()
            .filter(|item| {
                let (id, names) = names(item);
                if exact {
                    id.to_lowercase() == wanted
                        || names.iter().any(|name| name.to_lowercase() == wanted)
                } else {
                    names
                        .iter()
                        .any(|name| name.to_lowercase().starts_with(&wanted))
                }
            })
            .collect::<Vec<_>>()
    };
    let mut found = matching(true);
    if found.is_empty() {
        found = matching(false);
    }
    match found.as_slice() {
        [item] => Ok(*item),
        [] => Err(Failure::new(
            "not_found",
            format!("No {kind} is named \"{query}\""),
        )),
        several => {
            let matches = several
                .iter()
                .map(|item| {
                    let (id, names) = names(item);
                    json!({ "id": id, "name": names[0] })
                })
                .collect::<Vec<_>>();
            let labels = several
                .iter()
                .map(|item| {
                    let (id, names) = names(item);
                    format!("{} (ID {id})", names[0])
                })
                .collect::<Vec<_>>();
            Err(Failure::new(
                "ambiguous",
                format!(
                    "\"{query}\" fits more than one {kind}: {}. Use the whole name or the ID.",
                    labels.join(", ")
                ),
            )
            .with(String::new(), json!({ "matches": matches })))
        }
    }
}

impl Library {
    fn find(&self, query: &str) -> Result<&Skill, Failure> {
        pick("skill", query, &self.skills, skill_names)
    }
}

/// Skill IDs, each with the IDs of the agents that have the skill.
fn agents_by_skill() -> Result<HashMap<String, Vec<String>>, Failure> {
    let mut agents: HashMap<String, Vec<String>> = HashMap::new();
    for entry in get_capability_matrix()? {
        if ["enabled", "installed"].contains(&entry.status.as_str()) {
            agents
                .entry(entry.skill_id)
                .or_default()
                .push(entry.agent_id);
        }
    }
    Ok(agents)
}

fn count(number: usize, noun: &str) -> String {
    format!("{number} {noun}{}", if number == 1 { "" } else { "s" })
}

/// One line of at most `limit` characters, so a description cannot imitate other output.
fn one_line(text: &str, limit: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= limit {
        return line;
    }
    let short = line.chars().take(limit).collect::<String>();
    format!("{short}...")
}

fn or_none(names: &[String]) -> String {
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

fn skill_json(skill: &Skill, agents: &[String]) -> Value {
    json!({
        "id": skill.id,
        "name": skill.name,
        "folder": folder_name(skill),
        "description": skill.description,
        "category": skill.category,
        "tags": skill.tags,
        "version": skill.version,
        "author": skill.author,
        "source": skill.source,
        "path": skill.path,
        "agents": agents,
    })
}

fn list(tag: Option<&str>) -> Result<Output, Failure> {
    let library = open_library()?;
    let agents = agents_by_skill()?;
    let tag = tag.map(|tag| tag.trim().trim_start_matches('#').to_lowercase());
    let mut text = String::new();
    let mut skills = Vec::new();
    for skill in &library.skills {
        let wanted = tag
            .as_ref()
            .is_none_or(|tag| skill.tags.iter().any(|given| given.to_lowercase() == *tag));
        if !wanted {
            continue;
        }
        let agents = agents.get(&skill.id).cloned().unwrap_or_default();
        text.push_str(&format!(
            "{}\n    {}\n    Agents: {}\n",
            one_line(&skill.name, 80),
            one_line(&skill.description, 160),
            or_none(&agents)
        ));
        skills.push(skill_json(skill, &agents));
    }
    text.push_str(&count(skills.len(), "skill"));
    Ok(Output {
        text,
        data: json!({ "skills": skills }),
    })
}

fn report_text(report: &SecurityReport) -> String {
    let mut text = format!(
        "{}: {} risk, {}\n",
        one_line(&report.skill_name, 80),
        report.risk_level,
        count(report.findings.len(), "finding")
    );
    for finding in &report.findings {
        text.push_str(&format!(
            "    [{}] {}: {}. {}\n",
            finding.severity,
            one_line(&finding.file, 200),
            finding.category,
            one_line(&finding.description, 300)
        ));
    }
    text
}

fn show(query: &str) -> Result<Output, Failure> {
    let library = open_library()?;
    let skill = library.find(query)?;
    let agents = agents_by_skill()?.remove(&skill.id).unwrap_or_default();
    let report = get_security_reports()?
        .into_iter()
        .find(|report| report.skill_id == skill.id);
    let mut text = format!(
        "{}\n    {}\n    Folder: {}\n    Source: {}\n    Category: {}\n    Tags: {}\n    Version: {}\n    Agents: {}\n",
        one_line(&skill.name, 80),
        one_line(&skill.description, 1000),
        skill.path,
        one_line(&skill.source, 200),
        one_line(&skill.category, 80),
        or_none(&skill.tags),
        one_line(skill.version.as_deref().unwrap_or("not given"), 80),
        or_none(&agents)
    );
    match &report {
        Some(report) => text.push_str(&format!("Inspection of {}", report_text(report))),
        None => text.push_str("Not inspected yet.\n"),
    }
    let mut data = skill_json(skill, &agents);
    data["securityReport"] = json!(report);
    Ok(Output {
        text,
        data: json!({ "skill": data }),
    })
}

fn search(words: &str) -> Result<Output, Failure> {
    let mut text = String::new();
    let mut skills = Vec::new();
    for found in search_marketplace(words.into())? {
        let install = format!("{}@{}", found.source, found.skill_id);
        text.push_str(&format!(
            "{install}\n    {}, {}\n",
            one_line(&found.name, 80),
            count(found.installs as usize, "install")
        ));
        skills.push(json!({
            "name": found.name,
            "source": found.source,
            "installs": found.installs,
            "install": install,
        }));
    }
    text.push_str(&format!("{} on skills.sh", count(skills.len(), "result")));
    Ok(Output {
        text,
        data: json!({ "skills": skills }),
    })
}

/// The flags that allow a skill with this risk to be installed.
fn risk_flags(risk_level: &str) -> Vec<&'static str> {
    match risk_level {
        "low" => vec![],
        "medium" => vec!["--yes"],
        _ => vec!["--yes", "--accept-high-risk"],
    }
}

fn needs_approval(missing: &[&str], text: String, mut details: Value) -> Failure {
    details["missing"] = json!(missing);
    Failure {
        exit_code: EXIT_NEEDS_APPROVAL,
        ..Failure::new(
            "needs_approval",
            format!(
                "Nothing was changed. Show this to the user; if they agree, run the command again with {}.",
                missing.join(" ")
            ),
        )
    }
    .with(text, details)
}

/// Downloads or copies the skills of `source` for inspection. Also returns whether they
/// come from GitHub.
fn stage(source: &str, only: Option<&str>) -> Result<(Vec<StagedSkill>, bool), Failure> {
    if source.starts_with("https://") || source.starts_with("http://") {
        return Ok((preview_repository(source, only)?, true));
    }
    let (repository, named) = match source.rsplit_once('@') {
        Some((repository, skill)) if !skill.is_empty() => (repository, Some(skill)),
        _ => (source, None),
    };
    let link = format!("https://github.com/{repository}");
    // A path such as ../a/b is read as a link too, but does not come out the same.
    let is_repository =
        github_repo_parts(&link).is_ok_and(|(owner, name)| format!("{owner}/{name}") == repository);
    let folder = Path::new(source);
    if is_repository && (named.is_some() || !folder.is_dir()) {
        return Ok((preview_repository(&link, named.or(only))?, true));
    }
    if !folder.is_dir() {
        return Err(Failure::new(
            "not_found",
            format!("\"{source}\" is not a GitHub link, owner/repo@skill, or a folder"),
        ));
    }
    if only.is_some() {
        return Err(Failure::usage(
            "--skill is for GitHub. Give the folder of the skill itself.",
        ));
    }
    // "." has no name, and the folder name can become the skill's name.
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    let folder = plain_path(&folder.to_string_lossy());
    Ok((stage_local_skill(Path::new(&folder))?, false))
}

struct Planned<'a> {
    staged: &'a StagedSkill,
    folder: String,
    unchanged: bool,
    /// Pass it to the installer: a new skill, or a known one whose source is recorded.
    hand_over: bool,
}

fn install(source: &str, request: &Request) -> Result<Output, Failure> {
    let library = open_library()?;
    let result = stage(source, request.skill.as_deref())
        .and_then(|(staged, from_github)| install_staged(&library, &staged, from_github, request));
    prune_staging(None);
    result
}

fn install_staged(
    library: &Library,
    staged: &[StagedSkill],
    from_github: bool,
    request: &Request,
) -> Result<Output, Failure> {
    let names = staged
        .iter()
        .map(|item| item.skill.name.clone())
        .collect::<Vec<_>>();
    if staged.len() > 1 && !request.all {
        return Err(Failure::new(
            "several_skills",
            format!(
                "This repository has {} skills: {}. Add --skill <name> for one of them, use a link to its folder, or add --all.",
                staged.len(),
                one_line(&names.join(", "), 2000)
            ),
        )
        .with(String::new(), json!({ "skills": names })));
    }

    let mut text = String::new();
    let mut needed = Vec::new();
    let mut plans = Vec::new();
    let mut folders = HashSet::new();
    for item in staged {
        let name = safe_destination_name(&item.skill.name);
        let top = library.root.join(&name);
        // The installer adds "-skill" when a category has the skill's name.
        let folder = if top.is_dir() && !top.join("SKILL.md").is_file() {
            format!("{name}-skill")
        } else {
            name
        };
        if !folders.insert(folder.clone()) {
            return Err(Failure::new(
                "several_skills",
                format!(
                    "Two of these skills are named \"{folder}\". Use a link to the folder of the one you want."
                ),
            ));
        }
        text.push_str(&report_text(&item.security_report));
        let existing = library
            .skills
            .iter()
            .find(|skill| folder_key(Path::new(&skill.path)) == folder);
        let unchanged = match existing {
            Some(skill) => {
                directory_hash(Path::new(&skill.path))?
                    == directory_hash(Path::new(&item.skill.path))?
            }
            None => false,
        };
        if let (Some(skill), false) = (existing, unchanged) {
            return Err(Failure::new(
                "already_exists",
                format!(
                    "The library already has another version of \"{}\". Use \"update\" for a new version from its source, or remove it first.",
                    skill.name
                ),
            )
            .with(text, json!({ "existing": skill_json(skill, &[]) })));
        }
        if !unchanged {
            for flag in risk_flags(&item.security_report.risk_level) {
                if !needed.contains(&flag) {
                    needed.push(flag);
                }
            }
        }
        plans.push(Planned {
            staged: item,
            unchanged,
            hand_over: !unchanged
                || (from_github && existing.is_some_and(|skill| Path::new(&skill.path) == top)),
            folder,
        });
    }

    let describe = |plan: &Planned, result: &str, agents: &[String]| {
        json!({
            "name": plan.staged.skill.name,
            "folder": plan.folder,
            "result": if plan.unchanged { "unchanged" } else { result },
            "securityReport": plan.staged.security_report,
            "agents": agents,
        })
    };
    let describe_all = |result: &str| {
        plans
            .iter()
            .map(|plan| describe(plan, result, &[]))
            .collect::<Vec<_>>()
    };
    if request.dry_run {
        text.push_str(&match needed.as_slice() {
            [] => "Nothing was changed. Installing needs no approval.".to_string(),
            needed => format!(
                "Nothing was changed. Installing needs approval: {}",
                needed.join(" ")
            ),
        });
        return Ok(Output {
            text,
            data: json!({ "dryRun": true, "requires": needed, "skills": describe_all("wouldInstall") }),
        });
    }
    let missing = request.missing(&needed);
    if !missing.is_empty() {
        let details = json!({ "skills": describe_all("needsApproval") });
        return Err(needs_approval(&missing, text, details));
    }

    wait_for_library()?;
    let mut installed: Vec<String> = Vec::new();
    for plan in plans.iter().filter(|plan| plan.hand_over) {
        if let Err(error) = install_staged_skill_blocking(plan.staged.skill.path.clone(), None) {
            let before = if installed.is_empty() {
                String::new()
            } else {
                format!(" Installed before that: {}.", installed.join(", "))
            };
            return Err(Failure::new(
                "failed",
                format!(
                    "Could not install \"{}\": {error}.{before}",
                    plan.staged.skill.name
                ),
            )
            .with(text, json!({ "installed": installed })));
        }
        if !plan.unchanged {
            installed.push(plan.staged.skill.name.clone());
        }
    }
    let after = open_library()?;
    let agents = agents_by_skill()?;
    let mut skills = Vec::new();
    for plan in &plans {
        let agents = after
            .skills
            .iter()
            .find(|skill| folder_key(Path::new(&skill.path)) == plan.folder)
            .and_then(|skill| agents.get(&skill.id).cloned())
            .unwrap_or_default();
        text.push_str(&format!(
            "{} {}. Agents: {}\n",
            if plan.unchanged {
                "Already in the library:"
            } else {
                "Installed"
            },
            one_line(&plan.staged.skill.name, 80),
            or_none(&agents)
        ));
        skills.push(describe(plan, "installed", &agents));
    }
    Ok(Output {
        text,
        data: json!({ "dryRun": false, "skills": skills }),
    })
}

/// The agents given with `--for`. The command line does not connect agents, so they must
/// be connected already.
fn chosen_agents(request: &Request) -> Result<Vec<Agent>, Failure> {
    if request.agents.is_empty() {
        return Err(Failure::usage(
            "Say for which agent, for example: --for claude",
        ));
    }
    let all = detect_agents()?;
    let mut chosen: Vec<Agent> = Vec::new();
    for query in &request.agents {
        let agent = pick("agent", query, &all, agent_names)?;
        if !agent.connected {
            return Err(Failure::new(
                "agent_not_connected",
                format!(
                    "{} is not connected to the global directory. The user can connect it in UASM, under Coding Agents.",
                    agent.name
                ),
            ));
        }
        if !chosen.iter().any(|known| known.id == agent.id) {
            chosen.push(agent.clone());
        }
    }
    Ok(chosen)
}

/// Names for the text, IDs for JSON.
fn names_and_ids(agents: &[Agent]) -> (String, Vec<String>) {
    let names = agents.iter().map(|agent| agent.name.clone());
    (
        names.collect::<Vec<_>>().join(", "),
        agents.iter().map(|agent| agent.id.clone()).collect(),
    )
}

fn switch(query: &str, enabled: bool, request: &Request) -> Result<Output, Failure> {
    let library = open_library()?;
    let skill = library.find(query)?;
    let agents = chosen_agents(request)?;
    let state = if enabled { "on" } else { "off" };
    if !request.dry_run {
        wait_for_library()?;
        for agent in &agents {
            let entries = set_global_skill_enabled(agent.id.clone(), skill.id.clone(), enabled)?;
            let is_on = entries.iter().any(|entry| {
                entry.skill_id == skill.id
                    && entry.agent_id == agent.id
                    && entry.status == "enabled"
            });
            if is_on != enabled {
                return Err(Failure::new(
                    "not_applied",
                    format!(
                        "\"{}\" could not be turned {state} for {} yet. Run \"uasm-cli status\" to see why.",
                        skill.name, agent.name
                    ),
                ));
            }
        }
    }
    let (names, ids) = names_and_ids(&agents);
    Ok(Output {
        text: format!(
            "{} {} {state} for {names}.",
            one_line(&skill.name, 80),
            if request.dry_run { "would be" } else { "is" }
        ),
        data: json!({
            "dryRun": request.dry_run,
            "skill": skill.name,
            "enabled": enabled,
            "agents": ids,
        }),
    })
}

fn agents() -> Result<Output, Failure> {
    let mut text = String::new();
    let mut agents = Vec::new();
    for agent in detect_agents()? {
        if !agent.detected && !agent.connected {
            continue;
        }
        let state = match (&agent.connection_problem, agent.connected) {
            (Some(problem), _) => format!("connected, but {problem}"),
            (None, true) => "connected".to_string(),
            (None, false) => "not connected".to_string(),
        };
        text.push_str(&format!(
            "{} ({}): {state}, {}\n",
            one_line(&agent.name, 80),
            agent.id,
            count(agent.skill_count, "skill")
        ));
        agents.push(json!({
            "id": agent.id,
            "name": agent.name,
            "detected": agent.detected,
            "connected": agent.connected,
            "problem": agent.connection_problem,
            "skillPath": agent.skill_path,
            "skillCount": agent.skill_count,
        }));
    }
    if agents.is_empty() {
        text.push_str("No coding agents were found.");
    }
    Ok(Output {
        text,
        data: json!({ "agents": agents }),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionState {
    id: String,
    name: String,
    problem: Option<String>,
    skills_on: usize,
    skills_off: usize,
    /// Skill folders that differ between the library and the agent.
    out_of_step: Vec<String>,
}

/// Compares the folder of every connected agent with the library. Changes nothing.
fn connection_states(library: &Library, agents: &[Agent]) -> Result<Vec<ConnectionState>, Failure> {
    let conn = db()?;
    let mut known = HashMap::new();
    for skill in &library.skills {
        let path = Path::new(&skill.path);
        // Like the synchronization, use the first of two skills with the same folder name.
        known
            .entry(folder_key(path))
            .or_insert_with(|| (path, directory_hash(path).ok()));
    }
    let mut states = Vec::new();
    for agent in agents.iter().filter(|agent| agent.connected) {
        let view = agent_view(&library.storage, &agent.id);
        let excluded = exclusions(&conn, &agent.id)?;
        let mut state = ConnectionState {
            id: agent.id.clone(),
            name: agent.name.clone(),
            problem: agent.connection_problem.clone(),
            skills_on: 0,
            skills_off: 0,
            out_of_step: Vec::new(),
        };
        for (key, (path, hash)) in &known {
            let folder = path.file_name().unwrap_or_default();
            let entry = view.join(folder);
            let in_step = if excluded.contains(key) {
                state.skills_off += 1;
                fs::symlink_metadata(&entry).is_err()
            } else {
                state.skills_on += 1;
                is_directory_link_to(&entry, path)
                    || (hash.is_some() && directory_hash(&entry).ok() == *hash)
            };
            if !in_step {
                state.out_of_step.push(folder.to_string_lossy().to_string());
            }
        }
        // Skills that the agent wrote and that are not in the library yet.
        for entry in fs::read_dir(&view).into_iter().flatten().flatten() {
            let path = entry.path();
            let folder = entry.file_name().to_string_lossy().to_string();
            if !folder.starts_with('.')
                && !is_link(&path)
                && path.join("SKILL.md").is_file()
                && !known.contains_key(&folder_key(&path))
            {
                state.out_of_step.push(folder);
            }
        }
        state.out_of_step.sort();
        states.push(state);
    }
    Ok(states)
}

fn status() -> Result<Output, Failure> {
    let library = match open_library() {
        Ok(library) => library,
        Err(failure) if ["no_library", "library_missing"].contains(&failure.code) => {
            return Ok(Output {
                text: format!("Problem: {}", failure.message),
                data: json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "libraryPath": null,
                    "skillCount": 0,
                    "autoConnect": false,
                    "healthy": false,
                    "synchronized": false,
                    "problems": [failure.message],
                    "connections": [],
                    "notConnected": [],
                }),
            });
        }
        Err(failure) => return Err(failure),
    };
    let agents = detect_agents()?;
    let states = connection_states(&library, &agents)?;
    let auto_connect = auto_connect_enabled(&db()?)?;
    let synchronized = states
        .iter()
        .all(|state| state.problem.is_none() && state.out_of_step.is_empty());
    let not_connected = agents
        .iter()
        .filter(|agent| agent.detected && !agent.connected)
        .map(|agent| agent.id.clone())
        .collect::<Vec<_>>();

    let mut problems = Vec::new();
    for state in &states {
        if let Some(problem) = &state.problem {
            problems.push(problem.clone());
        }
        if !state.out_of_step.is_empty() {
            problems.push(format!(
                "{} is not in step with the library: {}. Run \"uasm-cli sync\".",
                state.name,
                state.out_of_step.join(", ")
            ));
        }
    }
    let mut keys = HashSet::new();
    for skill in &library.skills {
        if !keys.insert(folder_key(Path::new(&skill.path))) {
            problems.push(format!(
                "Two skills use the folder name \"{}\"; agents get only one of them.",
                folder_name(skill)
            ));
        }
    }
    for entry in get_capability_matrix()? {
        if entry.status == "broken" {
            problems.push(format!(
                "The copy of \"{}\" for {} is missing or broken. Synchronize it again in UASM.",
                entry.skill_name, entry.agent_name
            ));
        }
    }

    let mut text = format!(
        "Library: {}, {}\n",
        library.root.display(),
        count(library.skills.len(), "skill")
    );
    for state in &states {
        text.push_str(&format!(
            "{} ({}): connected, {} on, {} off\n",
            one_line(&state.name, 80),
            state.id,
            state.skills_on,
            state.skills_off
        ));
    }
    if !not_connected.is_empty() {
        text.push_str(&format!("Not connected: {}\n", not_connected.join(", ")));
    }
    for problem in &problems {
        text.push_str(&format!("Problem: {}\n", one_line(problem, 1000)));
    }
    if problems.is_empty() {
        text.push_str("No problems found.\n");
    }
    Ok(Output {
        text,
        data: json!({
            "version": env!("CARGO_PKG_VERSION"),
            "libraryPath": library.storage.to_string_lossy(),
            "skillCount": library.skills.len(),
            "autoConnect": auto_connect,
            "healthy": problems.is_empty(),
            "synchronized": synchronized,
            "problems": problems,
            "connections": states,
            "notConnected": not_connected,
        }),
    })
}

fn synchronize(request: &Request) -> Result<Output, Failure> {
    let library = open_library()?;
    if request.dry_run {
        let states = connection_states(&library, &detect_agents()?)?;
        let mut text = String::new();
        for state in &states {
            text.push_str(&format!(
                "{}: would synchronize {}\n",
                one_line(&state.name, 80),
                or_none(&state.out_of_step)
            ));
        }
        text.push_str("Nothing was changed.");
        return Ok(Output {
            text,
            data: json!({ "dryRun": true, "connections": states }),
        });
    }
    wait_for_library()?;
    let mut total = GlobalSyncReport::default();
    // A skill that an agent is still writing is taken in once it is complete.
    for attempt in 0..4 {
        if attempt > 0 {
            std::thread::sleep(SETTLE);
        }
        let report = reconcile_global_links(SETTLE)?;
        total.linked += report.linked;
        total.removed += report.removed;
        total.adopted += report.adopted;
        total.repaired += report.repaired;
        total.copied += report.copied;
        total.pending = report.pending;
        total.problems = report.problems;
        if !total.pending {
            break;
        }
    }
    let mut text = format!(
        "{} added to agents, {} removed from agents, {} moved into the library, {} repaired.\n",
        count(total.linked, "skill"),
        total.removed,
        total.adopted,
        count(total.repaired, "folder")
    );
    if total.pending {
        text.push_str("A skill is still being written. Run \"uasm-cli sync\" again later.\n");
    }
    let details = json!({ "dryRun": false, "report": total });
    if !total.problems.is_empty() {
        return Err(Failure::new("sync_problems", total.problems.join("; ")).with(text, details));
    }
    Ok(Output {
        text,
        data: details,
    })
}

fn update_json(update: &SkillUpdate, result: &str, detail: &str, requires: &[&str]) -> Value {
    let files = update
        .files
        .iter()
        .map(|(path, change)| json!({ "path": path, "change": change }))
        .collect::<Vec<_>>();
    json!({
        "id": update.skill_id,
        "name": update.skill_name,
        "source": update.source,
        "result": result,
        "detail": detail,
        "localChanges": update.local_changes,
        "files": files,
        "requires": requires,
        "securityReport": update.security_report,
    })
}

fn update_text(update: &SkillUpdate) -> String {
    let name = one_line(&update.skill_name, 80);
    match update.status.as_str() {
        "current" => format!("{name}: up to date\n"),
        "update" => {
            let mut text = format!("{name}: new version from {}\n", update.source);
            for (path, change) in &update.files {
                text.push_str(&format!("    {change}: {}\n", one_line(path, 200)));
            }
            if update.local_changes {
                text.push_str("    You edited this skill; the update replaces your edits.\n");
            }
            if let Some(report) = &update.security_report {
                text.push_str(&format!("Inspection of {}", report_text(report)));
            }
            text
        }
        _ => format!("{name}: {}\n", one_line(&update.detail, 500)),
    }
}

/// Everything the user must agree to before this update replaces the library copy.
fn update_flags(update: &SkillUpdate) -> Vec<&'static str> {
    let mut flags = match &update.security_report {
        Some(report) => risk_flags(&report.risk_level),
        None => risk_flags("high"),
    };
    if update.local_changes {
        flags.push("--replace-edits");
    }
    flags
}

fn updates() -> Result<Output, Failure> {
    let library = open_library()?;
    let found = check_skill_updates()?;
    let mut text = String::new();
    let mut skills = Vec::new();
    for update in &found {
        text.push_str(&update_text(update));
        let requires = if update.status == "update" {
            update_flags(update)
        } else {
            vec![]
        };
        let result = match update.status.as_str() {
            "update" => "available",
            "current" => "current",
            _ => "failed",
        };
        skills.push(update_json(update, result, &update.detail, &requires));
    }
    let available = found
        .iter()
        .filter(|update| update.status == "update")
        .count();
    let unknown = library.skills.len().saturating_sub(found.len());
    text.push_str(&format!(
        "{} available. {} without a known source.",
        count(available, "update"),
        count(unknown, "skill")
    ));
    Ok(Output {
        text,
        data: json!({ "available": available, "withoutSource": unknown, "skills": skills }),
    })
}

/// Updates one skill, or every skill with a known source when `query` is None.
pub(crate) fn update_with(
    query: Option<&str>,
    request: &Request,
    download: impl Fn(&Origin) -> Result<Vec<u8>, String>,
) -> Result<Output, Failure> {
    let library = open_library()?;
    let origins = skill_origins(&db()?)?;
    let chosen = match query {
        Some(query) => vec![library.find(query)?],
        None => library.skills.iter().collect(),
    };
    let mut wanted = HashSet::new();
    let mut repositories = HashSet::new();
    for skill in chosen {
        if let Some((origin, _)) = origins.get(&skill.id) {
            wanted.insert(skill.id.clone());
            repositories.insert(Origin {
                folder: String::new(),
                ..origin.clone()
            });
        } else if query.is_some() {
            return Err(Failure::new(
                "no_source",
                format!(
                    "UASM does not know where \"{}\" came from, so it cannot be updated",
                    skill.name
                ),
            ));
        }
    }
    // The check covers the whole library; repositories of other skills are not downloaded.
    let found = check_updates_with(|origin| {
        if repositories.contains(origin) {
            download(origin)
        } else {
            Err("Not checked".into())
        }
    })?;

    let mut text = String::new();
    let mut skills = Vec::new();
    let mut held: Vec<&str> = Vec::new();
    let mut failures = Vec::new();
    let mut updated = 0;
    for update in found.iter().filter(|item| wanted.contains(&item.skill_id)) {
        text.push_str(&update_text(update));
        if update.status != "update" {
            let failed = update.status != "current";
            if failed {
                failures.push(format!("{}: {}", update.skill_name, update.detail));
            }
            let result = if failed { "failed" } else { "current" };
            skills.push(update_json(update, result, &update.detail, &[]));
            continue;
        }
        let requires = update_flags(update);
        let missing = request.missing(&requires);
        if request.dry_run {
            skills.push(update_json(update, "wouldUpdate", "", &requires));
        } else if !missing.is_empty() {
            text.push_str(&format!("    Not updated: needs {}\n", missing.join(" ")));
            for flag in missing {
                if !held.contains(&flag) {
                    held.push(flag);
                }
            }
            skills.push(update_json(update, "needsApproval", "", &requires));
        } else {
            let applied = wait_for_library()
                .map_err(|failure| failure.message)
                .and_then(|()| apply_skill_update(update.skill_id.clone(), request.replace_edits));
            match applied {
                Ok(_) => {
                    updated += 1;
                    text.push_str("    Updated. The replaced version is in Backups.\n");
                    skills.push(update_json(update, "updated", "", &requires));
                }
                Err(error) => {
                    text.push_str(&format!("    Not updated: {error}\n"));
                    failures.push(format!("{}: {error}", update.skill_name));
                    skills.push(update_json(update, "failed", &error, &requires));
                }
            }
        }
    }
    let details = json!({ "dryRun": request.dry_run, "updated": updated, "skills": skills });
    if !failures.is_empty() {
        return Err(Failure::new("update_failed", failures.join("; ")).with(text, details));
    }
    if query.is_some() && !held.is_empty() {
        return Err(needs_approval(&held, text, details));
    }
    text.push_str(&if request.dry_run {
        "Nothing was changed.".to_string()
    } else {
        format!("{} updated.", count(updated, "skill"))
    });
    Ok(Output {
        text,
        data: details,
    })
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

fn remove(query: &str, request: &Request) -> Result<Output, Failure> {
    let library = open_library()?;
    let skill = library.find(query)?;
    let (id, names) = skill_names(skill);
    // Running the same command twice must not remove a second skill with a longer name.
    let wanted = query.trim().to_lowercase();
    if id != wanted && !names.iter().any(|name| name.to_lowercase() == wanted) {
        return Err(Failure::new(
            "not_found",
            format!(
                "No skill is named \"{query}\". To remove \"{}\", give its whole name.",
                skill.name
            ),
        ));
    }
    let agents = agents_by_skill()?.remove(&skill.id).unwrap_or_default();
    let plan = format!(
        "{} is removed from the library and from these agents: {}. A copy is kept in Backups.\n",
        one_line(&skill.name, 80),
        or_none(&agents)
    );
    let details = json!({
        "dryRun": request.dry_run,
        "skill": skill_json(skill, &agents),
        "backupPath": null,
    });
    if request.dry_run {
        return Ok(Output {
            text: format!("{plan}Nothing was changed."),
            data: details,
        });
    }
    let missing = request.missing(&["--yes"]);
    if !missing.is_empty() {
        return Err(needs_approval(&missing, plan, details));
    }

    wait_for_library()?;
    let path = Path::new(&skill.path);
    let relative = path
        .strip_prefix(&library.root)
        .map_err(|error| error.to_string())?;
    let backup =
        library
            .storage
            .join("Backups")
            .join(format!("{}-{}", folder_name(skill), stamp()));
    let _guard = lock_library();
    // The same layout as a library backup, so "Restore from backup folder" can bring the
    // skill back to its place.
    let result = copy_directory(path, &backup.join(relative))
        .and_then(|()| {
            let folder = relative.to_string_lossy().to_string();
            let categories = json!(HashMap::from([(folder, &skill.category)]));
            fs::write(backup.join("uasm-metadata.json"), categories.to_string())
                .map_err(|error| error.to_string())
        })
        .and_then(|()| remove_skill_locked(skill.path.clone()));
    if let Err(error) = result {
        if path.join("SKILL.md").is_file() {
            let _ = fs::remove_dir_all(&backup);
        }
        return Err(error.into());
    }
    Ok(Output {
        text: format!(
            "Removed {}. A copy is in {}",
            one_line(&skill.name, 80),
            backup.display()
        ),
        data: json!({
            "dryRun": false,
            "skill": skill_json(skill, &[]),
            "backupPath": backup.to_string_lossy(),
        }),
    })
}

fn preset_skills(library: &Library, preset: &Preset) -> Vec<String> {
    library
        .skills
        .iter()
        .filter(|skill| preset.skill_ids.contains(&skill.id))
        .map(|skill| skill.name.clone())
        .collect()
}

fn list_presets() -> Result<Output, Failure> {
    let library = open_library()?;
    let mut text = String::new();
    let mut presets = Vec::new();
    for preset in get_presets()? {
        let skills = preset_skills(&library, &preset);
        text.push_str(&format!(
            "{}: {}\n",
            preset.name,
            one_line(&or_none(&skills), 500)
        ));
        presets.push(json!({ "id": preset.id, "name": preset.name, "skills": skills }));
    }
    if presets.is_empty() {
        text.push_str("No presets yet. Create one in UASM, under Presets.");
    }
    Ok(Output {
        text,
        data: json!({ "presets": presets }),
    })
}

fn switch_preset(name: &str, enabled: bool, request: &Request) -> Result<Output, Failure> {
    let library = open_library()?;
    let presets = get_presets()?;
    let preset = pick("preset", name, &presets, |preset| {
        (preset.id.to_string(), vec![preset.name.clone()])
    })?;
    let agents = chosen_agents(request)?;
    let skills = preset_skills(&library, preset);
    let (names, ids) = names_and_ids(&agents);
    if !request.dry_run {
        wait_for_library()?;
        let mode = if enabled { "add" } else { "remove" };
        apply_preset(preset.id, ids.clone(), mode.into())?;
    }
    Ok(Output {
        text: format!(
            "{} {} {} for {names}: {}",
            preset.name,
            if request.dry_run { "would be" } else { "is" },
            if enabled { "on" } else { "off" },
            one_line(&or_none(&skills), 500)
        ),
        data: json!({
            "dryRun": request.dry_run,
            "preset": preset.name,
            "enabled": enabled,
            "skills": skills,
            "agents": ids,
        }),
    })
}

/// The skill that teaches agents to use this tool. `{{CLI}}` is the path of the program.
const CLI_SKILL: &str = include_str!("../resources/manage-skills/SKILL.md");
const CLI_SKILL_FOLDER: &str = "manage-skills";
/// A frontmatter line that tells UASM's skill from a user's skill with the same name.
const CLI_SKILL_MARK: &str = "managed-by: uasm";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CliStatus {
    pub(crate) path: String,
    /// A development build has no command-line tool next to it until it is built.
    pub(crate) exists: bool,
    /// The companion skill: "missing", "current", "outdated", "other" when the user has a
    /// different skill with this name, or "unavailable" without a library.
    pub(crate) skill: String,
}

fn cli_program() -> Result<PathBuf, String> {
    let app = std::env::current_exe().map_err(|error| error.to_string())?;
    let app = PathBuf::from(plain_path(&app.to_string_lossy()));
    Ok(app.with_file_name(if cfg!(windows) {
        "uasm-cli.exe"
    } else {
        "uasm-cli"
    }))
}

fn cli_skill_text(program: &Path) -> String {
    let path = program.to_string_lossy().to_string();
    // Forward slashes work in every Windows shell, also where a backslash is special.
    let path = if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path
    };
    CLI_SKILL.replace("{{CLI}}", &path)
}

/// The library folder named like the companion skill, if there is one.
fn cli_skill_folder(root: &Path) -> Option<PathBuf> {
    scan_directory(root)
        .into_iter()
        .map(|skill| PathBuf::from(skill.path))
        .find(|path| folder_key(path) == CLI_SKILL_FOLDER)
}

pub(crate) fn cli_status(program: &Path) -> Result<CliStatus, String> {
    let skill = match storage_path()? {
        None => "unavailable",
        Some(storage) => match cli_skill_folder(&skills_root(&storage)) {
            None => "missing",
            Some(folder) => {
                let bytes = fs::read(folder.join("SKILL.md")).unwrap_or_default();
                let text = String::from_utf8_lossy(&bytes);
                let (frontmatter, _) = split_frontmatter(&text);
                if text == cli_skill_text(program) {
                    "current"
                } else if frontmatter.iter().any(|line| line.trim() == CLI_SKILL_MARK) {
                    "outdated"
                } else {
                    "other"
                }
            }
        },
    };
    Ok(CliStatus {
        path: program.to_string_lossy().to_string(),
        exists: program.is_file(),
        skill: skill.into(),
    })
}

/// Adds the companion skill to the library, or brings an older one up to date.
pub(crate) fn write_cli_skill(program: &Path) -> Result<CliStatus, String> {
    let _guard = lock_library();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let status = cli_status(program)?;
    if status.skill == "current" {
        return Ok(status);
    }
    if status.skill == "other" {
        return Err(format!(
            "You already have a different skill named \"{CLI_SKILL_FOLDER}\"; UASM left it unchanged"
        ));
    }
    let root = skills_root(&storage);
    let existing = cli_skill_folder(&root);
    let destination = existing
        .clone()
        .unwrap_or_else(|| root.join(CLI_SKILL_FOLDER));
    if existing.is_none() && fs::symlink_metadata(&destination).is_ok() {
        return Err(format!(
            "A folder named \"{CLI_SKILL_FOLDER}\" is already in the library; rename it first"
        ));
    }
    let name = format!("{CLI_SKILL_FOLDER}-{}", stamp());
    let staging = storage.join("Cache").join(&name);
    let staged = staging.join(CLI_SKILL_FOLDER);
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(&staged)?;
        fs::write(staged.join("SKILL.md"), cli_skill_text(program))?;
        if existing.is_none() {
            return fs::rename(&staged, &destination);
        }
        // The user can have added something to the older version.
        let backup = storage.join("Backups").join(&name);
        fs::create_dir_all(&backup)?;
        let kept = backup.join(CLI_SKILL_FOLDER);
        fs::rename(&destination, &kept)?;
        fs::rename(&staged, &destination).inspect_err(|_| {
            let _ = fs::rename(&kept, &destination);
        })
    })();
    let _ = fs::remove_dir_all(&staging);
    result.map_err(|error| format!("Could not add the skill to the library: {error}"))?;
    persist_security_report(&inspect_skill_path(&destination)?)?;
    record_activity("install", &format!("Installed {CLI_SKILL_FOLDER}"));
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    cli_status(program)
}

#[tauri::command(async)]
pub(crate) fn get_cli_status() -> Result<CliStatus, String> {
    cli_status(&cli_program()?)
}

#[tauri::command(async)]
pub(crate) fn install_cli_skill() -> Result<CliStatus, String> {
    let program = cli_program()?;
    if !program.is_file() {
        return Err("The command-line tool is missing from this copy of UASM".into());
    }
    write_cli_skill(&program)
}
