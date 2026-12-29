//! Backing up the library to the user's own Git repository, and keeping several computers
//! in step through it.
//!
//! The installed `git` program does the work, and signs in the way the user set it up. Its
//! folder is `git-backup` next to UASM's settings, never in the library, whose watcher
//! would see every synchronization as a change. It has no checked-out files: versions are
//! stored from the library and written back by this module, so nothing a repository
//! contains (links, hooks, filters, unusual names) can act on this computer.
//!
//! Skills are merged as a whole, by comparing the library, the backup, and the last version
//! that both had (the base). A skill that has to wait for the user keeps its own older base
//! in `git_backup_items`, so the next synchronization reaches the same question again.

use super::activity::skill_tags;
use super::presets::{GROUPS, Kind, PRESETS};
use super::updates::Origin;
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    process::{Child, Command, Stdio},
    sync::{
        Arc, LazyLock, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub(crate) const TABLES: &str = "CREATE TABLE IF NOT EXISTS git_backup_items (
        skill TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        base TEXT NOT NULL,
        local TEXT NOT NULL,
        remote TEXT NOT NULL,
        detail TEXT NOT NULL,
        report TEXT NOT NULL,
        fingerprints TEXT NOT NULL
     );
     CREATE TABLE IF NOT EXISTS git_backup_approvals (
        skill TEXT NOT NULL,
        kind TEXT NOT NULL,
        value TEXT NOT NULL,
        PRIMARY KEY(skill, kind, value)
     );";

const URL: &str = "git_backup_url";
const BRANCH: &str = "git_backup_branch";
/// The last commit of the backup that this library was merged with.
const BASE: &str = "git_backup_base";
const LIBRARY: &str = "git_backup_library";
const AUTOMATIC: &str = "git_backup_automatic";
const LAST_SYNC: &str = "git_backup_last_sync";
const LAST_ERROR: &str = "git_backup_last_error";

const REMOTE_REF: &str = "refs/uasm/remote";
const MANIFEST: &str = "uasm.json";
const FORMAT: &str = "uasm-library";
const FORMAT_VERSION: u32 = 1;

const MAX_SKILL_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SKILL_FILES: usize = 2_000;
const MAX_MANIFEST_BYTES: u64 = 5 * 1024 * 1024;
/// More than any answer needs; a harmful repository could otherwise fill the memory.
const MAX_ANSWER_BYTES: u64 = 256 * 1024 * 1024;
const HISTORY_LENGTH: usize = 30;

const LOCAL_TIMEOUT: Duration = Duration::from_secs(120);
const NETWORK_TIMEOUT: Duration = Duration::from_secs(300);
/// The user may have to sign in through Git's own window first.
const INTERACTIVE_TIMEOUT: Duration = Duration::from_secs(600);

const FIRST_SYNC_AFTER: Duration = Duration::from_secs(180);
const SYNC_EVERY: Duration = Duration::from_secs(900);

const GIT_MISSING: &str =
    "Git was not found on this computer. Install it from https://git-scm.com, then try again.";
const NOT_A_BACKUP: &str = "This repository already has other contents and is not a UASM backup. Create a new, empty, private repository without a README file and use its address.";

/// Git variables of the user that say how to connect. All others are removed, because they
/// could point Git at another repository.
const KEPT_VARIABLES: [&str; 12] = [
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_SSH_VARIANT",
    "GIT_SSL_CAINFO",
    "GIT_SSL_CAPATH",
    "GIT_SSL_CERT",
    "GIT_SSL_KEY",
    "GIT_PROXY_COMMAND",
    "GIT_ASKPASS",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
];

// ---------------------------------------------------------------------------------------
// What the window gets
// ---------------------------------------------------------------------------------------

/// A skill that was left out of the synchronization, or needs a decision.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupItem {
    /// The skill's folder in the library, with forward slashes.
    pub(crate) skill: String,
    /// "conflict", "risk" (not brought in), "secret" (not uploaded), or "skipped".
    pub(crate) kind: String,
    pub(crate) detail: String,
    pub(crate) missing_here: bool,
    pub(crate) missing_there: bool,
    /// Inspection of the version in the backup.
    pub(crate) security_report: Option<SecurityReport>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupStatus {
    pub(crate) git_available: bool,
    pub(crate) url: Option<String>,
    pub(crate) automatic: bool,
    /// Seconds since 1970.
    pub(crate) last_sync: Option<i64>,
    pub(crate) last_error: Option<String>,
    /// Skills that differ from the last synchronized version and wait for no decision.
    pub(crate) pending_changes: usize,
    pub(crate) items: Vec<GitBackupItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupChange {
    pub(crate) skill: String,
    /// "added", "changed", or "removed".
    pub(crate) change: String,
    pub(crate) risk_level: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupResult {
    pub(crate) uploaded: Vec<GitBackupChange>,
    pub(crate) received: Vec<GitBackupChange>,
    /// Categories, tags, sources or presets were uploaded or received.
    pub(crate) details_uploaded: bool,
    pub(crate) details_received: bool,
    /// Where replaced and deleted versions are kept.
    pub(crate) backup_path: Option<String>,
    pub(crate) status: GitBackupStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupEntry {
    pub(crate) commit: String,
    /// Seconds since 1970.
    pub(crate) date: i64,
    pub(crate) message: String,
    pub(crate) changes: Vec<GitBackupChange>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitBackupVersionSkill {
    pub(crate) skill: String,
    /// Compared with the library: "same", "different", or "missing".
    pub(crate) status: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitRestoreResult {
    pub(crate) restored: Vec<String>,
    /// Not restored, because the version is rated high risk and was not approved.
    pub(crate) high_risk: Vec<String>,
    /// Not restored for another reason, given with each skill.
    pub(crate) skipped: Vec<String>,
    pub(crate) backup_path: Option<String>,
}

// ---------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------

fn sql_error(error: rusqlite::Error) -> String {
    error.to_string()
}

fn io_error(error: std::io::Error) -> String {
    error.to_string()
}

/// A number that no other call gets, for folder names.
fn stamp() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!("{nanos}-{}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn now_in_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |row| {
        row.get::<_, Option<String>>(0)
    })
    .optional()
    .map(Option::flatten)
    .map_err(sql_error)
}

fn save_setting(conn: &Connection, key: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        Some(value) => conn.execute(
            "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)",
            params![key, value],
        ),
        None => conn.execute("DELETE FROM settings WHERE key=?1", [key]),
    }
    .map(|_| ())
    .map_err(sql_error)
}

struct BackupConnection {
    url: String,
    branch: Option<String>,
    base: Option<String>,
    library: Option<String>,
}

fn backup_connection(conn: &Connection) -> Result<Option<BackupConnection>, String> {
    let Some(url) = setting(conn, URL)? else {
        return Ok(None);
    };
    Ok(Some(BackupConnection {
        url,
        branch: setting(conn, BRANCH)?,
        base: setting(conn, BASE)?,
        library: setting(conn, LIBRARY)?,
    }))
}

/// Removes everything UASM keeps about the backup on this computer. The library and the
/// repository are not touched.
fn forget_connection() -> Result<(), String> {
    let conn = db()?;
    conn.execute_batch(
        "DELETE FROM settings WHERE substr(key, 1, 11)='git_backup_';
         DELETE FROM git_backup_items;
         DELETE FROM git_backup_approvals;",
    )
    .map_err(sql_error)?;
    hash_cache().clear();
    let directory = backup_directory()?;
    if directory.exists() {
        fs::remove_dir_all(&directory).map_err(|error| {
            format!(
                "UASM's working copy of the backup could not be deleted at {}: {error}",
                directory.display()
            )
        })?;
    }
    Ok(())
}

/// A skill that waits, with the versions that the decision is about. Empty versions mean
/// that the skill does not exist there.
#[derive(Clone)]
struct Held {
    name: String,
    /// A kind of `GitBackupItem`, "pending" (tried again next time), or "resolved".
    kind: String,
    base: String,
    local: String,
    remote: String,
    detail: String,
    report: Option<SecurityReport>,
    /// The possible secrets that the user is asked about.
    fingerprints: Vec<String>,
}

fn held_items(conn: &Connection) -> Result<BTreeMap<String, Held>, String> {
    let mut statement = conn
        .prepare(
            "SELECT skill, name, kind, base, local, remote, detail, report, fingerprints
             FROM git_backup_items",
        )
        .map_err(sql_error)?;
    statement
        .query_map([], |row| {
            let report: String = row.get(7)?;
            let fingerprints: String = row.get(8)?;
            Ok((
                row.get(0)?,
                Held {
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    base: row.get(3)?,
                    local: row.get(4)?,
                    remote: row.get(5)?,
                    detail: row.get(6)?,
                    report: serde_json::from_str(&report).ok(),
                    fingerprints: serde_json::from_str(&fingerprints).unwrap_or_default(),
                },
            ))
        })
        .map_err(sql_error)?
        .collect::<Result<_, _>>()
        .map_err(sql_error)
}

fn save_held_item(conn: &Connection, key: &str, item: &Held) -> Result<(), String> {
    let report = match &item.report {
        Some(report) => serde_json::to_string(report).map_err(|error| error.to_string())?,
        None => String::new(),
    };
    let fingerprints =
        serde_json::to_string(&item.fingerprints).map_err(|error| error.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO git_backup_items
            (skill, name, kind, base, local, remote, detail, report, fingerprints)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            key,
            item.name,
            item.kind,
            item.base,
            item.local,
            item.remote,
            item.detail,
            report,
            fingerprints
        ],
    )
    .map(|_| ())
    .map_err(sql_error)
}

/// What the user approved: skill, kind, and the exact version or secret.
fn approvals(conn: &Connection) -> Result<HashSet<(String, String, String)>, String> {
    let mut statement = conn
        .prepare("SELECT skill, kind, value FROM git_backup_approvals")
        .map_err(sql_error)?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(sql_error)?
        .collect::<Result<_, _>>()
        .map_err(sql_error)
}

fn approve(conn: &Connection, key: &str, kind: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO git_backup_approvals(skill, kind, value) VALUES (?1, ?2, ?3)",
        params![key, kind, value],
    )
    .map(|_| ())
    .map_err(sql_error)
}

/// Held during a synchronization or restore. Always taken before the library lock.
fn lock_backup() -> MutexGuard<'static, ()> {
    static BACKUP: Mutex<()> = Mutex::new(());
    BACKUP.lock().unwrap_or_else(|error| error.into_inner())
}

// ---------------------------------------------------------------------------------------
// Running Git
// ---------------------------------------------------------------------------------------

/// Accepts HTTPS and SSH addresses without a password or token in them.
pub(crate) fn check_repository_url(url: &str) -> Result<String, String> {
    const INVALID: &str = "Enter the address of your repository, such as https://github.com/name/library.git or git@github.com:name/library.git";
    const SECRET: &str = "Remove the user name, password or token from the address. Git signs in with its own credential manager or your SSH key.";
    let url = url.trim();
    let plain = |text: &str, more: &str| {
        !text.is_empty()
            && !text.starts_with('-')
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    if url.is_empty()
        || url.len() > 500
        || url.starts_with('-')
        || url.contains(['?', '#', '\\', '"', '\'', '`', '<', '>', '|'])
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(INVALID.into());
    }
    if url.contains("://") {
        let parsed = reqwest::Url::parse(url).map_err(|_| INVALID.to_string())?;
        let user = parsed.username();
        match parsed.scheme() {
            "https" if !user.is_empty() || parsed.password().is_some() => return Err(SECRET.into()),
            "https" => {}
            "ssh" if parsed.password().is_some() => return Err(SECRET.into()),
            "ssh" if user.is_empty() || plain(user, "._-") => {}
            "ssh" => return Err(INVALID.into()),
            _ => return Err("Use an address that starts with https:// or an SSH address".into()),
        }
        if !plain(parsed.host_str().unwrap_or_default(), ".-_[]:") || parsed.path().len() < 2 {
            return Err(INVALID.into());
        }
        return Ok(url.to_string());
    }
    // The short SSH form, user@host:path. A single letter would be a Windows drive.
    let (login, path) = url.split_once(':').ok_or_else(|| INVALID.to_string())?;
    let (user, host) = login.split_once('@').unwrap_or(("git", login));
    if path.contains('@') {
        return Err(SECRET.into());
    }
    if !plain(user, "._-")
        || host.len() < 2
        || !plain(host, ".-_")
        || path.is_empty()
        || path.starts_with(['-', ':'])
    {
        return Err(INVALID.into());
    }
    Ok(url.to_string())
}

