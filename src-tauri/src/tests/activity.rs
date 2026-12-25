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
