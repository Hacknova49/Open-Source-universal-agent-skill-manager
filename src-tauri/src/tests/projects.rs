use super::*;
use crate::projects::*;

const CLAUDE: &str = ".claude/skills";
const SHARED: &str = ".agents/skills";

fn skill_id(path: &str) -> String {
    format!("{:x}", simple_hash(path))
}

/// Creates and registers a project folder; returns its ID and path.
fn new_project(home: &TestHome, name: &str) -> (i64, PathBuf) {
    let folder = home.root.join(name);
    fs::create_dir_all(&folder).unwrap();
    let project = add_project(text(&folder))
        .unwrap()
        .into_iter()
        .find(|project| project.name == name)
        .unwrap();
    (project.id, folder)
}

fn statuses(details: &ProjectDetails) -> Vec<(&str, &str)> {
    details
        .skills
        .iter()
        .map(|skill| (skill.directory.as_str(), skill.status.as_str()))
        .collect()
}

/// Whether a backup folder with this prefix has this version of the skill.
fn is_backed_up(home: &TestHome, prefix: &str, skill: &str, contents: &str) -> bool {
    fs::read_dir(home.root.join("library").join("Backups"))
        .unwrap()
        .flatten()
        .any(|entry| {
            entry.file_name().to_string_lossy().starts_with(prefix)
                && skill_text(&entry.path().join(skill)) == contents
        })
}

#[test]
fn only_the_folder_of_one_project_can_be_registered() {
    let home = TestHome::new();
    let refused = |path: &Path| add_project(text(path)).is_err();
    assert!(refused(&home.root.join("home")));
    assert!(refused(&home.skills()));
    assert!(refused(&home.root), "it contains the library");
    assert!(refused(home.root.ancestors().last().unwrap()));
    assert!(refused(&home.root.join("missing")));

    let (id, folder) = new_project(&home, "app");
    assert_eq!(add_project(text(&folder)).unwrap().len(), 1);
    fs::rename(&folder, home.root.join("moved")).unwrap();
    assert!(get_projects().unwrap()[0].missing);
    assert!(get_project(id).unwrap().project.missing);
    assert!(add_skills_to_project(id, vec!["a".into()], vec![CLAUDE.into()]).is_err());
    assert!(forget_project(id).unwrap().is_empty());
    assert!(home.root.join("moved").is_dir());
}

