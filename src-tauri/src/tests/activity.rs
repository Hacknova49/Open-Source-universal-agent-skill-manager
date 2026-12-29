use super::*;

#[test]
fn tags_belong_to_a_skill_and_activity_is_listed_newest_first() {
    let home = TestHome::new();
    let id = format!("{:x}", simple_hash(&home.add_skill("a", "a")));
    let given = ["#Web", "web", " api "].map(String::from).to_vec();
    let skills = crate::activity::set_skill_tags(id.clone(), given).unwrap();
    assert_eq!(skills[0].tags, ["api", "Web"]);
    assert!(crate::activity::set_skill_tags(id, vec!["x".repeat(40)]).is_err());
    assert!(crate::activity::set_skill_tags("missing".into(), vec![]).is_err());

    record_activity("install", "first");
    record_activity("remove", "second");
    let log = crate::activity::get_activity(1).unwrap();
    assert_eq!((log.len(), log[0].detail.as_str()), (1, "second"));
}

#[test]
fn skills_are_tagged_once_and_the_user_decides_after_that() {
    let suggest = |name: &str, description: &str| {
        crate::tagging::suggest_tags(name, description, "General", &[])
    };
    assert_eq!(
        suggest("lighting", "Light a Blender scene"),
        ["Rendering", "Blender"]
    );
    // Rust on metal is not the programming language.
    assert!(suggest("materials", "Dirt, rust and wood").is_empty());
    assert_eq!(suggest("code-reviewer-rust", ""), ["Rust", "Code review"]);
    // Mentioning how a skill is used does not make it a skill about that.
    assert_eq!(
        suggest("ue-mover", "Use when writing movement via MCP"),
        ["Unreal Engine"]
    );
    let review = ["code-review".to_string()];
    assert_eq!(
        crate::tagging::suggest_tags("reviewer", "", "General", &review),
        ["Code review"]
    );
    let declared = ["#mine".to_string(), "blender".into()];
    assert_eq!(
        crate::tagging::suggest_tags("blender", "", "Art", &declared),
        ["mine", "Blender"]
    );
    assert_eq!(crate::tagging::suggest_tags("x", "", "Art", &[]), ["Art"]);

    let home = TestHome::new();
    let text = "---\nname: a\ndescription: Model in Blender\ntags: [props]\n---\n";
    let path = home.add_skill("a", text);
    let id = format!("{:x}", simple_hash(&path));
    // Tags from before this feature are kept.
    db().unwrap()
        .execute("INSERT INTO skill_tags VALUES ('a', 'old')", [])
        .unwrap();
    let tags = || get_app_state().unwrap().skills[0].tags.clone();
    assert_eq!(tags(), ["Blender", "old", "props"]);
    crate::activity::set_skill_tags(id, vec![]).unwrap();
    assert!(tags().is_empty(), "removed tags do not come back");
}
