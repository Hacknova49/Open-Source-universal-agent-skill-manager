use super::*;
use crate::cli::{
    Failure, Output, cli_status, lock_file, parse, render, run_arguments, update_with,
    write_cli_skill,
};

fn words(arguments: &[&str]) -> Vec<String> {
    arguments.iter().map(|word| word.to_string()).collect()
}

fn run(arguments: &[&str]) -> Result<Output, Failure> {
    run_arguments(&words(arguments))
}

fn code(arguments: &[&str]) -> &'static str {
    run(arguments).unwrap_err().code
}

#[test]
fn command_lines_are_strict_and_answers_are_stable() {
    // A mistyped or unused option must never lead to a change.
    for wrong in [
        &["remove", "a", "--dryrun"][..],
        &["list", "--yes"],
        &["remove", "a", "--yes=no"],
        &["enable", "a", "--for"],
        &["enable", "a", "--for", "--dry-run"],
        &["launch"],
    ] {
        let failure = parse(&words(wrong)).unwrap_err();
        assert_eq!((failure.code, failure.exit_code), ("usage", 2), "{wrong:?}");
    }
    assert_eq!(
        parse(&words(&["install", "x", "--help"])).unwrap().words,
        ["help"]
    );

    let output = |text: &str| Output {
        text: text.into(),
        data: serde_json::json!({ "skills": [] }),
    };
    let (stdout, stderr, exit) = render(Ok(output("")), true);
    assert_eq!((stderr.as_str(), exit), ("", 0));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).unwrap(),
        serde_json::json!({ "ok": true, "skills": [] })
    );
    // A skill's text cannot send control codes to the terminal.
    assert_eq!(render(Ok(output("a\u{1b}[2Jb")), false).0, "a[2Jb\n");

    let (stdout, stderr, exit) = render(Err(Failure::from("no".to_string())), true);
    assert_eq!((stdout.as_str(), exit), ("", 1));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stderr).unwrap(),
        serde_json::json!({ "ok": false, "code": "failed", "message": "no" })
    );
}

#[test]
fn skills_are_installed_switched_and_removed_from_the_command_line() {
    let home = TestHome::new();
    let own = claude_folder(&home);
    connect(&["claude"], true, true);
    let risky = home.root.join("risky");
    write_skill(&risky, "---\nname: risky\n---\n");
    fs::write(risky.join("run.sh"), "rm -rf /").unwrap();
    let risky = text(&risky);

    // Each level of risk needs its own agreement, and a dry run changes nothing.
    let failure = run(&["install", &risky, "--yes"]).unwrap_err();
    assert_eq!((failure.code, failure.exit_code), ("needs_approval", 3));
    assert_eq!(
        failure.details["missing"],
        serde_json::json!(["--accept-high-risk"])
    );
    assert!(failure.text.contains("run.sh"));
    let planned = run(&["install", &risky, "--dry-run"]).unwrap().data;
    assert_eq!(
        planned["requires"],
        serde_json::json!(["--yes", "--accept-high-risk"])
    );
    assert!(scan_directory(&home.skills()).is_empty());

    let installed = run(&["install", &risky, "--yes", "--accept-high-risk"]).unwrap();
    assert_eq!(installed.data["skills"][0]["result"], "installed");
    assert_eq!(
        installed.data["skills"][0]["agents"],
        serde_json::json!(["claude"])
    );
    assert!(own.join("risky").is_dir());

    home.add_skill("Design/pdf", "pdf");
    home.add_skill("pdf-tools", "tools");
    let id = format!(
        "{:x}",
        simple_hash(&text(&home.skills().join("Design").join("pdf")))
    );
    crate::activity::set_skill_tags(id, vec!["office".into()]).unwrap();
    let status = run(&["status"]).unwrap().data;
    assert_eq!(status["synchronized"], false);
    run(&["sync"]).unwrap();
    let status = run(&["doctor"]).unwrap().data;
    assert_eq!(
        (
            &status["synchronized"],
            &status["connections"][0]["skillsOn"]
        ),
        (&serde_json::json!(true), &serde_json::json!(3))
    );
    let tagged = run(&["list", "--tag", "#Office"]).unwrap().data;
    assert_eq!(tagged["skills"].as_array().unwrap().len(), 1);
    assert_eq!(tagged["skills"][0]["name"], "pdf");

    // The start of a name is enough when it is clear.
    assert_eq!(code(&["show", "pd"]), "ambiguous");
    assert_eq!(code(&["show", "nothing"]), "not_found");
    run(&["disable", "ris", "--for", "claude", "--dry-run"]).unwrap();
    assert!(own.join("risky").exists());
    run(&["disable", "ris", "--for", "claude"]).unwrap();
    assert!(!own.join("risky").exists());
    run(&["enable", "ris", "--for", "claude code"]).unwrap();
    assert!(own.join("risky").exists());
    assert_eq!(
        code(&["enable", "risky", "--for", "goose"]),
        "agent_not_connected"
    );

    assert_eq!(code(&["remove", "pdf"]), "needs_approval");
    let removed = run(&["remove", "pdf", "--yes"]).unwrap().data;
    assert!(!own.join("pdf").exists());
    // Repeating the command must not remove "pdf-tools".
    assert_eq!(code(&["remove", "pdf", "--yes"]), "not_found");
    assert!(own.join("pdf-tools").exists());
    let backup = removed["backupPath"].as_str().unwrap().to_string();
    assert_eq!(restore_storage_backup(backup).unwrap().restored, 1);
    assert_eq!(skill_text(&home.skills().join("Design").join("pdf")), "pdf");
}

