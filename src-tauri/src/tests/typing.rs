use super::*;
use crate::typing::{self, FocusedWindow, agent_in_window, command_text, text_for};

fn window(program: &str, title: &str) -> FocusedWindow {
    FocusedWindow {
        title: title.into(),
        program: program.into(),
        ..FocusedWindow::default()
    }
}

#[test]
fn agents_are_recognized_by_their_program_or_terminal_title() {
    let agent = |program: &str, title: &str| agent_in_window(&window(program, title));
    assert_eq!(agent("claude", "Claude"), Some("claude"));
    assert_eq!(agent("cursor", "main.rs - app"), Some("cursor"));
    assert_eq!(agent("windowsterminal", "✳ Fix the tests"), Some("claude"));
    assert_eq!(agent("windowsterminal", "npm exec codex"), Some("codex"));
    assert_eq!(agent("windowsterminal", "PowerShell"), None);
    assert_eq!(agent("chrome", "Claude - Google Chrome"), None);
}

#[test]
fn a_shortcut_types_only_the_skills_that_are_active_in_the_agent() {
    let home = TestHome::new();
    let own = home.root.join("home").join(".claude").join("skills");
    fs::create_dir_all(&own).unwrap();
    let id = |path: &str| format!("{:x}", simple_hash(path));
    let first = id(&home.add_skill("code-review", "---\nname: Code Review\n---\ntext"));
    let second = id(&home.add_skill("testing", "text"));
    let off = id(&home.add_skill("off", "text"));
    connect(&["claude"], true, false);
    set_global_skill_enabled("claude".into(), off.clone(), false).unwrap();

    let chat = window("claude", "Claude");
    assert_eq!(text_for(&first, &chat).unwrap(), "/code-review ");
    assert!(
        text_for(&off, &chat)
            .unwrap_err()
            .contains("not active in Claude Code")
    );
    // The skill is on for Claude, but not for the agent of this window.
    assert!(text_for(&first, &window("codex", "Codex")).is_err());

    let groups = presets::save_group(None, "Work".into(), vec![first, second, off]).unwrap();
    let target = format!("{}{}", typing::GROUP_TARGET, groups[0].id);
    assert_eq!(text_for(&target, &chat).unwrap(), "/code-review /testing ");

    // A new group can get the ID of a deleted one, but not its shortcut.
    let shortcuts = || -> i64 {
        db().unwrap()
            .query_row("SELECT COUNT(*) FROM shortcut_bindings", [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    db().unwrap()
        .execute(
            "INSERT INTO shortcut_bindings VALUES (?1, 'Ctrl+Alt+K')",
            [&target],
        )
        .unwrap();
    assert_eq!(shortcuts(), 1);
    presets::delete_group(groups[0].id).unwrap();
    assert_eq!(shortcuts(), 0);
    assert!(text_for(&target, &chat).is_err());
}

#[test]
fn commands_fit_the_agent_and_never_send_the_message() {
    let home = TestHome::new();
    home.add_skill("code-review", "---\nname: \"review\\nnow\"\n---\ntext");
    let skills = scan_central_skills(&home.skills()).unwrap();
    let skills = skills.iter().collect::<Vec<_>>();
    assert_eq!(command_text("claude", &skills), "/code-review ");
    let codex = command_text("codex", &skills);
    assert!(codex.starts_with('$') && !codex.contains('\n'), "{codex:?}");
}

#[test]
fn the_picker_lists_what_can_be_typed_first() {
    let home = TestHome::new();
    let own = home.root.join("home").join(".claude").join("skills");
    fs::create_dir_all(&own).unwrap();
    let id = |path: &str| format!("{:x}", simple_hash(path));
    let off = id(&home.add_skill("alpha", "text"));
    let on = id(&home.add_skill("beta", "text"));
    connect(&["claude"], true, false);
    set_global_skill_enabled("claude".into(), off.clone(), false).unwrap();
    presets::save_group(None, "Work".into(), vec![off.clone(), on]).unwrap();
    presets::save_group(None, "Off".into(), vec![off]).unwrap();

    let state = crate::picker::picker_state(&window("claude", "Claude")).unwrap();
    assert_eq!(state.agent_name, "Claude Code");
    assert!(state.recognized);
    let items = state
        .items
        .iter()
        .map(|item| (item.name.as_str(), item.group, item.active))
        .collect::<Vec<_>>();
    assert_eq!(
        items,
        [
            ("Work", true, true),
            ("beta", false, true),
            ("Off", true, false),
            ("alpha", false, false),
        ]
    );
    assert_eq!(state.items[0].detail, "alpha, beta");
    assert!(
        !crate::picker::picker_state(&window("chrome", "Chat"))
            .unwrap()
            .recognized
    );
}