fn backup_directory() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("git-backup"))
}

/// Finds Git also when it was installed after UASM started, or is not in an app's path.
fn git_program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let usual: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .flat_map(|folder| {
                [
                    folder.join("Git").join("cmd"),
                    folder.join("Programs").join("Git").join("cmd"),
                ]
            })
            .collect()
    } else {
        ["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"]
            .iter()
            .map(PathBuf::from)
            .collect()
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(usual)
        .map(|folder| folder.join(name))
        .find(|program| program.is_absolute() && program.is_file())
}

struct GitOutput {
    success: bool,
    stdout: Vec<u8>,
    stderr: String,
}

/// Reads on its own thread, so Git never waits for a full pipe.
fn read_stream(
    mut stream: impl Read + Send + 'static,
    too_much: Arc<AtomicBool>,
) -> mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 64 * 1024];
        while let Ok(read) = stream.read(&mut buffer) {
            if read == 0 {
                break;
            }
            if (bytes.len() + read) as u64 > MAX_ANSWER_BYTES {
                too_much.store(true, Ordering::Relaxed);
                break;
            }
            bytes.extend_from_slice(&buffer[..read]);
        }
        let _ = sender.send(bytes);
    });
    receiver
}

/// Stops Git together with the programs it started, such as its download helper.
fn stop_with_children(child: &mut Child) {
    let id = child.id().to_string();
    #[cfg(windows)]
    let mut stop = {
        let mut stop = Command::new("taskkill");
        stop.args(["/T", "/F", "/PID", &id]);
        stop
    };
    #[cfg(not(windows))]
    let mut stop = {
        // Git runs in its own process group, whose number is that of Git.
        let mut stop = Command::new("kill");
        stop.args(["-KILL", "--", &format!("-{id}")]);
        stop
    };
    without_window(&mut stop);
    let _ = stop
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Keeps a console window from flashing up on Windows.
fn without_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
}

fn execute(mut command: Command, input: Vec<u8>, timeout: Duration) -> Result<GitOutput, String> {
    without_window(&mut command);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Git could not be started: {error}"))?;
    let too_much = Arc::new(AtomicBool::new(false));
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        stop_with_children(&mut child);
        return Err("Git could not be started".into());
    };
    std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let stdout = read_stream(stdout, too_much.clone());
    let stderr = read_stream(stderr, too_much.clone());
    let started = Instant::now();
    let mut pause = Duration::from_millis(1);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io_error)? {
            break status;
        }
        let problem = if too_much.load(Ordering::Relaxed) {
            Some("The repository contains more than UASM can read")
        } else if started.elapsed() > timeout {
            Some(
                "Git did not finish in time. Check your internet connection and that Git can sign in to this repository, then try again.",
            )
        } else {
            None
        };
        if let Some(problem) = problem {
            stop_with_children(&mut child);
            return Err(problem.into());
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    };
    let answer = stdout
        .recv_timeout(Duration::from_secs(30))
        .map_err(|_| "Git's answer could not be read".to_string())?;
    if too_much.load(Ordering::Relaxed) {
        return Err("The repository contains more than UASM can read".into());
    }
    // A sign-in helper that stays running can keep this stream open.
    let messages = stderr
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_default();
    Ok(GitOutput {
        success: status.success(),
        stdout: answer,
        stderr: String::from_utf8_lossy(&messages).to_string(),
    })
}

/// Addresses in Git's messages can come from the user's Git settings, with a password.
fn without_credentials(text: &str) -> String {
    let mut parts = text.split("://");
    let mut clean = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part
            .find(|c: char| c == '/' || c == '\'' || c.is_whitespace())
            .unwrap_or(part.len());
        let start = part[..end].rfind('@').map_or(0, |at| at + 1);
        clean.push_str("://");
        clean.push_str(&part[start..]);
    }
    clean
}

/// Turns Git's messages into a sentence that says what to do.
fn explain(messages: &str) -> String {
    let text = messages.to_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| text.contains(part));
    if has(&["host key verification failed"]) {
        return "This computer does not know the repository's server yet. Connect to it once with SSH in a terminal, check and accept its key, then try again.".into();
    }
    if has(&[
        "could not read username",
        "could not read password",
        "authentication failed",
        "terminal prompts disabled",
        "permission denied (",
        "permission to ",
        "returned error: 401",
        "returned error: 403",
        "write access",
        "access denied",
    ]) {
        return "Git could not sign in to this repository, or your account may not change it. Sign in with Git's credential manager or your SSH key, then try again. UASM never asks for a password or token.".into();
    }
    if has(&[
        "repository not found",
        "does not appear to be a git repository",
        "returned error: 404",
    ]) || (has(&["fatal: repository"]) && has(&["not found", "does not exist"]))
    {
        return "The repository was not found. Check the address, and that your Git sign-in may open it.".into();
    }
    if has(&[
        "could not resolve",
        "unable to access",
        "connection refused",
        "connection reset",
        "connection timed out",
        "network is unreachable",
        "operation timed out",
    ]) {
        return "The repository could not be reached. Check your internet connection and the address.".into();
    }
    let message = messages
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or_else(|| {
            messages
                .lines()
                .map(str::trim)
                .rfind(|line| !line.is_empty())
        })
        .unwrap_or("no reason was given");
    let message = without_credentials(message);
    format!(
        "Git reported a problem: {}",
        message.chars().take(300).collect::<String>()
    )
}

fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn first_line(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

struct Git {
    program: PathBuf,
    directory: PathBuf,
    /// Started by the user, who can answer Git's own sign-in window.
    interactive: bool,
}

impl Git {
    /// Prepares UASM's own Git folder. If it was deleted, it is filled again from the
    /// repository.
    fn open(interactive: bool) -> Result<Self, String> {
        let git = Self {
            program: git_program().ok_or_else(|| GIT_MISSING.to_string())?,
            directory: backup_directory()?,
            interactive,
        };
        if !git.directory.join("HEAD").is_file() {
            hash_cache().clear();
            fs::create_dir_all(&git.directory).map_err(io_error)?;
            let mut command = git.plain_command();
            command
                .args(["init", "--bare", "--quiet", "--template=", "--"])
                .arg(&git.directory);
            finish(command, Vec::new())?;
        }
        fs::create_dir_all(git.empty_hooks()).map_err(io_error)?;
        Ok(git)
    }

    fn empty_hooks(&self) -> PathBuf {
        self.directory.join("uasm-no-hooks")
    }

    fn plain_command(&self) -> Command {
        let mut command = Command::new(&self.program);
        for (name, _) in std::env::vars_os() {
            let upper = name.to_string_lossy().to_uppercase();
            if upper.starts_with("GIT_") && !KEPT_VARIABLES.contains(&upper.as_str()) {
                command.env_remove(&name);
            }
        }
        // The tests use a repository in a local folder.
        let protocols = if cfg!(test) {
            "https:ssh:file"
        } else {
            "https:ssh"
        };
        command
            .current_dir(self.directory.parent().unwrap_or(&self.directory))
            .env("GIT_ALLOW_PROTOCOL", protocols)
            .env("GIT_TERMINAL_PROMPT", "0")
            // The messages are searched for known phrases.
            .env("LC_ALL", "C")
            .env("LANGUAGE", "")
            .env("GIT_AUTHOR_NAME", "UASM")
            .env("GIT_AUTHOR_EMAIL", "uasm@localhost")
            .env("GIT_COMMITTER_NAME", "UASM")
            .env("GIT_COMMITTER_EMAIL", "uasm@localhost");
        if !self.interactive {
            // No sign-in window may open while the user does something else.
            command
                .env("GCM_INTERACTIVE", "never")
                .env("GIT_ASKPASS", "")
                .env("SSH_ASKPASS_REQUIRE", "never");
        }
        let mut hooks = OsString::from("core.hooksPath=");
        hooks.push(self.empty_hooks());
        command.arg("-c").arg(hooks);
        for option in [
            "core.symlinks=false",
            "core.autocrlf=false",
            "core.safecrlf=false",
            "core.fsmonitor=false",
            "core.longpaths=true",
            "fetch.fsckObjects=true",
            "submodule.recurse=false",
            "push.gpgSign=false",
            "push.followTags=false",
            "log.showSignature=false",
            "i18n.commitEncoding=utf-8",
            "i18n.logOutputEncoding=utf-8",
            "gc.auto=0",
            "maintenance.auto=false",
        ] {
            command.args(["-c", option]);
        }
        command
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = self.plain_command();
        command.env("GIT_DIR", &self.directory).args(arguments);
        command
    }

    /// Runs a command that works on this computer only.
    fn run(&self, arguments: &[&str]) -> Result<Vec<u8>, String> {
        finish(self.command(arguments), Vec::new())
    }

    fn succeeds(&self, arguments: &[&str]) -> Result<bool, String> {
        execute(self.command(arguments), Vec::new(), LOCAL_TIMEOUT).map(|output| output.success)
    }

    fn network(&self, arguments: &[&str]) -> Result<GitOutput, String> {
        let mut command = self.plain_command();
        command.env("GIT_DIR", &self.directory);
        let own_ssh = ["GIT_SSH", "GIT_SSH_COMMAND"]
            .iter()
            .any(|name| std::env::var_os(name).is_some())
            || self.succeeds(&["config", "--get", "core.sshCommand"])?;
        if !own_ssh {
            // SSH would otherwise wait for an answer in a terminal nobody sees.
            command.args(["-c", "core.sshCommand=ssh -o BatchMode=yes"]);
        }
        command.args(arguments);
        let timeout = if self.interactive {
            INTERACTIVE_TIMEOUT
        } else {
            NETWORK_TIMEOUT
        };
        execute(command, Vec::new(), timeout)
    }

    fn resolve(&self, reference: &str) -> Result<Option<String>, String> {
        let wanted = format!("{reference}^{{commit}}");
        let output = execute(
            self.command(&["rev-parse", "--verify", "--quiet", &wanted]),
            Vec::new(),
            LOCAL_TIMEOUT,
        )?;
        Ok(Some(first_line(&output.stdout)).filter(|id| output.success && is_object_id(id)))
    }

    fn is_ancestor(&self, older: &str, newer: &str) -> bool {
        is_object_id(older)
            && self
                .succeeds(&["merge-base", "--is-ancestor", older, newer])
                .unwrap_or(false)
    }

    /// Downloads the newest version if it is not here yet. Returns the branch that holds
    /// the backup and its newest commit, which is `None` for an empty repository.
    fn download(
        &self,
        url: &str,
        saved_branch: Option<&str>,
    ) -> Result<(String, Option<String>), String> {
        let output = self.network(&["ls-remote", "--symref", "--", url, "HEAD", "refs/heads/*"])?;
        if !output.success {
            return Err(explain(&output.stderr));
        }
        let answer = String::from_utf8_lossy(&output.stdout).to_string();
        let mut default_branch = None;
        let mut branches = BTreeMap::new();
        for line in answer.lines() {
            let Some((value, name)) = line.split_once('\t') else {
                continue;
            };
            if let Some(target) = value.strip_prefix("ref: ") {
                if name == "HEAD" {
                    default_branch = target.strip_prefix("refs/heads/");
                }
            } else if let Some(branch) = name.strip_prefix("refs/heads/") {
                if is_object_id(value) {
                    branches.insert(branch, value);
                }
            }
        }
        let branch = [saved_branch, default_branch, Some("main"), Some("master")]
            .into_iter()
            .flatten()
            .find(|branch| branches.contains_key(branch));
        let Some(branch) = branch else {
            if !branches.is_empty() {
                return Err(NOT_A_BACKUP.into());
            }
            let branch = saved_branch.or(default_branch).unwrap_or("main");
            return Ok((branch.to_string(), None));
        };
        if self.resolve(REMOTE_REF)?.as_deref() != branches.get(branch).copied() {
            let refspec = format!("+refs/heads/{branch}:{REMOTE_REF}");
            let output = self.network(&[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--",
                url,
                &refspec,
            ])?;
            if !output.success {
                return Err(explain(&output.stderr));
            }
        }
        let head = self
            .resolve(REMOTE_REF)?
            .ok_or_else(|| "The backup could not be downloaded".to_string())?;
        Ok((branch.to_string(), Some(head)))
    }

    /// Uploads a commit. Returns false when another computer was faster; its changes must
    /// be merged first, never overwritten.
    fn upload(&self, url: &str, branch: &str, commit: &str) -> Result<bool, String> {
        let refspec = format!("{commit}:refs/heads/{branch}");
        let output = self.network(&["push", "--porcelain", "--", url, &refspec])?;
        if output.success {
            return Ok(true);
        }
        let answer = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            output.stderr
        );
        if answer.contains("[rejected]") || answer.contains("cannot lock ref") {
            return Ok(false);
        }
        if answer.contains("[remote rejected]") {
            return Err("The repository's server refused the backup. Check that the branch is not protected and that no file is too large for the server.".into());
        }
        Err(explain(&output.stderr))
    }

    fn read_snapshot(&self, commit: &str) -> Result<Snapshot, String> {
        parse_tree(&self.run(&["ls-tree", "-r", "-t", "-z", "-l", "--full-tree", commit])?)
    }

    /// Stores files without any conversion, and returns their IDs.
    fn store_files(&self, paths: &[PathBuf]) -> Result<Vec<String>, String> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = String::new();
        for path in paths {
            let path = path
                .to_str()
                .ok_or_else(|| "The library folder has a name that Git cannot use".to_string())?;
            input.push_str(&plain_path(path));
            input.push('\n');
        }
        let output = finish(
            self.command(&["hash-object", "-w", "--no-filters", "--stdin-paths"]),
            input.into_bytes(),
        )
        .map_err(|error| {
            format!("A skill changed while it was being read; try again. ({error})")
        })?;
        let ids = String::from_utf8_lossy(&output)
            .lines()
            .map(|line| line.trim().to_string())
            .collect::<Vec<_>>();
        if ids.len() != paths.len() || !ids.iter().all(|id| is_object_id(id)) {
            return Err("Git could not store the skills".into());
        }
        Ok(ids)
    }

    fn store_bytes(&self, bytes: Vec<u8>) -> Result<String, String> {
        finish(self.command(&["hash-object", "-w", "--stdin"]), bytes)
            .map(|output| first_line(&output))
    }

    /// Reads the contents of files, in the same order.
    fn read_files(&self, files: &[&FileEntry]) -> Result<Vec<Vec<u8>>, String> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let unreadable = || "A file of the backup could not be read".to_string();
        let input = files
            .iter()
            .map(|file| format!("{}\n", file.id))
            .collect::<String>();
        let output = finish(self.command(&["cat-file", "--batch"]), input.into_bytes())?;
        let mut rest = output.as_slice();
        let mut contents = Vec::with_capacity(files.len());
        for _ in files {
            // "<id> blob <size>", the contents, and a line break.
            let end = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .ok_or_else(unreadable)?;
            let header = String::from_utf8_lossy(&rest[..end]).to_string();
            let size = match header.split(' ').collect::<Vec<_>>()[..] {
                [_, "blob", size] => size.parse::<usize>().map_err(|_| unreadable())?,
                _ => return Err(unreadable()),
            };
            rest = &rest[end + 1..];
            if rest.len() < size + 1 {
                return Err(unreadable());
            }
            contents.push(rest[..size].to_vec());
            rest = &rest[size + 1..];
        }
        Ok(contents)
    }

    /// Writes a checked skill version to a new folder.
    fn write_skill(&self, version: &SkillVersion, folder: &Path) -> Result<(), String> {
        let files = version.files.iter().collect::<Vec<_>>();
        fs::create_dir_all(folder).map_err(io_error)?;
        for (file, bytes) in files.iter().zip(self.read_files(&files)?) {
            let path = join_name(folder, &file.path);
            fs::create_dir_all(path.parent().unwrap_or(folder)).map_err(io_error)?;
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(io_error)?;
            output.write_all(&bytes).map_err(io_error)?;
            #[cfg(unix)]
            if file.mode == EXECUTABLE {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).map_err(io_error)?;
            }
        }
        Ok(())
    }

    /// Stores a folder tree made of the given files.
    fn store_tree(&self, entries: &[FileEntry]) -> Result<String, String> {
        let index = self.directory.join(format!("uasm-index-{}", stamp()));
        let input = entries
            .iter()
            .map(|entry| format!("{} {}\t{}\0", entry.mode, entry.id, entry.path))
            .collect::<String>();
        let mut fill = self.command(&["update-index", "-z", "--index-info"]);
        fill.env("GIT_INDEX_FILE", &index);
        let mut write = self.command(&["write-tree"]);
        write.env("GIT_INDEX_FILE", &index);
        let tree = finish(fill, input.into_bytes()).and_then(|_| finish(write, Vec::new()));
        let _ = fs::remove_file(&index);
        let tree = first_line(&tree?);
        if !is_object_id(&tree) {
            return Err("Git could not store the skills".into());
        }
        Ok(tree)
    }

    fn store_commit(
        &self,
        tree: &str,
        parent: Option<&str>,
        message: String,
    ) -> Result<String, String> {
        let mut arguments = vec!["commit-tree", tree];
        if let Some(parent) = parent {
            arguments.extend(["-p", parent]);
        }
        arguments.extend(["-F", "-"]);
        let commit = finish(self.command(&arguments), message.into_bytes())
            .map(|output| first_line(&output))?;
        if !is_object_id(&commit) {
            return Err("Git could not store the backup".into());
        }
        Ok(commit)
    }

    /// Reads the categories, tags, sources and presets of a version. `None` when this is
    /// not a UASM backup.
    fn read_manifest(&self, snapshot: &Snapshot) -> Result<Option<Manifest>, String> {
        let Some(entry) = &snapshot.manifest else {
            return Ok(None);
        };
        if entry.size > MAX_MANIFEST_BYTES || !is_plain_file(&entry.mode) {
            return Ok(None);
        }
        let bytes = self.read_files(&[entry])?.pop().unwrap_or_default();
        Manifest::parse(&bytes)
    }

    /// Looks for likely secrets in the files of a skill that are not in the backup yet.
    fn find_secrets(
        &self,
        version: &SkillVersion,
        uploaded: Option<&SkillVersion>,
    ) -> Result<Vec<Secret>, String> {
        let known = uploaded
            .iter()
            .flat_map(|version| &version.files)
            .map(|file| file.id.as_str())
            .collect::<HashSet<_>>();
        let files = version
            .files
            .iter()
            .filter(|file| !known.contains(file.id.as_str()))
            .collect::<Vec<_>>();
        let contents = self.read_files(&files)?;
        Ok(files
            .iter()
            .zip(contents)
            .flat_map(|(file, bytes)| secrets_in(&file.path, &bytes))
            .collect())
    }

    /// Packs the stored versions now and then. Files that no backup uses can be deleted by
    /// this, so remembered IDs are forgotten.
    fn tidy(&self) {
        let mut command = self.plain_command();
        command.env("GIT_DIR", &self.directory).args([
            "-c",
            "gc.auto=3000",
            "-c",
            "gc.autoDetach=false",
            "gc",
            "--auto",
            "--quiet",
        ]);
        let _ = execute(command, Vec::new(), INTERACTIVE_TIMEOUT);
        hash_cache().clear();
    }
}