#[test]
fn updates_from_the_command_line_ask_before_replacing_edits() {
    let _home = TestHome::new();
    let skill = install_from_github(&[("repo-1/skills/pdf/SKILL.md", "version 1")]);
    let document = Path::new(&skill.path).join("SKILL.md");
    fs::write(&document, "my edit").unwrap();
    let update = |arguments: &[&str]| {
        update_with(Some("pdf"), &parse(&words(arguments)).unwrap(), |origin| {
            assert_eq!(origin.repository, "repo");
            Ok(zip_bytes(&[
                ("repo-2/skills/pdf/SKILL.md", "version 2"),
                ("repo-2/skills/pdf/run.py", "print(1)"),
            ]))
        })
    };
    let failure = update(&["update", "pdf"]).unwrap_err();
    assert_eq!(failure.code, "needs_approval");
    assert_eq!(
        failure.details["missing"],
        serde_json::json!(["--yes", "--replace-edits"])
    );
    assert_eq!(
        update(&["update", "pdf", "--yes"]).unwrap_err().exit_code,
        3
    );
    assert_eq!(fs::read_to_string(&document).unwrap(), "my edit");
    let done = update(&["update", "pdf", "--yes", "--replace-edits"]).unwrap();
    assert_eq!(done.data["updated"], 1);
    assert_eq!(fs::read_to_string(&document).unwrap(), "version 2");
}

#[test]
fn another_process_waits_for_the_library() {
    let _home = TestHome::new();
    // A second handle to the lock file behaves like one in another process.
    let take = || {
        lock_file(
            "library.lock",
            std::time::Duration::from_millis(150),
            "busy",
        )
    };
    let guard = lock_library();
    assert_eq!(take().unwrap_err().code, "busy");
    drop(guard);
    let other = take().unwrap();
    assert!(other.is_some());
    drop(other);
    drop(lock_library());
}

#[test]
fn the_companion_skill_never_replaces_a_users_skill() {
    let home = TestHome::new();
    let program = home.root.join("uasm-cli.exe");
    let state = |program: &Path| cli_status(program).unwrap().skill;
    let folder = home.skills().join("manage-skills");
    assert_eq!(state(&program), "missing");

    write_skill(&folder, "---\nname: manage-skills\n---\nmine");
    assert_eq!(state(&program), "other");
    assert!(write_cli_skill(&program).is_err());
    assert!(skill_text(&folder).ends_with("mine"));
    fs::remove_dir_all(&folder).unwrap();

    assert_eq!(write_cli_skill(&program).unwrap().skill, "current");
    let written = skill_text(&folder);
    assert!(written.contains("uasm-cli.exe") && !written.contains("{{CLI}}"));
    assert_ne!(inspect_skill_path(&folder).unwrap().risk_level, "high");

    // UASM moved to another folder: the path is corrected and the old text is kept.
    let moved = home.root.join("moved").join("uasm-cli.exe");
    assert_eq!(state(&moved), "outdated");
    assert_eq!(write_cli_skill(&moved).unwrap().skill, "current");
    let kept = fs::read_dir(home.root.join("library").join("Backups"))
        .unwrap()
        .flatten()
        .any(|entry| skill_text(&entry.path().join("manage-skills")) == written);
    assert!(kept);
}