#[test]
fn project_skills_are_copied_compared_and_backed_up() {
    let home = TestHome::new();
    let own = claude_folder(&home);
    connect(&["claude"], true, true);
    let library = home.add_skill("Design/pdf", "library\nversion\n");
    let pdf = skill_id(&library);
    let (id, root) = new_project(&home, "app");
    let folder = root.join(".claude").join("skills");
    let copy = folder.join("pdf");
    let add = |target: &str| add_skills_to_project(id, vec![pdf.clone()], vec![target.into()]);

    assert!(add("../outside").is_err());
    let result = add(CLAUDE).unwrap();
    assert_eq!((result.changed, result.notes.len()), (1, 0));
    assert_eq!(statuses(&result.details), [("pdf", "same")]);
    assert_eq!(fs::read_dir(root.join(".claude")).unwrap().count(), 1);

    // A real copy: an edit in the library does not reach the project.
    fs::write(Path::new(&library).join("SKILL.md"), "library 2").unwrap();
    assert_eq!(skill_text(&copy), "library\nversion\n");
    assert_eq!(statuses(&get_project(id).unwrap()), [("pdf", "different")]);
    let again = add(CLAUDE).unwrap();
    assert_eq!((again.changed, again.notes.len()), (0, 1));

    let updated = update_project_skill(id, CLAUDE.into(), "pdf".into()).unwrap();
    assert_eq!(statuses(&updated.details), [("pdf", "same")]);
    assert!(is_backed_up(
        &home,
        "project-app-",
        "pdf",
        "library\nversion\n"
    ));

    // Git may change line endings; that is not another version.
    fs::write(Path::new(&library).join("SKILL.md"), "one\ntwo\n").unwrap();
    fs::write(copy.join("SKILL.md"), "one\r\ntwo\r\n").unwrap();
    assert_eq!(statuses(&get_project(id).unwrap()), [("pdf", "same")]);

    // Only the reviewed version is saved to the library.
    fs::write(copy.join("SKILL.md"), "project version").unwrap();
    let review = review_project_skill(id, CLAUDE.into(), "pdf".into()).unwrap();
    assert!(review.in_library);
    assert_eq!(
        review.files,
        [("SKILL.md".to_string(), "changed".to_string())]
    );
    let save = |hash: &str| {
        save_project_skill_to_library(id, CLAUDE.into(), "pdf".into(), hash.to_string())
    };
    assert!(save("another version").is_err());
    assert_eq!(skill_text(Path::new(&library)), "one\ntwo\n");
    save(&review.hash).unwrap();
    assert_eq!(skill_text(Path::new(&library)), "project version");
    assert_eq!(skill_text(&own.join("pdf")), "project version");
    assert!(is_backed_up(&home, "library-", "pdf", "one\ntwo\n"));

    let removed = remove_project_skill(id, CLAUDE.into(), "pdf".into()).unwrap();
    assert!(removed.details.skills.is_empty() && !copy.exists());
    assert!(is_backed_up(
        &home,
        "project-app-",
        "pdf",
        "project version"
    ));
    assert!(remove_project_skill(id, CLAUDE.into(), "../skills".into()).is_err());

    // A skill that only the project has.
    write_skill(&folder.join("mine"), "mine");
    let review = review_project_skill(id, CLAUDE.into(), "mine".into()).unwrap();
    assert!(!review.in_library);
    save_project_skill_to_library(id, CLAUDE.into(), "mine".into(), review.hash).unwrap();
    assert_eq!(skill_text(&home.skills().join("mine")), "mine");
}