fn finish(command: Command, input: Vec<u8>) -> Result<Vec<u8>, String> {
    let output = execute(command, input, LOCAL_TIMEOUT)?;
    if output.success {
        Ok(output.stdout)
    } else {
        Err(explain(&output.stderr))
    }
}

// ---------------------------------------------------------------------------------------
// Versions of skills
// ---------------------------------------------------------------------------------------

const EXECUTABLE: &str = "100755";
const PLAIN: &str = "100644";

fn is_plain_file(mode: &str) -> bool {
    mode == PLAIN || mode == EXECUTABLE
}

#[derive(Clone, Debug)]
struct FileEntry {
    /// With forward slashes; relative to the skill, or to the repository for other files.
    path: String,
    mode: String,
    id: String,
    size: u64,
}

#[derive(Clone, Debug)]
struct SkillVersion {
    /// The skill's folder in the library, with forward slashes.
    name: String,
    /// Git's ID of the folder: equal IDs mean equal files.
    tree: String,
    files: Vec<FileEntry>,
    /// Why this version cannot be synchronized.
    problem: Option<String>,
}

/// One version of the backup. Skills are listed by their folder in lower case, because
/// Windows does not tell `PDF` and `pdf` apart.
#[derive(Default)]
struct Snapshot {
    skills: BTreeMap<String, SkillVersion>,
    manifest: Option<FileEntry>,
    /// Files that belong to no skill. They are kept as they are.
    other: Vec<FileEntry>,
}

fn join_name(folder: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(folder.to_path_buf(), |path, part| path.join(part))
}

/// Whether one part of a path can be used on every computer and has no special meaning.
pub(crate) fn is_safe_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower.split('.').next().unwrap_or_default().trim_end();
    let device = ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&stem)
        || ["com", "lpt"].iter().any(|device| {
            stem.strip_prefix(device).is_some_and(|number| {
                number.chars().count() == 1 && "0123456789¹²³".contains(number)
            })
        });
    // Some systems ignore these characters, which would make `.git` out of another name.
    let visible = lower
        .chars()
        .filter(|c| {
            !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
        })
        .collect::<String>();
    !name.is_empty()
        && name.len() <= 255
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || c == '\u{fffd}' || "<>:\"/\\|?*".contains(c))
        && !device
        && visible != ".git"
        && !lower.starts_with("git~")
}

/// Library folders that are not skills. They are beside the skills in older libraries.
fn is_reserved(beside_other_folders: bool, name: &str) -> bool {
    let first = name.split('/').next().unwrap_or_default().to_lowercase();
    name.split('/').any(|part| part.starts_with(".uasm-"))
        || (beside_other_folders
            && [
                "agents", "backups", "cache", "config", "exports", "imports", "skills",
            ]
            .contains(&first.as_str()))
}

fn version_problem(version: &SkillVersion) -> Option<String> {
    if version.files.len() > MAX_SKILL_FILES {
        return Some("It has more than 2,000 files.".into());
    }
    if version.files.iter().map(|file| file.size).sum::<u64>() > MAX_SKILL_BYTES {
        return Some("It is larger than 50 MB.".into());
    }
    if !version.name.split('/').all(is_safe_name) {
        return Some("Its folder name cannot be used on every computer.".into());
    }
    let mut spellings: HashMap<String, &str> = HashMap::new();
    for file in &version.files {
        if !is_plain_file(&file.mode) {
            return Some(format!(
                "It contains a link or another repository: {}",
                file.path
            ));
        }
        if !file.path.split('/').all(is_safe_name) {
            return Some(format!(
                "A file name cannot be used on every computer: {}",
                file.path
            ));
        }
        let ends = file.path.match_indices('/').map(|(index, _)| index);
        for end in ends.chain([file.path.len()]) {
            let part = &file.path[..end];
            if *spellings.entry(part.to_lowercase()).or_insert(part) != part {
                return Some(format!(
                    "Two names differ only in upper and lower case: {part}"
                ));
            }
        }
    }
    None
}

/// Splits `skills/<skill>/<file>` for one of the known skills.
fn skill_and_file<'a>(path: &'a str, skills: &BTreeSet<String>) -> Option<(&'a str, &'a str)> {
    let path = path.strip_prefix("skills/")?;
    path.match_indices('/')
        .take(2)
        .map(|(index, _)| (&path[..index], &path[index + 1..]))
        .find(|(skill, _)| skills.contains(*skill))
}

/// Reads the answer of `git ls-tree -r -t -z -l`.
fn parse_tree(output: &[u8]) -> Result<Snapshot, String> {
    let unreadable = || "The backup contains a file name that UASM cannot read".to_string();
    let mut trees = HashMap::new();
    let mut files = Vec::new();
    for record in output.split(|byte| *byte == 0).filter(|r| !r.is_empty()) {
        let record = std::str::from_utf8(record).map_err(|_| unreadable())?;
        let (head, path) = record.split_once('\t').ok_or_else(unreadable)?;
        match head.split_whitespace().collect::<Vec<_>>()[..] {
            [_, "tree", id, _] => {
                trees.insert(path.to_string(), id.to_string());
            }
            [mode, _, id, size] => files.push(FileEntry {
                path: path.to_string(),
                mode: mode.to_string(),
                id: id.to_string(),
                size: size.parse().unwrap_or(0),
            }),
            _ => return Err(unreadable()),
        }
    }
    // Like in the library, a skill is one or two folders deep and contains no other skill.
    let mut names: BTreeSet<String> = BTreeSet::new();
    for depth in 1..=2 {
        for file in &files {
            let name = file
                .path
                .strip_prefix("skills/")
                .and_then(|path| path.strip_suffix("/SKILL.md"));
            let Some(name) = name.filter(|name| name.split('/').count() == depth) else {
                continue;
            };
            let inside_skill = name
                .split_once('/')
                .is_some_and(|(parent, _)| names.contains(parent));
            if !inside_skill {
                names.insert(name.to_string());
            }
        }
    }
    let mut snapshot = Snapshot::default();
    let mut versions: BTreeMap<&str, SkillVersion> = BTreeMap::new();
    for name in &names {
        let tree = trees
            .get(&format!("skills/{name}"))
            .cloned()
            .ok_or_else(unreadable)?;
        versions.insert(
            name,
            SkillVersion {
                name: name.clone(),
                tree,
                files: Vec::new(),
                problem: None,
            },
        );
    }
    for file in files {
        let place = skill_and_file(&file.path, &names)
            .map(|(name, path)| (name.to_string(), path.to_string()));
        match place {
            Some((name, path)) => {
                if let Some(version) = versions.get_mut(name.as_str()) {
                    version.files.push(FileEntry { path, ..file });
                }
            }
            None if file.path == MANIFEST => snapshot.manifest = Some(file),
            None => snapshot.other.push(file),
        }
    }
    for mut version in versions.into_values() {
        let key = version.name.to_lowercase();
        if snapshot.skills.contains_key(&key) {
            for file in version.files {
                snapshot.other.push(FileEntry {
                    path: format!("skills/{}/{}", version.name, file.path),
                    ..file
                });
            }
            continue;
        }
        version.problem = version_problem(&version);
        snapshot.skills.insert(key, version);
    }
    Ok(snapshot)
}

