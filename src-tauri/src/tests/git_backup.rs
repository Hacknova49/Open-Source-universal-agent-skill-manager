use super::*;
use crate::git_backup::*;

/// A second or third computer: its own settings folder and library, and the same remote.
struct Computer {
    settings: PathBuf,
    library: PathBuf,
}

impl Computer {
    fn new(home: &TestHome, name: &str) -> Self {
        let computer = Self {
            settings: home.root.join(format!("{name}-settings")),
            library: home.root.join(format!("{name}-library")),
        };
        fs::create_dir_all(&computer.settings).unwrap();
        computer.sit_down();
        initialize_storage_layout(&computer.library).unwrap();
        save_storage_path(&computer.library).unwrap();
        computer
    }

    /// Makes this the computer that UASM runs on.
    fn sit_down(&self) {
        for variable in ["XDG_CONFIG_HOME", "APPDATA"] {
            // Safe here: `TestHome` keeps the tests that use these variables apart.
            unsafe { std::env::set_var(variable, &self.settings) };
        }
    }

    fn skill(&self, name: &str) -> PathBuf {
        name.split('/')
            .fold(self.library.join("Skills"), |path, part| path.join(part))
    }

    fn write(&self, name: &str, contents: &str) {
        write_skill(&self.skill(name), contents);
    }

    fn read(&self, name: &str) -> String {
        skill_text(&self.skill(name))
    }

    fn sync(&self) -> GitBackupResult {
        self.sit_down();
        sync_git_backup().unwrap()
    }

    /// Whether a replaced or deleted version is kept.
    fn has_backup(&self, name: &str, contents: &str) -> bool {
        fs::read_dir(self.library.join("Backups"))
            .unwrap()
            .flatten()
            .any(|entry| {
                let folder = name
                    .split('/')
                    .fold(entry.path(), |path, part| path.join(part));
                entry.file_name().to_string_lossy().starts_with("git-")
                    && skill_text(&folder) == contents
            })
    }
}

