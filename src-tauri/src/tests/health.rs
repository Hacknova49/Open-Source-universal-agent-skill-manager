use super::*;
use crate::health::{estimate_tokens, find_overlaps, get_skill_health, review_skill};

fn described(name: &str, description: &str) -> String {
    format!(
        "---\nname: {name}\ndescription: {description}\n---\n# {name}\n\n1. Follow this step.\n"
    )
}

#[test]
fn context_cost_counts_only_skills_that_an_agent_has_turned_on() {
    assert_eq!(estimate_tokens("abcdefgh"), 2);
    assert_eq!(estimate_tokens("技能管理"), 4);

    let home = TestHome::new();
    let text = described("a", "Reads files. Use when the user asks for a file.");
    let a = format!("{:x}", simple_hash(&home.add_skill("a", &text)));
    home.add_skill("b", &described("b", "Writes. Use when asked."));
    connect(&["claude"], true, true);
    let before = get_skill_health().unwrap();
    assert_eq!((before.agents.len(), before.agents[0].skills), (1, 2));

    set_global_skill_enabled("claude".into(), a.clone(), false).unwrap();
    let after = get_skill_health().unwrap();
    let skill = after.skills.iter().find(|skill| skill.skill_id == a);
    let skill = skill.unwrap();
    assert_eq!(skill.agent_ids, Vec::<String>::new());
    assert_eq!(after.agents[0].skills, 1);
    assert_eq!(
        after.agents[0].resident_tokens + skill.resident_tokens,
        before.agents[0].resident_tokens
    );
}

#[test]
fn overlaps_are_found_without_reporting_families() {
    let home = TestHome::new();
    let add = |folder: &str, contents: &str| {
        home.add_skill(folder, contents);
    };
    for (index, topic) in [
        "games", "android", "kernel", "firmware", "malware", "wildcard",
    ]
    .iter()
    .enumerate()
    {
        let name = format!("reap-{index:02}-{topic}");
        let description = format!(
            "REA prompt pack for {topic}. Use when doing reverse-engineering investigation of {topic} with REA via a coding agent."
        );
        add(&name, &described(&name, &description));
    }
    let copy = described("copy", "Translates subtitles.");
    add("copy", &copy);
    add("Design/copy-two", &copy);
    add("one", &described("same", "Bakes bread."));
    add("two", &described("same", "Repairs bicycles."));
    add(
        "changelog-writer",
        &described(
            "changelog-writer",
            "Write a changelog from git commits for a release.",
        ),
    );
    add(
        "release-notes",
        &described(
            "release-notes",
            "Write release notes and a changelog from git commits.",
        ),
    );

    let skills = scan_directory(&home.skills());
    let texts = skills
        .iter()
        .map(|skill| skill_text(Path::new(&skill.path)))
        .collect::<Vec<_>>();
    let mut found = find_overlaps(&skills, &texts)
        .into_iter()
        .map(|overlap| {
            let mut folders = overlap
                .skill_ids
                .iter()
                .filter_map(|id| skills.iter().find(|skill| skill.id == *id))
                .map(|skill| folder_key(Path::new(&skill.path)))
                .collect::<Vec<_>>();
            folders.sort();
            if overlap.kind == "similar" {
                assert!(overlap.shared_words.contains(&"changelog".to_string()));
            }
            format!("{} {}", overlap.kind, folders.join(" "))
        })
        .collect::<Vec<_>>();
    found.sort();
    assert_eq!(
        found,
        [
            "content copy copy-two",
            "name one two",
            "similar changelog-writer release-notes"
        ]
    );
}

#[test]
fn quality_advice_names_what_is_wrong() {
    let home = TestHome::new();
    let folder = home.root.join("pdf");
    write_skill(&folder.join("scripts"), "");
    let review = |contents: &str| {
        let (score, advice) = review_skill(&folder, contents);
        let texts = advice.into_iter().map(|item| item.text);
        (score, texts.collect::<Vec<_>>().join("\n"))
    };
    let good = "---\nname: pdf\ndescription: 'Reads PDF files: text and tables. Use when the user has a PDF.'\n---\n# PDF\n\nSee [the notes](scripts/SKILL.md#top) and [the site](https://example.com/a.md).\n";
    assert_eq!(review(good), (100, String::new()));

    let (score, advice) = review("Just some text without any structure at all.");
    assert!(score < 60 && advice.contains("does not start with"));

    let (_, advice) = review(&good.replace('\'', ""));
    assert!(advice.contains("Put quotes around"), "{advice}");
    let (_, advice) = review(&good.replace("Use when the user has a PDF.", "Fast and simple."));
    assert!(advice.contains("when to use"), "{advice}");
    let (_, advice) = review(&good.replace(
        "# PDF",
        "# PDF\n[gone](docs/gone.md) `scripts/run.py` [up](../x.md)\n```\n[code](no.md)\n```",
    ));
    assert!(advice.contains("docs/gone.md, scripts/run.py."), "{advice}");
    assert!(advice.contains("outside") && !advice.contains("no.md"));
    let (_, advice) = review(&good.replace("# PDF", &format!("# PDF\n{}", "line\n".repeat(600))));
    assert!(advice.contains("instructions are long"), "{advice}");
}