type FileStamp = (u64, SystemTime);

/// IDs of files that were stored before, so an unchanged library is not read again.
fn hash_cache() -> MutexGuard<'static, HashMap<PathBuf, (FileStamp, String)>> {
    static HASHES: LazyLock<Mutex<HashMap<PathBuf, (FileStamp, String)>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    HASHES.lock().unwrap_or_else(|error| error.into_inner())
}

struct LocalFile {
    path: String,
    source: PathBuf,
    stamp: Option<FileStamp>,
    executable: bool,
}

/// Lists the files of a library skill, or says why it cannot be backed up.
fn collect_skill(folder: &Path, name: &str) -> Result<Vec<LocalFile>, String> {
    let unreadable = |error: std::io::Error| format!("A file could not be read: {error}");
    if !name.split('/').all(is_safe_name) {
        return Err("Its folder name cannot be used on every computer.".into());
    }
    if is_link(folder) {
        return Err("Its folder is a link to another folder.".into());
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    let mut pending = vec![(folder.to_path_buf(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            // A skill that was cloned with Git: its own history is not part of the skill.
            if file_name.eq_ignore_ascii_case(".git") {
                continue;
            }
            let path = format!("{prefix}{file_name}");
            if !is_safe_name(&file_name) {
                return Err(format!(
                    "A file name cannot be used on every computer: {path}"
                ));
            }
            let source = entry.path();
            let metadata = fs::symlink_metadata(&source).map_err(unreadable)?;
            if metadata.file_type().is_symlink() {
                return Err(format!("It contains a link: {path}"));
            }
            if metadata.is_dir() {
                pending.push((source, format!("{path}/")));
                continue;
            }
            total = total.saturating_add(metadata.len());
            if total > MAX_SKILL_BYTES {
                return Err("It is larger than 50 MB.".into());
            }
            #[cfg(unix)]
            let executable = {
                use std::os::unix::fs::PermissionsExt;
                metadata.permissions().mode() & 0o111 != 0
            };
            #[cfg(not(unix))]
            let executable = false;
            files.push(LocalFile {
                path,
                source,
                stamp: metadata
                    .modified()
                    .ok()
                    .map(|modified| (metadata.len(), modified)),
                executable,
            });
            if files.len() > MAX_SKILL_FILES {
                return Err("It has more than 2,000 files.".into());
            }
        }
    }
    if !files.iter().any(|file| file.path == "SKILL.md") {
        return Err("Its SKILL.md file must be written in capital letters.".into());
    }
    Ok(files)
}

fn has_files(folder: &Path) -> bool {
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        // A folder that cannot be read may contain something.
        let Ok(entries) = fs::read_dir(directory) else {
            return true;
        };
        for entry in entries {
            match entry {
                Ok(entry) if entry.path().is_dir() && !is_link(&entry.path()) => {
                    pending.push(entry.path())
                }
                _ => return true,
            }
        }
    }
    false
}

/// The skills that are in the library right now. All their files are stored in Git.
struct Library {
    root: PathBuf,
    beside_other_folders: bool,
    folders: BTreeMap<String, PathBuf>,
    skills: BTreeMap<String, SkillVersion>,
}

impl Library {
    /// `known` are versions that say which files are executable, for systems that cannot
    /// tell. The first one that has a file decides.
    fn read(git: &Git, storage: &Path, known: &[&Snapshot]) -> Result<Self, String> {
        let root = skills_root(storage);
        // An unreadable library must never look like one whose skills were all deleted.
        fs::read_dir(&root)
            .map_err(|error| format!("The library folder could not be read: {error}"))?;
        let mut library = Self {
            beside_other_folders: root == storage,
            root,
            folders: BTreeMap::new(),
            skills: BTreeMap::new(),
        };
        let mut found = Vec::new();
        let mut ids: HashMap<PathBuf, String> = HashMap::new();
        let mut unknown = Vec::new();
        for skill in scan_directory(&library.root) {
            let folder = PathBuf::from(&skill.path);
            let name = folder
                .strip_prefix(&library.root)
                .ok()
                .and_then(Path::to_str)
                .map(|name| name.replace(std::path::MAIN_SEPARATOR, "/"));
            let Some(name) = name else {
                continue;
            };
            let key = name.to_lowercase();
            if is_reserved(library.beside_other_folders, &name)
                || library.folders.contains_key(&key)
            {
                continue;
            }
            library.folders.insert(key.clone(), folder.clone());
            let files = collect_skill(&folder, &name).and_then(|files| {
                let cache = hash_cache();
                let mut new = Vec::new();
                for file in &files {
                    match cache.get(&file.source) {
                        Some((stamp, id)) if Some(*stamp) == file.stamp => {
                            ids.insert(file.source.clone(), id.clone());
                        }
                        _ => {
                            // A file that another program locks only keeps back its skill.
                            fs::File::open(&file.source).map_err(|error| {
                                format!("{} could not be read: {error}", file.path)
                            })?;
                            new.push((file.source.clone(), file.stamp));
                        }
                    }
                }
                unknown.extend(new);
                Ok(files)
            });
            match files {
                Ok(files) => found.push((key, name, files)),
                Err(problem) => {
                    library.skills.insert(
                        key,
                        SkillVersion {
                            name,
                            tree: String::new(),
                            files: Vec::new(),
                            problem: Some(problem),
                        },
                    );
                }
            }
        }
        let paths = unknown
            .iter()
            .map(|(path, _)| path.clone())
            .collect::<Vec<_>>();
        let stored = git.store_files(&paths)?;
        {
            let mut cache = hash_cache();
            for ((path, stamp), id) in unknown.into_iter().zip(stored) {
                // A file changed just now can change again without a new time.
                let settled = stamp.filter(|(_, modified)| {
                    modified
                        .elapsed()
                        .is_ok_and(|age| age > Duration::from_secs(2))
                });
                if let Some(stamp) = settled {
                    cache.insert(path.clone(), (stamp, id.clone()));
                }
                ids.insert(path, id);
            }
        }
        let mut entries = Vec::new();
        for (key, name, files) in &found {
            let executable = known
                .iter()
                .rev()
                .filter_map(|snapshot| snapshot.skills.get(key))
                .flat_map(|version| &version.files)
                .map(|file| (file.path.as_str(), file.mode == EXECUTABLE))
                .collect::<HashMap<_, _>>();
            for file in files {
                let executable = if cfg!(unix) {
                    file.executable
                } else {
                    executable.get(file.path.as_str()).copied().unwrap_or(false)
                };
                entries.push(FileEntry {
                    path: format!("skills/{name}/{}", file.path),
                    mode: if executable { EXECUTABLE } else { PLAIN }.into(),
                    id: ids.get(&file.source).cloned().unwrap_or_default(),
                    size: 0,
                });
            }
        }
        let tree = git.store_tree(&entries)?;
        library.skills.extend(git.read_snapshot(&tree)?.skills);
        Ok(library)
    }

    /// Where a skill is, or would be.
    fn place(&self, key: &str, name: &str) -> PathBuf {
        self.folders
            .get(key)
            .cloned()
            .unwrap_or_else(|| join_name(&self.root, name))
    }

    /// Why a skill that is not in the library may still not be treated as deleted: its
    /// folder has files, for example because an editor is replacing SKILL.md right now.
    fn leftover(&self, key: &str, name: &str) -> Option<String> {
        let inside = format!("{key}/");
        if self.folders.contains_key(key) || self.folders.keys().any(|k| k.starts_with(&inside)) {
            return None;
        }
        let place = self.place(key, name);
        match fs::symlink_metadata(&place) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => Some(format!("Its folder could not be read: {error}")),
            Ok(metadata)
                if metadata.is_dir()
                    && !metadata.file_type().is_symlink()
                    && !has_files(&place) =>
            {
                None
            }
            Ok(_) => Some(
                "Your library has a folder with this name that has no SKILL.md file. Rename or delete that folder."
                    .into(),
            ),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Categories, tags, sources, presets and groups
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedOrigin {
    #[serde(flatten)]
    origin: Origin,
    hash: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct SkillDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<SavedOrigin>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    tags: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct PresetDetails {
    name: String,
    /// Skill folder names as in `preset_skills`.
    skills: BTreeSet<String>,
}

/// The file `uasm.json` in the repository. It has no paths of this computer.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ManifestFile {
    format: String,
    version: u32,
    skills: BTreeMap<String, SkillDetails>,
    presets: Vec<PresetDetails>,
    /// Missing in a backup by a version of UASM without groups, which is not the same as
    /// having none: such a version must not delete the groups of other computers.
    #[serde(skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<PresetDetails>>,
}

/// The same, by lower-case skill folder and preset name.
#[derive(Clone, Debug, Default)]
struct Manifest {
    skills: BTreeMap<String, SkillDetails>,
    presets: Presets,
    groups: Option<Presets>,
}

impl Manifest {
    /// Values that UASM would not accept from the user are left out.
    fn parse(bytes: &[u8]) -> Result<Option<Self>, String> {
        let Ok(file) = serde_json::from_slice::<ManifestFile>(bytes) else {
            return Ok(None);
        };
        if file.format != FORMAT {
            return Ok(None);
        }
        if file.version > FORMAT_VERSION {
            return Err(
                "This backup was made by a newer version of UASM. Update UASM on this computer first."
                    .into(),
            );
        }
        let fits = |text: &str, length: usize| {
            text.chars().count() <= length && !text.chars().any(char::is_control)
        };
        let is_repository_part = |text: &str| {
            !text.is_empty()
                && !text.starts_with('.')
                && fits(text, 100)
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        };
        let mut manifest = Self::default();
        for (name, mut details) in file.skills {
            details.category = details
                .category
                .filter(|category| !category.trim().is_empty() && fits(category, 48));
            details.origin = details.origin.filter(|saved| {
                is_repository_part(&saved.origin.owner)
                    && is_repository_part(&saved.origin.repository)
                    && fits(&saved.origin.reference, 255)
                    && !saved.origin.reference.contains(['?', '#', '%', '\\', ' '])
                    && !saved.origin.reference.split('/').any(|part| part == "..")
                    && fits(&saved.origin.folder, 500)
                    && fits(&saved.hash, 64)
            });
            details.tags = details
                .tags
                .into_iter()
                .filter(|tag| !tag.trim().is_empty() && fits(tag, 32))
                .take(20)
                .collect();
            manifest.skills.insert(name.to_lowercase(), details);
        }
        let valid_sets = |sets: Vec<PresetDetails>| {
            let mut valid = Presets::new();
            for mut set in sets.into_iter().take(500) {
                if set.name.trim().is_empty() || !fits(&set.name, 60) {
                    continue;
                }
                set.skills.retain(|folder| fits(folder, 255));
                valid.insert(set.name.to_lowercase(), set);
            }
            valid
        };
        manifest.presets = valid_sets(file.presets);
        manifest.groups = file.groups.map(valid_sets);
        Ok(Some(manifest))
    }

    fn to_bytes(&self, names: &BTreeMap<String, String>) -> Result<Vec<u8>, String> {
        let file = ManifestFile {
            format: FORMAT.into(),
            version: FORMAT_VERSION,
            skills: self
                .skills
                .iter()
                .map(|(key, details)| (names.get(key).unwrap_or(key).clone(), details.clone()))
                .collect(),
            presets: self.presets.values().cloned().collect(),
            groups: self
                .groups
                .as_ref()
                .map(|groups| groups.values().cloned().collect()),
        };
        let mut bytes = serde_json::to_vec_pretty(&file).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    /// What UASM's database says about the skills in the library.
    fn of_library(conn: &Connection, folders: &BTreeMap<String, PathBuf>) -> Result<Self, String> {
        let mut statement = conn
            .prepare("SELECT skill_id, category FROM skill_category_overrides")
            .map_err(sql_error)?;
        let categories = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(sql_error)?
            .collect::<Result<HashMap<String, String>, _>>()
            .map_err(sql_error)?;
        let origins = skill_origins(conn)?;
        let tags = skill_tags(conn)?;
        let mut manifest = Self::default();
        for (key, folder) in folders {
            let id = id_of(folder);
            let details = SkillDetails {
                category: categories.get(&id).cloned(),
                origin: origins.get(&id).map(|(origin, hash)| SavedOrigin {
                    origin: origin.clone(),
                    hash: hash.clone(),
                }),
                tags: tags
                    .get(&folder_key(folder))
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect(),
            };
            manifest.skills.insert(key.clone(), details);
        }
        manifest.presets = read_presets(conn, &PRESETS)?;
        manifest.groups = Some(read_presets(conn, &GROUPS)?);
        Ok(manifest)
    }

    fn details(&self, key: &str) -> SkillDetails {
        self.skills.get(key).cloned().unwrap_or_default()
    }
}

/// The ID that the library gives a skill in this folder.
fn id_of(folder: &Path) -> String {
    format!("{:x}", simple_hash(&folder.to_string_lossy()))
}

/// This computer's value, unless only the other side changed it.
fn merge_value<T: Clone + PartialEq>(base: &T, mine: &T, theirs: &T) -> T {
    if mine == base { theirs } else { mine }.clone()
}

/// Both sides' additions and removals.
fn merge_sets(
    base: &BTreeSet<String>,
    mine: &BTreeSet<String>,
    theirs: &BTreeSet<String>,
) -> BTreeSet<String> {
    mine.union(theirs)
        .filter(|item| {
            merge_value(
                &base.contains(*item),
                &mine.contains(*item),
                &theirs.contains(*item),
            )
        })
        .cloned()
        .collect()
}

fn merge_details(base: &SkillDetails, mine: &SkillDetails, theirs: &SkillDetails) -> SkillDetails {
    SkillDetails {
        category: merge_value(&base.category, &mine.category, &theirs.category),
        origin: merge_value(&base.origin, &mine.origin, &theirs.origin),
        tags: merge_sets(&base.tags, &mine.tags, &theirs.tags),
    }
}

/// Presets or groups, by lower-case name.
type Presets = BTreeMap<String, PresetDetails>;

fn read_presets(conn: &Connection, kind: &Kind) -> Result<Presets, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT name, skill_folder FROM {} LEFT JOIN {} ON {}=id",
            kind.table, kind.members, kind.owner
        ))
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .map_err(sql_error)?;
    let mut presets = Presets::new();
    for row in rows {
        let (name, folder) = row.map_err(sql_error)?;
        presets
            .entry(name.to_lowercase())
            .or_insert_with(|| PresetDetails {
                name,
                skills: BTreeSet::new(),
            })
            .skills
            .extend(folder);
    }
    Ok(presets)
}

fn merge_presets(base: &Presets, mine: &Presets, theirs: &Presets) -> Presets {
    let keys = mine.keys().chain(theirs.keys()).collect::<BTreeSet<_>>();
    let mut merged = Presets::new();
    for key in keys {
        let old = base.get(key);
        let preset = match (mine.get(key), theirs.get(key)) {
            (Some(mine), Some(theirs)) => {
                let nothing = BTreeSet::new();
                let renamed_here = old.is_some_and(|old| old.name != mine.name);
                Some(PresetDetails {
                    name: if renamed_here { mine } else { theirs }.name.clone(),
                    skills: merge_sets(
                        old.map_or(&nothing, |old| &old.skills),
                        &mine.skills,
                        &theirs.skills,
                    ),
                })
            }
            // Deleted on the other side, unless it was changed on this one.
            (Some(only), None) | (None, Some(only)) => {
                (old.map(|old| &old.skills) != Some(&only.skills)).then(|| only.clone())
            }
            (None, None) => None,
        };
        if let Some(preset) = preset {
            merged.insert(key.clone(), preset);
        }
    }
    merged
}

fn write_details(conn: &Connection, folder: &Path, details: &SkillDetails) -> Result<(), String> {
    let id = id_of(folder);
    let tag_folder = folder_key(folder);
    for statement in [
        "DELETE FROM skill_category_overrides WHERE skill_id=?1",
        "DELETE FROM skill_origins WHERE skill_id=?1",
    ] {
        conn.execute(statement, [&id]).map_err(sql_error)?;
    }
    conn.execute(
        "DELETE FROM skill_tags WHERE skill_folder=?1",
        [&tag_folder],
    )
    .map_err(sql_error)?;
    if let Some(category) = &details.category {
        conn.execute(
            "INSERT INTO skill_category_overrides(skill_id, category) VALUES (?1, ?2)",
            params![id, category],
        )
        .map_err(sql_error)?;
    }
    if let Some(saved) = &details.origin {
        conn.execute(
            "INSERT INTO skill_origins(skill_id, owner, repository, reference, folder, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                saved.origin.owner,
                saved.origin.repository,
                saved.origin.reference,
                saved.origin.folder,
                saved.hash
            ],
        )
        .map_err(sql_error)?;
    }
    for tag in &details.tags {
        conn.execute(
            "INSERT OR IGNORE INTO skill_tags(skill_folder, tag) VALUES (?1, ?2)",
            params![tag_folder, tag],
        )
        .map_err(sql_error)?;
    }
    // Tags from another computer include what its user removed.
    if !details.tags.is_empty() {
        tagging::mark_tagged(conn, &tag_folder)?;
    }
    Ok(())
}