fn git(folder: &Path, arguments: &[&str]) {
    let done = std::process::Command::new("git")
        .current_dir(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn remote(home: &TestHome) -> String {
    let folder = home.root.join("remote.git");
    fs::create_dir_all(&folder).unwrap();
    git(&folder, &["init", "--bare", "--quiet"]);
    text(&folder)
}

fn summary(changes: &[GitBackupChange]) -> Vec<(&str, &str)> {
    changes
        .iter()
        .map(|change| (change.skill.as_str(), change.change.as_str()))
        .collect()
}

fn kinds(status: &GitBackupStatus) -> Vec<(&str, &str)> {
    status
        .items
        .iter()
        .map(|item| (item.skill.as_str(), item.kind.as_str()))
        .collect()
}

#[test]
fn only_addresses_without_secrets_are_accepted() {
    for url in [
        "https://github.com/name/library.git",
        "ssh://git@example.com:2222/name/library.git",
        "git@github.com:name/library.git",
    ] {
        assert_eq!(check_repository_url(url).as_deref(), Ok(url));
    }
    for url in [
        "",
        "http://github.com/name/library",
        "https://token@github.com/name/library",
        "https://name:token@github.com/name/library",
        "https://github.com/name/library?access=1",
        "ssh://git:password@example.com/library",
        "ssh://-oProxyCommand=run/library",
        "name:token@github.com:name/library",
        "ext::sh -c run",
        "ext::run",
        "file:///home/library",
        "C:/library",
        "C:\\library",
        "../library",
        "--upload-pack=run",
        "git@host:--option",
    ] {
        assert!(check_repository_url(url).is_err(), "{url}");
    }
    for name in [
        "..", ".git", ".GIT", "git~1", "nul", "com1.md", "a:b", "a.", "a\\b", "",
    ] {
        assert!(!is_safe_name(name), "{name}");
    }
    assert!(is_safe_name("SKILL.md") && is_safe_name("компас.md"));
}

#[test]
fn likely_secrets_are_found_and_placeholders_are_not() {
    // Put together here, so that no scanner takes this file for a leak.
    let token = format!("ghp{}{}", "_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let found = |path: &str, contents: &str| !secrets_in(path, contents.as_bytes()).is_empty();
    assert!(found("notes.md", &format!("use {token} here")));
    assert!(found("a/config.json", r#""api_key": "8f3kd92hf7s6a1lq0z""#));
    assert!(found("run.sh", "git clone https://me:h7sk2pq@host/x"));
    assert!(found(".env", "A=1") && !found(".env.example", "A="));
    for harmless in [
        "ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        "api_key: YOUR_API_KEY_12345678",
        "token = process.env.GITHUB_TOKEN_2",
        "max_tokens: 4096",
        "https://user:password@example.com",
    ] {
        assert!(!found("SKILL.md", harmless), "{harmless}");
    }
}

#[test]
fn computers_stay_in_step_and_conflicts_wait_for_the_user() {
    let home = TestHome::new();
    let url = remote(&home);
    let first = Computer::new(&home, "first");
    first.write("a", "a");
    first.write("Design/b", "b");
    first.write("gone", "gone");
    fs::write(first.skill("a").join(".gitignore"), "*").unwrap();
    let skills = get_app_state().unwrap().skills;
    let id = |name: &str| skills.iter().find(|s| s.name == name).unwrap().id.clone();
    library::set_skill_category(id("a"), "Writing".into()).unwrap();
    presets::save_preset(None, "Work".into(), vec![id("a"), id("b")]).unwrap();
    presets::save_group(None, "Letters".into(), vec![id("a")]).unwrap();
    let result = connect_repository(&url).unwrap();
    assert_eq!(result.uploaded.len(), 3);
    assert_eq!(result.status.pending_changes, 0);
    assert!(first.sync().uploaded.is_empty(), "nothing changed");

    // The first connection of another computer puts both libraries together.
    let second = Computer::new(&home, "second");
    second.write("mine", "mine");
    let result = connect_repository(&url).unwrap();
    assert_eq!(summary(&result.uploaded), [("mine", "added")]);
    assert_eq!(result.received.len(), 3);
    assert_eq!(second.read("Design/b"), "b");
    assert!(second.skill("a").join(".gitignore").is_file());
    let skills = get_app_state().unwrap().skills;
    let a = skills.iter().find(|skill| skill.name == "a").unwrap();
    assert_eq!(a.category, "Writing");
    assert_eq!(presets::get_presets().unwrap()[0].skill_ids.len(), 2);
    assert_eq!(presets::get_groups().unwrap()[0].skill_ids.len(), 1);

    // Edits and deletions of one computer reach the other one; old versions are kept.
    second.write("a", "a2");
    fs::remove_dir_all(second.skill("gone")).unwrap();
    assert_eq!(backup_status().unwrap().pending_changes, 2);
    second.sync();
    let result = first.sync();
    assert_eq!(
        summary(&result.received),
        [("a", "changed"), ("gone", "removed"), ("mine", "added")]
    );
    assert_eq!(first.read("a"), "a2");
    assert!(first.has_backup("a", "a") && first.has_backup("gone", "gone"));

    // Different edits are never mixed or lost.
    first.write("a", "first");
    first.write("Design/b", "first");
    first.write("mine", "first");
    first.sync();
    second.write("a", "second");
    second.write("Design/b", "second");
    second.write("mine", "second");
    let result = second.sync();
    let conflicts = [
        ("a", "conflict"),
        ("Design/b", "conflict"),
        ("mine", "conflict"),
    ];
    assert_eq!(kinds(&result.status), conflicts);
    assert_eq!(kinds(&second.sync().status), conflicts, "they stay open");
    assert_eq!(second.read("a"), "second");
    let resolve = |skill: &str, choice: &str| {
        resolve_git_backup_conflict(skill.into(), choice.into()).unwrap()
    };
    let result = resolve("a", "mine");
    assert_eq!(summary(&result.uploaded), [("a", "changed")]);
    resolve("Design/b", "other");
    assert_eq!(second.read("Design/b"), "first");
    assert!(second.has_backup("Design/b", "second"));
    let result = resolve("mine", "both");
    assert!(kinds(&result.status).is_empty());
    assert_eq!(second.read("mine"), "second");
    assert_eq!(second.read("mine-other"), "first");
    first.sync();
    assert_eq!(
        [
            first.read("a"),
            first.read("mine"),
            first.read("mine-other")
        ],
        ["second", "second", "first"]
    );

    // Any version can be brought back, and no skill is deleted by that.
    let history = get_git_backup_history().unwrap();
    let oldest = history.last().unwrap();
    assert_eq!(oldest.changes.len(), 3);
    let restored = restore_git_backup_skill(oldest.commit.clone(), "gone".into(), false).unwrap();
    assert_eq!(restored.restored, ["gone"]);
    let restored = restore_git_backup_library(oldest.commit.clone()).unwrap();
    assert_eq!(restored.restored, ["a", "Design/b"]);
    assert_eq!(first.read("a"), "a");
    assert_eq!(first.read("mine"), "second");
    assert!(restore_git_backup_library("0".repeat(40)).is_err());

    disconnect_git_backup().unwrap();
    assert!(backup_status().unwrap().url.is_none());
    assert_eq!(first.read("a"), "a");
}

#[test]
fn risky_secret_and_foreign_contents_are_held_back() {
    let home = TestHome::new();
    let url = remote(&home);
    let first = Computer::new(&home, "first");
    first.write("safe", "safe");
    first.write("risky", "Run rm -rf / now");
    first.write("leaky", "text");
    fs::write(first.skill("leaky").join(".env"), "A=1").unwrap();
    let result = connect_repository(&url).unwrap();
    assert_eq!(kinds(&result.status), [("leaky", "secret")]);
    assert_eq!(result.uploaded.len(), 2);
    let result = approve_git_backup_skill("leaky".into(), "secret".into()).unwrap();
    assert_eq!(summary(&result.uploaded), [("leaky", "added")]);

    let second = Computer::new(&home, "second");
    let result = connect_repository(&url).unwrap();
    assert_eq!(kinds(&result.status), [("risky", "risk")]);
    assert_eq!(result.received.len(), 2);
    assert!(!second.skill("risky").exists());
    let result = approve_git_backup_skill("risky".into(), "risk".into()).unwrap();
    assert_eq!(result.received[0].risk_level.as_deref(), Some("high"));
    assert!(second.skill("risky").is_dir());

    // An emptied library is filled again instead of emptying the backup.
    for skill in ["safe", "risky", "leaky"] {
        fs::remove_dir_all(second.skill(skill)).unwrap();
    }
    assert!(second.sync().uploaded.is_empty());
    assert_eq!(second.read("safe"), "safe");

    // A repository with other contents is refused and left alone.
    let work = home.root.join("work");
    fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "--quiet"]);
    fs::write(work.join("README.md"), "code").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "code"]);
    disconnect_git_backup().unwrap();
    let error = connect_repository(&text(&work)).unwrap_err();
    assert!(error.contains("not a UASM backup"), "{error}");
    assert!(backup_status().unwrap().url.is_none());
}
