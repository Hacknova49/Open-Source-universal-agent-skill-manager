use super::*;
use crate::sharing::{read_code, share_group, stage_shared_group};

fn id(path: &str) -> String {
    format!("{:x}", simple_hash(path))
}

#[test]
fn a_shared_code_brings_the_group_and_its_sources() {
    let home = TestHome::new();
    let files = |version: &str| {
        zip_bytes(&[
            ("repo-1/skills/pdf/SKILL.md", version),
            ("repo-1/skills/pdf/notes.md", "notes"),
            ("repo-1/skills/other/SKILL.md", "not shared"),
        ])
    };
    let origin = |owner: &str, folder: &str| updates::Origin {
        owner: owner.into(),
        repository: "repo".into(),
        reference: "release/1".into(),
        folder: folder.into(),
    };
    let pdf = home.add_skill("pdf", "---\nname: pdf\n---\nfirst");
    let docs = home.add_skill("docs", "---\nname: docs\n---\nmine");
    let own = home.add_skill("own", "---\nname: own\n---\nlocal");
    let hash = directory_hash(Path::new(&pdf)).unwrap();
    save_origin(&id(&pdf), &origin("acme", "skills/pdf"), &hash).unwrap();
    save_origin(&id(&docs), &origin("other", "skills/pdf"), "older version").unwrap();
    let ids = [&pdf, &docs, &own].map(|path| id(path)).to_vec();
    let groups = presets::save_group(None, "Office & more".into(), ids).unwrap();

    let shared = share_group(groups[0].id).unwrap();
    assert_eq!(shared.included, 2);
    assert_eq!(shared.left_out, ["own"]);
    assert_eq!(shared.edited, ["docs"]);
    assert!(!shared.code.contains(&text(&home.root)));

    let group = read_code(&format!("  {}\n", shared.code)).unwrap();
    assert_eq!(group.name, "Office & more");
    assert_eq!(group.repositories.len(), 2);

    // Two repositories with the same name keep their own origin.
    let preview = stage_shared_group(&group, |owner, repository, reference| {
        assert_eq!((repository, reference.len()), ("repo", 2));
        Ok(files(&format!("---\nname: from-{owner}\n---\ntext")))
    })
    .unwrap();
    assert!(preview.problems.is_empty(), "{:?}", preview.problems);
    let mut names = preview
        .skills
        .iter()
        .map(|item| item.skill.name.as_str())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["from-acme", "from-other"]);
    assert!(
        preview
            .skills
            .iter()
            .all(|item| item.group.as_deref() == Some("Office & more"))
    );
    let paths = preview
        .skills
        .iter()
        .map(|item| item.skill.path.clone())
        .collect();
    let result = install_staged_skills(paths, Some("Friends".into())).unwrap();
    assert!(result.failed.is_empty() && result.installed.len() == 2);
    let origins = skill_origins(&db().unwrap()).unwrap();
    for owner in ["acme", "other"] {
        let skill = result
            .skills
            .iter()
            .find(|skill| skill.name == format!("from-{owner}"))
            .unwrap();
        assert_eq!(origins[&skill.id].0, origin(owner, "skills/pdf"));
    }
}

#[test]
fn one_missing_source_does_not_stop_the_others() {
    let _home = TestHome::new();
    let group = read_code(
        "uasm://group?name=Web&from=acme/one&skill=a&skill=gone&from=acme/two&skill=b&later=x",
    )
    .unwrap();
    let preview = stage_shared_group(&group, |_, repository, _| match repository {
        "one" => Ok(zip_bytes(&[("one-1/a/SKILL.md", "text")])),
        _ => Err("status 404".into()),
    })
    .unwrap();
    assert_eq!(preview.skills.len(), 1);
    assert_eq!(preview.problems.len(), 2, "{:?}", preview.problems);
    assert!(stage_shared_group(&group, |_, _, _| Err("offline".into())).is_err());
}

#[test]
fn harmful_or_broken_codes_are_refused() {
    for code in [
        "",
        "hello",
        "https://github.com/acme/skills",
        "uasm://group?name=Web",
        "uasm://group?name=Web&from=acme/skills",
        "uasm://group?from=acme/skills&skill=a",
        "uasm://group?name=Web&from=acme/skills&skill=../../secret",
        "uasm://group?name=Web&from=acme/skills&skill=a%5C..%5Cb",
        "uasm://group?name=Web&from=acme/skills&skill=C%3A/Windows",
        "uasm://group?name=Web&from=acme/skills/tree/main&skill=a",
        "uasm://group?name=Web&from=../x&skill=a",
        "uasm://group?name=a%0Ab&from=acme/skills&skill=a",
    ] {
        assert!(read_code(code).is_err(), "{code}");
    }
    let many = (0..101).map(|i| format!("&skill=s{i}")).collect::<String>();
    assert!(read_code(&format!("uasm://group?name=Web&from=acme/skills{many}")).is_err());
}

#[test]
fn a_shared_zip_file_keeps_the_name_of_the_group() {
    let home = TestHome::new();
    let paths = vec![home.add_skill("one", "1"), home.add_skill("two", "2")];
    let zip = text(&home.root.join("group.zip"));
    let export = |group: Option<&str>| {
        export_skill_collection_zip(paths.clone(), zip.clone(), group.map(str::to_string)).unwrap();
        let staged = preview_local_archive_blocking(zip.clone()).unwrap();
        assert_eq!(staged.len(), 2);
        staged[0].group.clone()
    };
    assert_eq!(export(Some("Blender")).as_deref(), Some("Blender"));
    assert_eq!(export(None), None);
    // The note comes from someone else, so a name that is not allowed is ignored.
    let bytes = zip_bytes(&[
        ("a/SKILL.md", "text"),
        ("uasm-collection.json", r#"{"group":"bad\nname"}"#),
    ]);
    assert_eq!(
        stage_archive_bytes(&bytes, "x", None).unwrap()[0].group,
        None
    );
}

#[test]
#[ignore = "needs an internet connection"]
fn a_code_for_a_real_repository_can_be_previewed() {
    let _home = TestHome::new();
    let code =
        "uasm://group?name=Office&from=anthropics/skills&skill=skills/pdf&skill=no-such-skill";
    let preview = crate::sharing::preview_shared_group(code.into()).unwrap();
    assert_eq!(preview.skills.len(), 1);
    assert_eq!(preview.skills[0].skill.name, "pdf");
    assert_eq!(preview.problems.len(), 1, "{:?}", preview.problems);
}