/// Writes only the presets or groups that differ. Returns whether there were any.
fn write_presets(
    conn: &Connection,
    kind: &Kind,
    current: &Presets,
    wanted: &Presets,
) -> Result<bool, String> {
    let Kind {
        table,
        members,
        owner,
        ..
    } = kind;
    let mut changed = false;
    for (key, preset) in current {
        if wanted.contains_key(key) {
            continue;
        }
        changed = true;
        if *table == GROUPS.table {
            let id = conn
                .query_row(
                    "SELECT id FROM skill_groups WHERE name=?1",
                    [&preset.name],
                    |row| row.get(0),
                )
                .map_err(sql_error)?;
            presets::forget_group_shortcut(conn, id)?;
        }
        conn.execute(
            &format!(
                "DELETE FROM {members} WHERE {owner} IN (SELECT id FROM {table} WHERE name=?1)"
            ),
            [&preset.name],
        )
        .map_err(sql_error)?;
        conn.execute(
            &format!("DELETE FROM {table} WHERE name=?1"),
            [&preset.name],
        )
        .map_err(sql_error)?;
    }
    for (key, preset) in wanted {
        if current.get(key) == Some(preset) {
            continue;
        }
        changed = true;
        conn.execute(
            &format!("INSERT OR IGNORE INTO {table}(name) VALUES (?1)"),
            [&preset.name],
        )
        .map_err(sql_error)?;
        let id: i64 = conn
            .query_row(
                &format!("SELECT id FROM {table} WHERE name=?1"),
                [&preset.name],
                |row| row.get(0),
            )
            .map_err(sql_error)?;
        conn.execute(
            &format!("UPDATE {table} SET name=?2 WHERE id=?1"),
            params![id, preset.name],
        )
        .map_err(sql_error)?;
        conn.execute(&format!("DELETE FROM {members} WHERE {owner}=?1"), [id])
            .map_err(sql_error)?;
        for folder in &preset.skills {
            conn.execute(
                &format!("INSERT OR IGNORE INTO {members}({owner}, skill_folder) VALUES (?1, ?2)"),
                params![id, folder],
            )
            .map_err(sql_error)?;
        }
    }
    Ok(changed)
}

// ---------------------------------------------------------------------------------------
// Likely secrets
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) struct Secret {
    pub(crate) file: String,
    pub(crate) what: &'static str,
    /// Recognizes the same secret again without storing it.
    fingerprint: String,
}

/// Beginnings of known tokens, with the length of the rest.
static TOKEN_PREFIXES: [(&str, usize, &str); 22] = [
    ("ghp_", 30, "GitHub token"),
    ("gho_", 30, "GitHub token"),
    ("ghu_", 30, "GitHub token"),
    ("ghs_", 30, "GitHub token"),
    ("ghr_", 30, "GitHub token"),
    ("github_pat_", 30, "GitHub token"),
    ("glpat-", 16, "GitLab token"),
    ("sk-", 20, "API key"),
    ("sk_live_", 16, "Stripe key"),
    ("rk_live_", 16, "Stripe key"),
    ("xoxb-", 20, "Slack token"),
    ("xoxp-", 20, "Slack token"),
    ("xoxa-", 20, "Slack token"),
    ("xapp-", 20, "Slack token"),
    ("AKIA", 16, "AWS key"),
    ("ASIA", 16, "AWS key"),
    ("AIza", 30, "Google API key"),
    ("ya29.", 20, "Google token"),
    ("npm_", 30, "npm token"),
    ("pypi-", 40, "PyPI token"),
    ("hf_", 30, "Hugging Face token"),
    ("eyJ", 60, "access token"),
];

/// Real keys mix letters and digits; words, versions and placeholders do not.
fn looks_random(text: &str) -> bool {
    !is_placeholder(text)
        && text.split(['-', '.', '_', '/', '+']).any(|part| {
            part.len() >= 10
                && part.chars().any(|c| c.is_ascii_digit())
                && part.chars().any(|c| c.is_ascii_alphabetic())
                && part.chars().collect::<HashSet<_>>().len() >= 8
        })
}

fn is_placeholder(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "example",
        "placeholder",
        "your",
        "xxxx",
        "****",
        "...",
        "$",
        "{",
        "}",
        "<",
        ">",
        "%",
    ]
    .iter()
    .any(|mark| text.contains(mark))
}

fn is_secret_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let template = ["example", "sample", "template", "dist"]
        .iter()
        .any(|end| name.ends_with(&format!(".{end}")));
    ((name == ".env" || name.starts_with(".env.")) && !template)
        || [
            "id_rsa",
            "id_dsa",
            "id_ecdsa",
            "id_ed25519",
            ".netrc",
            "_netrc",
            ".git-credentials",
        ]
        .contains(&name.as_str())
        || ["key", "p12", "pfx", "ppk", "jks", "keystore", "kdbx"]
            .iter()
            .any(|extension| name.ends_with(&format!(".{extension}")))
}

/// A simple search. It finds common mistakes, not every secret.
pub(crate) fn secrets_in(path: &str, bytes: &[u8]) -> Vec<Secret> {
    let text = decode_text(bytes);
    let mut found: Vec<Secret> = Vec::new();
    let mut add = |what: &'static str, value: &str| {
        let fingerprint = format!("{path}|{what}|{:x}", simple_hash(value));
        if !found.iter().any(|secret| secret.fingerprint == fingerprint) {
            found.push(Secret {
                file: path.to_string(),
                what,
                fingerprint,
            });
        }
    };
    if is_secret_file(path) {
        add("file that usually holds secrets", &text);
    }
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        add("private key", &text);
    }
    for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c))) {
        let token = TOKEN_PREFIXES.iter().find(|(prefix, length, _)| {
            word.strip_prefix(*prefix)
                .is_some_and(|rest| rest.len() >= *length && looks_random(rest))
        });
        if let Some((_, _, what)) = token {
            add(*what, word);
        }
    }
    for line in text.lines() {
        let Some((name, value)) = line.split_once(['=', ':']) else {
            continue;
        };
        let name = name.trim().to_lowercase();
        let value = value.trim_matches(|c: char| c.is_whitespace() || "\"'`,;=".contains(c));
        let named = name.len() <= 60
            && [
                "secret",
                "token",
                "password",
                "passwd",
                "api_key",
                "api-key",
                "apikey",
                "access_key",
                "access-key",
                "private_key",
            ]
            .iter()
            .any(|word| name.contains(word));
        if named
            && (12..=300).contains(&value.len())
            && !value.contains(|c: char| c.is_whitespace() || "()[]".contains(c))
            && looks_random(value)
        {
            add("password or key", value);
        }
    }
    for (index, _) in text.match_indices("://") {
        let address = text[index + 3..]
            .split(|c: char| c.is_whitespace() || "/\"'`()".contains(c))
            .next()
            .unwrap_or_default();
        let password = address
            .rsplit_once('@')
            .and_then(|(login, _)| login.split_once(':'))
            .map(|(_, password)| password);
        if let Some(password) = password {
            let simple = ["", "pass", "password", "pwd", "secret", "token"];
            if !is_placeholder(password) && !simple.contains(&password.to_lowercase().as_str()) {
                add("password in an address", password);
            }
        }
    }
    found
}

