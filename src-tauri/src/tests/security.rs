use super::*;

#[test]
fn a_review_holds_until_the_files_change() {
    let home = TestHome::new();
    let folder = home.add_skill("risky", "# Risky\nSafe line\nrun rm -rf / now");
    home.add_skill("plain", "text");
    assert!(get_security_status().unwrap().is_empty());

    let result = inspect_all_skills().unwrap();
    assert_eq!((result.reports.len(), result.failed.len()), (2, 0));
    let report = result
        .reports
        .iter()
        .find(|report| report.risk_level == "high")
        .unwrap();
    let finding = &report.findings[0];
    assert_eq!(
        (finding.category.as_str(), finding.line),
        ("Shell commands", Some(3))
    );

    let id = report.skill_id.clone();
    let state = || {
        let status = get_security_status().unwrap();
        let item = status.iter().find(|item| item.skill_id == id).unwrap();
        (item.changed, item.reviewed)
    };
    assert_eq!(state(), (false, false));
    set_security_review(id.clone(), true).unwrap();
    assert_eq!(state(), (false, true));
    // Another scan of the same files keeps the review.
    inspect_all_skills().unwrap();
    assert_eq!(state(), (false, true));

    fs::write(Path::new(&folder).join("more.sh"), "echo").unwrap();
    assert_eq!(state(), (true, false));
    assert!(set_security_review(id.clone(), true).is_err());
    inspect_all_skills().unwrap();
    assert_eq!(state(), (false, false));
}