#[test]
fn links_in_a_project_are_not_followed() {
    let home = TestHome::new();
    let pdf = skill_id(&home.add_skill("pdf", "library"));
    let outside = home.root.join("outside");
    write_skill(&outside.join("secret"), "secret");
    let (id, root) = new_project(&home, "app");
    fs::create_dir_all(root.join(".claude").join("skills")).unwrap();
    let linked = root.join(".claude").join("skills").join("secret");
    create_folder_link(&outside.join("secret"), &linked).unwrap();
    create_folder_link(&outside, &root.join(".agents")).unwrap();

    let details = get_project(id).unwrap();
    assert_eq!(statuses(&details), [("secret", "linked")]);
    assert!(details.folders[0].problem.is_some());
    assert!(add_skills_to_project(id, vec![pdf], vec![SHARED.into()]).is_err());
    assert!(remove_project_skill(id, CLAUDE.into(), "secret".into()).is_err());
    assert!(review_project_skill(id, CLAUDE.into(), "secret".into()).is_err());
    assert_eq!(skill_text(&outside.join("secret")), "secret");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

#[test]
fn a_team_list_installs_the_same_skills_on_another_computer() {
    let home = TestHome::new();
    let pdf_path = home.add_skill("pdf", "pdf");
    let notes_path = home.add_skill("notes", "notes");
    let origin = updates::Origin {
        owner: "owner".into(),
        repository: "repo".into(),
        reference: String::new(),
        folder: "skills/my pdf".into(),
    };
    save_origin(&skill_id(&pdf_path), &origin, "hash").unwrap();
    let (first, root) = new_project(&home, "first");
    assert!(write_team_manifest(first).is_err(), "nothing to list");
    add_skills_to_project(
        first,
        vec![skill_id(&pdf_path), skill_id(&notes_path)],
        vec![CLAUDE.into(), SHARED.into()],
    )
    .unwrap();
    assert_eq!(write_team_manifest(first).unwrap().changed, 1);
    assert_eq!(write_team_manifest(first).unwrap().changed, 0);

    // The other computer has the list and one of the skills.
    let (second, other) = new_project(&home, "second");
    fs::copy(root.join(TEAM_FILE), other.join(TEAM_FILE)).unwrap();
    fs::remove_dir_all(&pdf_path).unwrap();
    let result = install_team_skills(second).unwrap();
    assert_eq!(result.changed, 2);
    assert_eq!(statuses(&result.details), [("notes", "same"); 2]);
    let team = result.details.team.unwrap().skills;
    assert_eq!(
        (team[0].folder.as_str(), team[0].status.as_str()),
        ("notes", "installed")
    );
    assert_eq!(
        (team[1].folder.as_str(), team[1].status.as_str()),
        ("pdf", "github")
    );
    assert_eq!(
        team[1].link.as_deref(),
        Some("https://github.com/owner/repo/tree/HEAD/skills/my%20pdf")
    );
}

#[test]
fn a_team_list_is_not_trusted() {
    let home = TestHome::new();
    home.add_skill("pdf", "pdf");
    let (id, root) = new_project(&home, "app");
    let list = |contents: &str| {
        fs::write(root.join(TEAM_FILE), contents).unwrap();
        get_project(id).unwrap().team.unwrap()
    };
    let entry = |folder: &str, target: &str, repository: &str, path: &str| {
        serde_json::json!({
            "name": "x", "folder": folder, "targets": [target],
            "github": { "repository": repository, "folder": path },
        })
    };
    let team = list(
        &serde_json::json!({ "version": 1, "skills": [
            entry("../pdf", CLAUDE, "o/r", ""),
            entry("pdf", "../../home/.claude/skills", "o/r", ""),
            entry("other", CLAUDE, "../evil", ""),
            entry("other", CLAUDE, "o/r?x=1", ""),
            entry("other", CLAUDE, "o/r", "../../a"),
            entry("other", CLAUDE, "o/r", ""),
        ]})
        .to_string(),
    );
    let found = team
        .skills
        .iter()
        .map(|skill| (skill.status.as_str(), skill.link.as_deref()))
        .collect::<Vec<_>>();
    let page = Some("https://github.com/o/r");
    assert_eq!(
        found,
        [
            ("invalid", None),
            ("invalid", page),
            ("unavailable", None),
            ("unavailable", None),
            ("unavailable", None),
            ("github", page),
        ]
    );
    assert_eq!(install_team_skills(id).unwrap().changed, 0);
    assert!(!root.join(".claude").exists());

    assert!(list("{").error.is_some());
    assert!(list(r#"{"version":2,"skills":[]}"#).error.is_some());
    assert!(list(&" ".repeat(300 * 1024)).error.is_some());
    assert!(write_team_manifest(id).is_err());
}

#[test]
fn suggestions_follow_the_files_of_the_project() {
    let home = TestHome::new();
    home.add_skill("react-tips", "Tips");
    home.add_skill("ui", "---\ndescription: Builds React components\n---\n");
    home.add_skill("chemistry", "Shows how things react and express themselves");
    home.add_skill("django-models", "Models");
    let (id, root) = new_project(&home, "app");
    fs::write(
        root.join("package.json"),
        r#"{"description":"not vue","dependencies":{"react":"19","@types/express":"5"}}"#,
    )
    .unwrap();
    fs::write(root.join("requirements.txt"), "# django\nflask>=3\n").unwrap();
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("nested").join("go.mod"), "module x").unwrap();

    let details = get_project(id).unwrap();
    let technologies = details
        .technologies
        .iter()
        .map(|technology| technology.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(technologies, ["React", "Flask", "Python", "Node.js"]);
    let mut suggested = details
        .suggestions
        .iter()
        .map(|suggestion| suggestion.name.as_str())
        .collect::<Vec<_>>();
    suggested.sort();
    assert_eq!(suggested, ["react-tips", "ui"]);
    assert_eq!(
        details.suggestions[0].reason,
        "This project uses React (package.json)"
    );

    let react = skill_id(&text(&home.skills().join("react-tips")));
    let result = add_skills_to_project(id, vec![react], vec![SHARED.into()]).unwrap();
    assert_eq!(result.details.suggestions.len(), 1);
}