fn describe_secrets(secrets: &[Secret]) -> String {
    let mut parts = secrets
        .iter()
        .map(|secret| format!("{} ({})", secret.file, secret.what))
        .collect::<Vec<_>>();
    parts.dedup();
    let more = parts.len().saturating_sub(6);
    parts.truncate(6);
    let more = if more > 0 {
        format!(", and {more} more")
    } else {
        String::new()
    };
    format!("It may contain secrets: {}{more}.", parts.join(", "))
}

// ---------------------------------------------------------------------------------------
// Synchronizing
// ---------------------------------------------------------------------------------------

/// A folder in the library's cache that is deleted when it is no longer needed. It is on
/// the library's drive, so a finished skill is moved into place in one step.
struct Staging(PathBuf);

impl Staging {
    fn new(storage: &Path) -> Self {
        Self(storage.join("Cache").join(format!("git-{}", stamp())))
    }

    /// Keeps the skill's folder name: it is the skill's name if SKILL.md has none.
    fn place(&self, number: usize, name: &str) -> PathBuf {
        let folder = name.rsplit('/').next().unwrap_or(name);
        self.0.join(number.to_string()).join(folder)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Same,
    Upload,
    Receive,
    Hold,
}

/// What happens to one skill. The versions are IDs; `None` means the skill is not there.
struct Plan {
    name: String,
    folder: PathBuf,
    step: Step,
    kind: &'static str,
    detail: String,
    base: Option<String>,
    local: Option<String>,
    remote: Option<String>,
    staged: Option<PathBuf>,
    report: Option<SecurityReport>,
    fingerprints: Vec<String>,
}

impl Plan {
    fn hold(&mut self, kind: &'static str, detail: impl Into<String>) {
        self.step = Step::Hold;
        self.kind = kind;
        self.detail = detail.into();
    }

    fn is_conflict(&self) -> bool {
        self.step == Step::Hold && self.kind == "conflict"
    }

    /// Whether the skill is in the repository, or else in the library, afterwards.
    fn remains(&self, in_repository: bool) -> bool {
        match self.step {
            Step::Same | Step::Upload => self.local.is_some(),
            Step::Receive => self.remote.is_some(),
            Step::Hold if in_repository => self.remote.is_some(),
            Step::Hold => self.local.is_some(),
        }
    }

    fn change(&self) -> GitBackupChange {
        let (before, after) = if self.step == Step::Receive {
            (&self.local, &self.remote)
        } else {
            (&self.remote, &self.local)
        };
        let change = match (before, after) {
            (None, _) => "added",
            (_, None) => "removed",
            _ => "changed",
        };
        GitBackupChange {
            skill: self.name.clone(),
            change: change.into(),
            risk_level: self
                .report
                .as_ref()
                .filter(|_| self.step == Step::Receive)
                .map(|report| report.risk_level.clone()),
        }
    }
}

fn conflict_detail(plan: &Plan) -> &'static str {
    match (&plan.base, &plan.local, &plan.remote) {
        (_, None, _) => "It was deleted on this computer and changed on another one.",
        (_, _, None) => "It was changed on this computer and deleted on another one.",
        (None, _, _) => "This computer and the backup have different versions.",
        _ => "It was changed on this computer and on another one.",
    }
}

