use super::*;
use crate::editor::{create_skill, open_skill_document, save_skill_document};

fn create(name: &str, what: &str, when: &str) -> Result<crate::editor::SkillDocument, String> {
    create_skill(
        name.into(),
        what.into(),
        when.into(),
        String::new(),
        "It's: mine".into(),
    )
}

#[test]
fn created_skills_have_valid_frontmatter_and_reach_connected_agents() {
    let home = TestHome::new();
    let own = claude_folder(&home);
    connect(&["claude"], true, true);

    let what = "Reads \"PDF\" files: it's #1 \\ fast\nand - safe";
    let created = create("PDF Tools_v2", what, "When the user has a 'PDF'").unwrap();
    let folder = home.skills().join("pdf-tools-v2");
    assert_eq!(created.path, text(&folder));
    assert_eq!(created.warnings, Vec::<String>::new());
    assert_eq!(created.security_report.unwrap().skill_id, created.skill_id);
    let skill = read_skill_metadata(&folder).unwrap();
    assert_eq!(skill.name, "pdf-tools-v2");
    assert_eq!(
        skill.description,
        "Reads \"PDF\" files: it's #1 \\ fast and - safe. Use when the user has a 'PDF'"
    );
    assert_eq!(skill.category, "It's: mine");
    assert!(created.text.contains(
        "description: 'Reads \"PDF\" files: it''s #1 \\ fast and - safe. Use when the user has a ''PDF'''\n"
    ));
    assert_eq!(skill_text(&own.join("pdf-tools-v2")), created.text);

    assert!(create("pdf tools v2", "Same name", "again").is_err());
    assert!(create("../..", "No name", "never").is_err());
    assert!(create("empty", " \n", "never").is_err());
    assert!(create("long", &"x".repeat(1100), "never").is_err());
    // A category folder with this name does not get in the way.
    let research = create("Research", "Finds papers", "Asked for papers").unwrap();
    assert_eq!(research.skill_name, "research-skill");
    assert_eq!(scan_directory(&home.skills()).len(), 2);
}

#[test]
fn edits_are_shared_backed_up_and_never_overwrite_newer_changes() {
    let home = TestHome::new();
    let own = claude_folder(&home);
    let original = "\u{feff}---\r\nname: a\r\n---\r\nold\r\n";
    let id = format!("{:x}", simple_hash(&home.add_skill("a", original)));
    fs::write(home.skills().join("a").join("notes.txt"), "12345").unwrap();
    connect(&["claude"], true, true);

    let opened = open_skill_document(id.clone()).unwrap();
    assert_eq!(opened.text, "---\nname: a\n---\nold\n");
    assert_eq!(
        (opened.files[0].name.as_str(), opened.files[0].bytes),
        ("notes.txt", 5)
    );
    // Saving without a change writes and keeps nothing.
    let same = save_skill_document(id.clone(), opened.text.clone(), opened.hash.clone()).unwrap();
    assert_eq!(same.backup_path, None);

    let edited = opened.text.replace("old", "new");
    let saved = save_skill_document(id.clone(), edited.clone(), opened.hash.clone()).unwrap();
    let expected = original.replace("old", "new");
    assert_eq!(saved.text, edited);
    assert_eq!(skill_text(&home.skills().join("a")), expected);
    assert_eq!(skill_text(&own.join("a")), expected);
    let backup = PathBuf::from(saved.backup_path.unwrap());
    assert_eq!(skill_text(&backup.join("a")), original);

    // The first version is no longer on disk, so its editor may not save.
    assert!(save_skill_document(id.clone(), "late".into(), opened.hash).is_err());
    assert!(save_skill_document(id.clone(), " \n".into(), saved.hash).is_err());
    assert_eq!(skill_text(&home.skills().join("a")), expected);

    assert!(open_skill_document("missing".into()).is_err());
    fs::write(
        home.skills().join("a").join("SKILL.md"),
        "x".repeat(1_048_577),
    )
    .unwrap();
    assert!(open_skill_document(id).is_err());
}