/// A folder is either a skill or a category with skills. If one computer made a skill of
/// what is a category on another, neither may be written into the other.
fn hold_clashes(plans: &mut BTreeMap<String, Plan>) {
    loop {
        let mut clashes = BTreeSet::new();
        for in_repository in [false, true] {
            let keys = plans
                .iter()
                .filter(|(_, plan)| plan.remains(in_repository))
                .map(|(key, _)| key.as_str())
                .collect::<BTreeSet<_>>();
            for key in &keys {
                if let Some((parent, _)) = key.split_once('/') {
                    if keys.contains(parent) {
                        clashes.insert(key.to_string());
                        clashes.insert(parent.to_string());
                    }
                }
            }
        }
        let mut changed = false;
        for key in clashes {
            if let Some(plan) = plans.get_mut(&key).filter(|plan| plan.step != Step::Hold) {
                plan.hold(
                    "skipped",
                    "One computer uses this folder as a skill, another as a category. Rename one of them.",
                );
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

/// Whether a version brings high-risk findings that the current one does not have.
fn adds_high_risk(report: &SecurityReport, current: Option<&Path>) -> bool {
    fn high(report: &SecurityReport) -> HashSet<(&str, &str)> {
        report
            .findings
            .iter()
            .filter(|finding| finding.severity == "high")
            .map(|finding| (finding.category.as_str(), finding.file.as_str()))
            .collect()
    }
    if report.risk_level != "high" {
        return false;
    }
    let current = current.and_then(|folder| inspect_skill_path(folder).ok());
    !current.is_some_and(|current| high(report).is_subset(&high(&current)))
}

/// Puts a staged skill in place of `folder`, or only removes that. Whatever was there is
/// kept at `backup`.
fn replace_skill(staged: Option<&Path>, folder: &Path, backup: &Path) -> Result<(), String> {
    let existed = fs::symlink_metadata(folder).is_ok();
    if existed {
        fs::create_dir_all(backup.parent().unwrap_or(backup)).map_err(io_error)?;
        fs::rename(folder, backup).map_err(io_error)?;
    }
    let Some(staged) = staged else {
        return Ok(());
    };
    fs::create_dir_all(folder.parent().unwrap_or(folder))
        .and_then(|()| fs::rename(staged, folder))
        .map_err(|error| {
            if existed {
                let _ = fs::rename(backup, folder);
            }
            error.to_string()
        })
}

/// Lets agents and integrations follow the changed library. The caller holds the library
/// lock.
fn follow_library_changes(reports: &[SecurityReport]) {
    for report in reports {
        if let Err(error) = persist_security_report(report) {
            eprintln!("{error}");
        }
    }
    if let Err(error) = release_missing_integrations(None) {
        eprintln!("{error}");
    }
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
}

fn computer_name() -> String {
    let name = ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|variable| std::env::var(variable).ok())
        .or_else(|| fs::read_to_string("/etc/hostname").ok())
        .unwrap_or_default();
    let name = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>();
    if name.is_empty() {
        "a computer".into()
    } else {
        name
    }
}

fn commit_message(changes: &[GitBackupChange]) -> String {
    let mut message = format!("Backup from {}\n", computer_name());
    for change in changes {
        let label = match change.change.as_str() {
            "added" => "Added",
            "removed" => "Removed",
            _ => "Changed",
        };
        message.push_str(&format!("\n{label}: {}", change.skill));
    }
    message.push('\n');
    message
}

/// Compares the library, the backup and their last common version, skill by skill.
fn plan_skills(
    library: &Library,
    base: &Snapshot,
    remote: &Snapshot,
    held: &BTreeMap<String, Held>,
) -> BTreeMap<String, Plan> {
    let keys = library
        .skills
        .keys()
        .chain(base.skills.keys())
        .chain(remote.skills.keys())
        .collect::<BTreeSet<_>>();
    let mut plans = BTreeMap::new();
    for key in keys {
        let here = library.skills.get(key);
        let there = remote.skills.get(key);
        let before = base.skills.get(key);
        let Some(name) = there
            .or(here)
            .or(before)
            .map(|version| version.name.clone())
        else {
            continue;
        };
        if here.is_none() && there.is_none() && before.is_some_and(|v| v.problem.is_some()) {
            continue;
        }
        let id = |version: Option<&SkillVersion>| version.map(|version| version.tree.clone());
        let mut plan = Plan {
            folder: library.place(key, &name),
            step: Step::Same,
            kind: "",
            detail: String::new(),
            base: match held.get(key) {
                Some(item) => Some(item.base.clone()).filter(|base| !base.is_empty()),
                None => id(before),
            },
            local: id(here),
            remote: id(there),
            staged: None,
            report: None,
            fingerprints: Vec::new(),
            name,
        };
        let problem = here
            .and_then(|version| version.problem.clone())
            .or_else(|| there.and_then(|version| version.problem.clone()))
            .or_else(|| {
                (there.is_some() && is_reserved(library.beside_other_folders, &plan.name))
                    .then(|| "UASM uses this folder name for its own files in your library.".into())
            })
            .or_else(|| {
                here.is_none()
                    .then(|| library.leftover(key, &plan.name))
                    .flatten()
            });
        if let Some(problem) = problem {
            plan.hold("skipped", problem);
        } else if plan.local == plan.remote {
            plan.step = Step::Same;
        } else if plan.remote == plan.base {
            plan.step = Step::Upload;
        } else if plan.local == plan.base {
            plan.step = Step::Receive;
        } else {
            let detail = conflict_detail(&plan);
            plan.hold("conflict", detail);
        }
        plans.insert(key.clone(), plan);
    }
    hold_clashes(&mut plans);
    plans
}

/// Checks uploads for secrets, and downloads and inspects what comes from the backup.
fn check_contents(
    git: &Git,
    conn: &Connection,
    staging: &Staging,
    library: &Library,
    remote: &Snapshot,
    held: &BTreeMap<String, Held>,
    plans: &mut BTreeMap<String, Plan>,
) -> Result<(), String> {
    let approved = approvals(conn)?;
    let is_approved = |key: &str, kind: &str, value: &str| {
        approved.contains(&(key.to_string(), kind.to_string(), value.to_string()))
    };
    for (number, (key, plan)) in plans.iter_mut().enumerate() {
        let theirs = remote.skills.get(key);
        if plan.step == Step::Upload {
            let Some(mine) = library.skills.get(key) else {
                continue;
            };
            let secrets = git
                .find_secrets(mine, theirs)?
                .into_iter()
                .filter(|secret| !is_approved(key, "secret", &secret.fingerprint))
                .collect::<Vec<_>>();
            if !secrets.is_empty() {
                plan.hold("secret", describe_secrets(&secrets));
                plan.fingerprints = secrets
                    .into_iter()
                    .map(|secret| secret.fingerprint)
                    .collect();
            }
            continue;
        }
        let conflict = plan.is_conflict();
        let Some(theirs) = theirs.filter(|_| conflict || plan.step == Step::Receive) else {
            continue;
        };
        const RISK: &str = "The version in the backup is rated high risk. Read the findings before you bring it in.";
        let approved = is_approved(key, "risk", &theirs.tree);
        // The same version was inspected before and still waits for the user.
        let earlier = held.get(key).filter(|item| item.remote == theirs.tree);
        if let Some(earlier) = earlier.filter(|item| item.report.is_some()) {
            if conflict {
                plan.report = earlier.report.clone();
                continue;
            }
            if earlier.kind == "risk" && !approved {
                plan.report = earlier.report.clone();
                plan.hold("risk", RISK);
                continue;
            }
        }
        let staged = staging.place(number, &plan.name);
        git.write_skill(theirs, &staged)?;
        let mut report = match inspect_skill_path(&staged) {
            Ok(report) => report,
            Err(error) => {
                if !conflict {
                    plan.hold("skipped", format!("It could not be inspected: {error}"));
                }
                continue;
            }
        };
        report.skill_id = id_of(&plan.folder);
        if !conflict {
            let current = plan.local.is_some().then_some(plan.folder.as_path());
            if !approved && adds_high_risk(&report, current) {
                plan.hold("risk", RISK);
            } else {
                plan.staged = Some(staged);
            }
        }
        plan.report = Some(report);
    }
    Ok(())
}

/// One round: download, merge, change the library, upload. Returns false when another
/// computer uploaded in the meantime, and the round must be repeated.
fn synchronize_once(git: &Git, result: &mut GitBackupResult) -> Result<bool, String> {
    let mut conn = db()?;
    let connection = backup_connection(&conn)?
        .ok_or_else(|| "Connect a repository for the backup first".to_string())?;
    if !cfg!(test) {
        check_repository_url(&connection.url)?;
    }
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let library_path = storage.to_string_lossy().to_string();

    let (branch, head) = git.download(&connection.url, connection.branch.as_deref())?;
    let (remote, remote_manifest) = match &head {
        Some(head) => {
            let snapshot = git.read_snapshot(head)?;
            let manifest = git
                .read_manifest(&snapshot)?
                .ok_or_else(|| NOT_A_BACKUP.to_string())?;
            (snapshot, manifest)
        }
        None => Default::default(),
    };
    // Without a common version nothing is deleted: both sides are put together. That is
    // also the case for another library folder, and when the repository was made anew.
    let base_commit = connection.base.filter(|base| {
        connection.library.as_deref() == Some(library_path.as_str())
            && head
                .as_deref()
                .is_some_and(|head| git.is_ancestor(base, head))
    });
    let mut held = BTreeMap::new();
    let mut base = Snapshot::default();
    if let Some(commit) = &base_commit {
        base = git.read_snapshot(commit)?;
        held = held_items(&conn)?;
    }
    let library = Library::read(git, &storage, &[&base, &remote])?;
    // More likely an accident than a wish: bring the skills back instead of deleting them
    // everywhere.
    if library.folders.is_empty() && base.skills.len() >= 3 {
        base = Snapshot::default();
        held.clear();
    }
    let base_manifest = git.read_manifest(&base)?.unwrap_or_default();

    let mut plans = plan_skills(&library, &base, &remote, &held);
    let staging = Staging::new(&storage);
    check_contents(git, &conn, &staging, &library, &remote, &held, &mut plans)?;

    // Everything until here took time, so what is replaced is compared once more.
    let guard = lock_library();
    if storage_path()?.as_deref() != Some(storage.as_path()) {
        return Err("The library was moved during the synchronization; try again".into());
    }
    let now = Library::read(git, &storage, &[&base, &remote])?;
    let backup = storage.join("Backups").join(format!("git-{}", stamp()));
    let mut reports = Vec::new();
    let mut received = Vec::new();
    for (key, plan) in &mut plans {
        if plan.step != Step::Receive {
            continue;
        }
        let current = now.skills.get(key);
        let unchanged = current.map(|version| version.tree.as_str()) == plan.local.as_deref()
            && current.is_none_or(|version| version.problem.is_none())
            && now.leftover(key, &plan.name).is_none();
        if !unchanged {
            plan.hold("pending", "It was changed during the synchronization.");
            continue;
        }
        let kept = join_name(&backup, &plan.name);
        if let Err(error) = replace_skill(plan.staged.as_deref(), &plan.folder, &kept) {
            plan.hold(
                "skipped",
                format!(
                    "Its folder could not be replaced, maybe because a program uses it: {error}"
                ),
            );
            continue;
        }
        received.push(plan.change());
        if plan.remote.is_some() {
            reports.extend(plan.report.clone());
        }
    }

    let mine = Manifest::of_library(&conn, &now.folders)?;
    let mut manifest = Manifest::default();
    let transaction = conn.transaction().map_err(sql_error)?;
    for (key, plan) in &plans {
        let was_here = now.folders.contains_key(key);
        let is_here = if plan.step == Step::Receive {
            plan.remote.is_some()
        } else {
            was_here
        };
        let details = match (was_here, plan.remote.is_some()) {
            (true, true) => merge_details(
                &base_manifest.details(key),
                &mine.details(key),
                &remote_manifest.details(key),
            ),
            (true, false) => mine.details(key),
            (false, _) => remote_manifest.details(key),
        };
        if is_here {
            if !was_here || details != mine.details(key) {
                write_details(&transaction, &plan.folder, &details)?;
                result.details_received = true;
            }
        } else if was_here {
            write_details(&transaction, &plan.folder, &SkillDetails::default())?;
            tagging::forget_tagged(&transaction, &folder_key(&plan.folder))?;
            transaction
                .execute(
                    "DELETE FROM security_reports WHERE skill_id=?1",
                    [id_of(&plan.folder)],
                )
                .map_err(sql_error)?;
        }
        if plan.remains(true) && details != SkillDetails::default() {
            manifest.skills.insert(key.clone(), details);
        }
    }
    manifest.presets = merge_presets(
        &base_manifest.presets,
        &mine.presets,
        &remote_manifest.presets,
    );
    if write_presets(&transaction, &PRESETS, &mine.presets, &manifest.presets)? {
        result.details_received = true;
    }
    let my_groups = mine.groups.unwrap_or_default();
    let base_groups = base_manifest.groups.unwrap_or_default();
    let groups = match &remote_manifest.groups {
        Some(theirs) => merge_presets(&base_groups, &my_groups, theirs),
        None => my_groups.clone(),
    };
    if write_presets(&transaction, &GROUPS, &my_groups, &groups)? {
        result.details_received = true;
    }
    manifest.groups = Some(groups);
    transaction
        .execute("DELETE FROM git_backup_items", [])
        .map_err(sql_error)?;
    for (key, plan) in plans.iter().filter(|(_, plan)| plan.step == Step::Hold) {
        let item = Held {
            name: plan.name.clone(),
            kind: plan.kind.into(),
            base: plan.base.clone().unwrap_or_default(),
            local: plan.local.clone().unwrap_or_default(),
            remote: plan.remote.clone().unwrap_or_default(),
            detail: plan.detail.clone(),
            report: plan.report.clone(),
            fingerprints: plan.fingerprints.clone(),
        };
        save_held_item(&transaction, key, &item)?;
    }
    // From now on the downloaded version is the common one, also if the upload fails.
    save_setting(&transaction, BASE, head.as_deref())?;
    save_setting(&transaction, BRANCH, Some(&branch))?;
    save_setting(&transaction, LIBRARY, Some(&library_path))?;
    transaction.commit().map_err(sql_error)?;
    if !received.is_empty() {
        follow_library_changes(&reports);
        result.received.append(&mut received);
        if backup.is_dir() {
            result.backup_path = Some(backup.to_string_lossy().to_string());
        }
    }
    drop(guard);
    drop(staging);

    let mut entries = remote.other;
    let mut names = BTreeMap::new();
    for (key, plan) in &plans {
        let version = if plan.step == Step::Upload {
            library.skills.get(key)
        } else {
            remote.skills.get(key)
        };
        if let Some(version) = version {
            names.insert(key.clone(), plan.name.clone());
            entries.extend(version.files.iter().map(|file| FileEntry {
                path: format!("skills/{}/{}", plan.name, file.path),
                ..file.clone()
            }));
        }
    }
    entries.push(FileEntry {
        path: MANIFEST.into(),
        mode: PLAIN.into(),
        id: git.store_bytes(manifest.to_bytes(&names)?)?,
        size: 0,
    });
    let tree = git.store_tree(&entries)?;
    if let Some(head) = &head {
        if first_line(&git.run(&["rev-parse", &format!("{head}^{{tree}}")])?) == tree {
            return Ok(true);
        }
    }
    let uploaded = plans
        .values()
        .filter(|plan| plan.step == Step::Upload)
        .map(Plan::change)
        .collect::<Vec<_>>();
    let commit = git.store_commit(&tree, head.as_deref(), commit_message(&uploaded))?;
    if !git.upload(&connection.url, &branch, &commit)? {
        return Ok(false);
    }
    save_setting(&conn, BASE, Some(&commit))?;
    git.run(&["update-ref", REMOTE_REF, &commit])?;
    result.details_uploaded = uploaded.is_empty();
    result.uploaded = uploaded;
    git.tidy();
    Ok(true)
}

fn counted_skills(count: usize) -> String {
    format!("{count} {}", if count == 1 { "skill" } else { "skills" })
}

/// Synchronizes and notes the outcome. The caller holds the backup lock. `result` is also
/// filled when the upload failed after the library was changed.
fn synchronize(interactive: bool, result: &mut GitBackupResult) -> Result<(), String> {
    let outcome = Git::open(interactive).and_then(|git| {
        for _ in 0..4 {
            if synchronize_once(&git, result)? {
                return Ok(());
            }
        }
        Err("Other computers are changing the backup right now; try again in a few minutes".into())
    });
    let mut done = Vec::new();
    if !result.uploaded.is_empty() {
        done.push(format!(
            "uploaded {}",
            counted_skills(result.uploaded.len())
        ));
    } else if result.details_uploaded {
        done.push("uploaded categories, tags, presets and groups".into());
    }
    if !result.received.is_empty() {
        done.push(format!(
            "received {}",
            counted_skills(result.received.len())
        ));
    } else if result.details_received {
        done.push("received categories, tags, presets and groups".into());
    }
    if !done.is_empty() {
        record_activity("backup", &format!("Git backup: {}", done.join(", ")));
    }
    let conn = db()?;
    match &outcome {
        Ok(()) => {
            save_setting(&conn, LAST_SYNC, Some(&now_in_seconds().to_string()))?;
            save_setting(&conn, LAST_ERROR, None)?;
        }
        Err(error) => save_setting(&conn, LAST_ERROR, Some(error))?,
    }
    outcome
}

fn synchronize_for_user() -> Result<GitBackupResult, String> {
    let mut result = GitBackupResult::default();
    synchronize(true, &mut result)?;
    result.status = backup_status()?;
    Ok(result)
}

/// Counts library skills that the next synchronization would upload or merge.
fn pending_changes(conn: &Connection, held: &BTreeMap<String, Held>) -> Result<usize, String> {
    let (Some(connection), Some(storage)) = (backup_connection(conn)?, storage_path()?) else {
        return Ok(0);
    };
    let git = Git::open(false)?;
    let same_library = connection.library.as_deref() == Some(&*storage.to_string_lossy());
    let base = match connection.base.filter(|_| same_library) {
        Some(commit) if is_object_id(&commit) => git.read_snapshot(&commit)?,
        _ => Snapshot::default(),
    };
    let library = Library::read(&git, &storage, &[&base])?;
    let keys = library
        .skills
        .keys()
        .chain(base.skills.keys())
        .collect::<BTreeSet<_>>();
    Ok(keys
        .into_iter()
        .filter(|key| {
            let here = library.skills.get(*key);
            let before = base.skills.get(*key);
            !held.contains_key(*key)
                && here.is_none_or(|version| version.problem.is_none())
                && here.map(|version| &version.tree) != before.map(|version| &version.tree)
        })
        .count())
}

pub(crate) fn backup_status() -> Result<GitBackupStatus, String> {
    let conn = db()?;
    let git_available = git_program().is_some();
    let url = setting(&conn, URL)?;
    let held = held_items(&conn)?;
    let pending = if git_available && url.is_some() {
        // Only informational; the synchronization itself reports problems.
        pending_changes(&conn, &held).unwrap_or(0)
    } else {
        0
    };
    Ok(GitBackupStatus {
        git_available,
        url,
        automatic: setting(&conn, AUTOMATIC)?.as_deref() == Some("1"),
        last_sync: setting(&conn, LAST_SYNC)?.and_then(|time| time.parse().ok()),
        last_error: setting(&conn, LAST_ERROR)?,
        pending_changes: pending,
        items: held
            .into_values()
            .filter(|item| ["conflict", "risk", "secret", "skipped"].contains(&item.kind.as_str()))
            .map(|item| GitBackupItem {
                skill: item.name,
                kind: item.kind,
                detail: item.detail,
                missing_here: item.local.is_empty(),
                missing_there: item.remote.is_empty(),
                security_report: item.report,
            })
            .collect(),
    })
}

/// Saves the backup's version of a conflicting skill next to the library's version.
fn save_other_version(key: &str, item: &Held) -> Result<(), String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let git = Git::open(true)?;
    let commit = git
        .resolve(REMOTE_REF)?
        .ok_or_else(|| "Synchronize again first".to_string())?;
    let snapshot = git.read_snapshot(&commit)?;
    let version = snapshot
        .skills
        .get(key)
        .filter(|version| version.tree == item.remote && version.problem.is_none())
        .ok_or_else(|| {
            "The backup changed since this conflict was found; synchronize again".to_string()
        })?;
    let details = git
        .read_manifest(&snapshot)?
        .unwrap_or_default()
        .details(key);
    let staging = Staging::new(&storage);
    let staged = staging.place(0, &item.name);
    git.write_skill(version, &staged)?;
    let mut report = inspect_skill_path(&staged)?;

    let _guard = lock_library();
    let root = skills_root(&storage);
    // Agents see all skills in one folder, so the last part of the name must be unique.
    let taken = scan_directory(&root)
        .iter()
        .map(|skill| folder_key(Path::new(&skill.path)))
        .collect::<HashSet<_>>();
    let folder = (1..1000)
        .map(|number| {
            let ending = if number == 1 {
                "-other".to_string()
            } else {
                format!("-other-{number}")
            };
            join_name(&root, &format!("{}{ending}", item.name))
        })
        .find(|folder| {
            !taken.contains(&folder_key(folder)) && fs::symlink_metadata(folder).is_err()
        })
        .ok_or_else(|| "No free folder name was found for the other version".to_string())?;
    fs::create_dir_all(folder.parent().unwrap_or(&root))
        .and_then(|()| fs::rename(&staged, &folder))
        .map_err(|error| format!("The other version could not be saved: {error}"))?;
    // It is a copy now, so updates of the original must not replace it.
    let details = SkillDetails {
        origin: None,
        ..details
    };
    write_details(&db()?, &folder, &details)?;
    report.skill_id = id_of(&folder);
    follow_library_changes(&[report]);
    Ok(())
}

/// Notes the user's choice by moving the common version of this one skill: the next
/// synchronization then sees a change on one side only.
fn settle_conflict(skill: &str, choice: &str) -> Result<(), String> {
    let conn = db()?;
    let key = skill.to_lowercase();
    let mut item = held_items(&conn)?
        .remove(&key)
        .filter(|item| item.kind == "conflict")
        .ok_or_else(|| "This conflict no longer exists".to_string())?;
    match choice {
        "mine" => item.base = item.remote.clone(),
        "other" => {
            // The findings were shown with the conflict.
            approve(&conn, &key, "risk", &item.remote)?;
            item.base = item.local.clone();
        }
        "both" if item.local.is_empty() || item.remote.is_empty() => {
            return Err("One of the versions was deleted, so there are no two to keep".into());
        }
        "both" => {
            save_other_version(&key, &item)?;
            item.base = item.remote.clone();
        }
        _ => return Err("Unknown way to solve a conflict".into()),
    }
    item.kind = "resolved".into();
    save_held_item(&conn, &key, &item)
}

// ---------------------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------------------

#[tauri::command(async)]
pub(crate) fn get_git_backup_status() -> Result<GitBackupStatus, String> {
    backup_status()
}

#[tauri::command(async)]
pub(crate) fn connect_git_backup(url: String) -> Result<GitBackupResult, String> {
    connect_repository(&check_repository_url(&url)?)
}

/// Connects without checking the address, which the tests need for a local repository.
pub(crate) fn connect_repository(url: &str) -> Result<GitBackupResult, String> {
    let _backup = lock_backup();
    if backup_connection(&db()?)?.is_some() {
        return Err("Disconnect the current repository first".into());
    }
    forget_connection()?;
    save_setting(&db()?, URL, Some(url))?;
    let result = synchronize_for_user();
    if result.is_err() && setting(&db()?, BASE)?.is_none() {
        // Nothing was exchanged, so the user can simply try again.
        forget_connection()?;
    }
    result
}

/// Stops using the repository. The library and the repository stay as they are.
#[tauri::command(async)]
pub(crate) fn disconnect_git_backup() -> Result<GitBackupStatus, String> {
    let _backup = lock_backup();
    forget_connection()?;
    backup_status()
}

#[tauri::command(async)]
pub(crate) fn sync_git_backup() -> Result<GitBackupResult, String> {
    let _backup = lock_backup();
    synchronize_for_user()
}

#[tauri::command(async)]
pub(crate) fn set_git_backup_automatic(enabled: bool) -> Result<GitBackupStatus, String> {
    let conn = db()?;
    if enabled && setting(&conn, URL)?.is_none() {
        return Err("Connect a repository for the backup first".into());
    }
    save_setting(&conn, AUTOMATIC, Some(if enabled { "1" } else { "0" }))?;
    backup_status()
}

/// `choice` is "mine", "other", or "both".
#[tauri::command(async)]
pub(crate) fn resolve_git_backup_conflict(
    skill: String,
    choice: String,
) -> Result<GitBackupResult, String> {
    let _backup = lock_backup();
    settle_conflict(&skill, &choice)?;
    synchronize_for_user()
}

/// Lets a held skill through: `kind` "risk" brings in this version, "secret" uploads what
/// was found. A later version, or another secret, is asked about again.
#[tauri::command(async)]
pub(crate) fn approve_git_backup_skill(
    skill: String,
    kind: String,
) -> Result<GitBackupResult, String> {
    let _backup = lock_backup();
    let conn = db()?;
    let key = skill.to_lowercase();
    let item = held_items(&conn)?
        .remove(&key)
        .filter(|item| item.kind == kind)
        .ok_or_else(|| "This skill no longer waits for your approval".to_string())?;
    match kind.as_str() {
        "risk" => approve(&conn, &key, "risk", &item.remote)?,
        "secret" => {
            for fingerprint in &item.fingerprints {
                approve(&conn, &key, "secret", fingerprint)?;
            }
        }
        _ => return Err("This skill cannot be approved".into()),
    }
    synchronize_for_user()
}

#[tauri::command(async)]
pub(crate) fn get_git_backup_history() -> Result<Vec<GitBackupEntry>, String> {
    if backup_connection(&db()?)?.is_none() {
        return Ok(Vec::new());
    }
    let git = Git::open(false)?;
    let Some(head) = git.resolve(REMOTE_REF)? else {
        return Ok(Vec::new());
    };
    let count = format!("--max-count={HISTORY_LENGTH}");
    let output = git.run(&["log", &count, "-z", "--format=%H%x00%ct%x00%B", &head, "--"])?;
    let output = String::from_utf8_lossy(&output).to_string();
    let fields = output.split('\0').collect::<Vec<_>>();
    Ok(fields
        .chunks_exact(3)
        .map(|entry| {
            let message = entry[2].trim();
            let changes = message
                .lines()
                .skip(1)
                .filter_map(|line| {
                    let (label, skill) = line.split_once(": ")?;
                    let change = match label {
                        "Added" => "added",
                        "Changed" => "changed",
                        "Removed" => "removed",
                        _ => return None,
                    };
                    Some(GitBackupChange {
                        skill: skill.to_string(),
                        change: change.into(),
                        risk_level: None,
                    })
                })
                .collect();
            GitBackupEntry {
                commit: entry[0].trim().to_string(),
                date: entry[1].trim().parse().unwrap_or_default(),
                message: message.lines().next().unwrap_or_default().to_string(),
                changes,
            }
        })
        .collect())
}

/// Reads an entry of the history. Other commits are refused.
fn history_version(git: &Git, commit: &str) -> Result<Snapshot, String> {
    if !git.is_ancestor(commit, REMOTE_REF) {
        return Err("This version is not in the backup's history".into());
    }
    git.read_snapshot(commit)
}

/// The skills of a history entry, compared with the library.
#[tauri::command(async)]
pub(crate) fn get_git_backup_version(commit: String) -> Result<Vec<GitBackupVersionSkill>, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let git = Git::open(false)?;
    let version = history_version(&git, &commit)?;
    let library = Library::read(&git, &storage, &[&version])?;
    Ok(version
        .skills
        .iter()
        .filter(|(_, skill)| skill.problem.is_none())
        .map(|(key, skill)| GitBackupVersionSkill {
            skill: skill.name.clone(),
            status: match library.skills.get(key) {
                None => "missing",
                Some(current) if current.tree == skill.tree => "same",
                Some(_) => "different",
            }
            .into(),
        })
        .collect())
}

/// Restores one skill, or every skill that differs. Skills that the version does not have
/// are never deleted.
fn restore(
    commit: &str,
    only: Option<&str>,
    accept_high_risk: bool,
) -> Result<GitRestoreResult, String> {
    let _backup = lock_backup();
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let git = Git::open(false)?;
    let version = history_version(&git, commit)?;
    let manifest = git.read_manifest(&version)?.unwrap_or_default();
    let library = Library::read(&git, &storage, &[&version])?;
    let only = only.map(str::to_lowercase);
    if let Some(key) = &only {
        if !version.skills.contains_key(key) {
            return Err("This version of the backup does not have that skill".into());
        }
    }
    let mut result = GitRestoreResult::default();
    let staging = Staging::new(&storage);
    let mut ready = Vec::new();
    for (number, (key, skill)) in version.skills.iter().enumerate() {
        let current = library.skills.get(key);
        if only.as_ref().is_some_and(|only| only != key)
            || current.is_some_and(|current| current.tree == skill.tree)
        {
            continue;
        }
        let inside = format!("{key}/");
        let parent = key.split_once('/').map(|(parent, _)| parent);
        let clash = library
            .folders
            .keys()
            .any(|other| other.starts_with(&inside) || Some(other.as_str()) == parent);
        let problem = if clash {
            Some("Its folder is used differently in your library now.".to_string())
        } else if is_reserved(library.beside_other_folders, &skill.name) {
            Some("UASM uses this folder name for its own files in your library.".to_string())
        } else {
            skill.problem.clone()
        };
        if let Some(problem) = problem {
            result.skipped.push(format!("{}: {problem}", skill.name));
            continue;
        }
        let folder = library.place(key, &skill.name);
        let staged = staging.place(number, &skill.name);
        git.write_skill(skill, &staged)?;
        let mut report = match inspect_skill_path(&staged) {
            Ok(report) => report,
            Err(error) => {
                result.skipped.push(format!(
                    "{}: It could not be inspected: {error}",
                    skill.name
                ));
                continue;
            }
        };
        report.skill_id = id_of(&folder);
        let current_folder = current.is_some().then_some(folder.as_path());
        if !accept_high_risk && adds_high_risk(&report, current_folder) {
            result.high_risk.push(skill.name.clone());
            continue;
        }
        let tree = current.map(|current| current.tree.clone());
        ready.push((key, skill, folder, staged, report, tree));
    }
    if ready.is_empty() {
        return Ok(result);
    }
    let replaced = storage.join("Backups").join(format!("git-{}", stamp()));
    let backup = if only.is_none() {
        // The whole library as it is now. This takes the library lock itself.
        PathBuf::from(super::library::create_storage_backup()?)
    } else {
        replaced.clone()
    };

    let _guard = lock_library();
    if storage_path()?.as_deref() != Some(storage.as_path()) {
        return Err("The library was moved in the meantime; try again".into());
    }
    let now = Library::read(&git, &storage, &[&version])?;
    let conn = db()?;
    let mut reports = Vec::new();
    for (key, skill, folder, staged, report, tree) in ready {
        let current = now.skills.get(key).map(|current| current.tree.clone());
        if current != tree {
            result.skipped.push(format!(
                "{}: It was changed in the meantime; try again.",
                skill.name
            ));
            continue;
        }
        let kept = join_name(&replaced, &skill.name);
        if let Err(error) = replace_skill(Some(&staged), &folder, &kept) {
            result.skipped.push(format!("{}: {error}", skill.name));
            continue;
        }
        if tree.is_none() {
            write_details(&conn, &folder, &manifest.details(key))?;
        }
        reports.push(report);
        result.restored.push(skill.name.clone());
    }
    if !result.restored.is_empty() {
        follow_library_changes(&reports);
        record_activity(
            "backup",
            &format!(
                "Restored {} from the Git backup",
                counted_skills(result.restored.len())
            ),
        );
    }
    result.backup_path = backup
        .is_dir()
        .then(|| backup.to_string_lossy().to_string());
    Ok(result)
}

/// A version with new high-risk findings is only named in the result, until the user
/// accepts it.
#[tauri::command(async)]
pub(crate) fn restore_git_backup_skill(
    commit: String,
    skill: String,
    accept_high_risk: bool,
) -> Result<GitRestoreResult, String> {
    restore(&commit, Some(&skill), accept_high_risk)
}

#[tauri::command(async)]
pub(crate) fn restore_git_backup_library(commit: String) -> Result<GitRestoreResult, String> {
    restore(&commit, None, false)
}

/// Synchronizes in the background while the user has turned that on. Problems are kept for
/// the backup view instead of interrupting the user.
pub(crate) fn start_git_backup(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_SYNC_AFTER);
        loop {
            let wanted = db().and_then(|conn| {
                Ok(setting(&conn, AUTOMATIC)?.as_deref() == Some("1")
                    && setting(&conn, URL)?.is_some())
            });
            if wanted == Ok(true) {
                let mut result = GitBackupResult::default();
                let outcome = {
                    let _backup = lock_backup();
                    synchronize(false, &mut result)
                };
                if let Err(error) = outcome {
                    eprintln!("Git backup: {error}");
                }
                if !result.received.is_empty() || result.details_received {
                    let _ = app.emit("uasm://storage-changed", ());
                }
            }
            std::thread::sleep(SYNC_EVERY);
        }
    });
}
