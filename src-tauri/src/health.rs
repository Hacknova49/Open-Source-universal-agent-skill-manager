//! Advice about the skills in the library: what they cost, which ones overlap, and how well
//! they are written. Everything is computed here from the files; nothing is sent anywhere.

use super::editor::{TEMPLATE_STEP, skill_files};
use super::*;
use std::cmp::Reverse;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HealthReport {
    pub(crate) skills: Vec<SkillHealth>,
    pub(crate) agents: Vec<AgentCost>,
    pub(crate) overlaps: Vec<SkillOverlap>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillHealth {
    pub(crate) skill_id: String,
    pub(crate) skill_name: String,
    /// Estimate for the name and description, which an agent reads with every message.
    pub(crate) resident_tokens: usize,
    /// Estimate for the instructions, which an agent reads when it uses the skill.
    pub(crate) body_tokens: usize,
    pub(crate) score: u32,
    pub(crate) grade: String,
    pub(crate) advice: Vec<HealthAdvice>,
    /// Connected agents that have this skill turned on.
    pub(crate) agent_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HealthAdvice {
    pub(crate) text: String,
    /// How much this lowers the score.
    pub(crate) points: u32,
}

/// What the skills of one connected agent cost together.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentCost {
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) skills: usize,
    pub(crate) resident_tokens: usize,
    pub(crate) body_tokens: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillOverlap {
    /// "content" for equal files, "name" for equal names, "similar" for the same job.
    pub(crate) kind: String,
    pub(crate) skill_ids: Vec<String>,
    /// For "similar": the words that both skills use and few others do.
    pub(crate) shared_words: Vec<String>,
}

/// Checks the whole library.
#[tauri::command(async)]
pub(crate) fn get_skill_health() -> Result<HealthReport, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skills = scan_directory(&skills_root(&storage));
    let texts = skills
        .iter()
        .map(|skill| {
            fs::read(Path::new(&skill.path).join("SKILL.md"))
                .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    let mut agents = detect_agents()?
        .into_iter()
        .filter(|agent| agent.connected)
        .map(|agent| AgentCost {
            agent_id: agent.id,
            agent_name: agent.name,
            skills: 0,
            resident_tokens: 0,
            body_tokens: 0,
        })
        .collect::<Vec<_>>();
    let mut checked = Vec::new();
    let mut shown = HashSet::new();
    for (skill, text) in skills.iter().zip(&texts) {
        let folder = Path::new(&skill.path);
        let (_, body) = split_frontmatter(text);
        let resident_tokens = estimate_tokens(&format!("{}: {}", skill.name, skill.description));
        let body_tokens = estimate_tokens(body);
        let mut agent_ids = Vec::new();
        for agent in &mut agents {
            // What the agent really finds in its folder. Of two skills with the same folder
            // name, only the first one is placed there.
            let entry = agent_view(&storage, &agent.agent_id)
                .join(folder.file_name().unwrap_or_default())
                .join("SKILL.md");
            if entry.is_file() && shown.insert((agent.agent_id.clone(), folder_key(folder))) {
                agent.skills += 1;
                agent.resident_tokens += resident_tokens;
                agent.body_tokens += body_tokens;
                agent_ids.push(agent.agent_id.clone());
            }
        }
        let (score, advice) = review_skill(folder, text);
        checked.push(SkillHealth {
            skill_id: skill.id.clone(),
            skill_name: skill.name.clone(),
            resident_tokens,
            body_tokens,
            score,
            grade: grade(score).into(),
            advice,
            agent_ids,
        });
    }
    Ok(HealthReport {
        overlaps: find_overlaps(&skills, &texts),
        skills: checked,
        agents,
    })
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// A rough count, because every model splits text in its own way: about four Latin
/// characters per token, two of other alphabets, and one Chinese, Japanese or Korean one.
pub(crate) fn estimate_tokens(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            c if is_cjk(c) => 4,
            '\0'..='\u{24f}' => 1,
            _ => 2,
        })
        .sum::<usize>()
        .div_ceil(4)
}

fn grade(score: u32) -> &'static str {
    match score {
        90.. => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    }
}

#[derive(Default)]
struct Review {
    advice: Vec<HealthAdvice>,
}

impl Review {
    fn add(&mut self, points: u32, text: impl Into<String>) {
        self.advice.push(HealthAdvice {
            text: text.into(),
            points,
        });
    }
}

/// Scores how a skill is written. This reads the text only: a good score does not prove
/// that the skill works.
pub(crate) fn review_skill(folder: &Path, text: &str) -> (u32, Vec<HealthAdvice>) {
    let mut review = Review::default();
    review_frontmatter(folder, text, &mut review);
    review_body(folder, split_frontmatter(text).1, &mut review);
    let large = skill_files(folder, 2_000)
        .into_iter()
        .filter(|file| file.bytes > 5 * 1_048_576)
        .map(|file| format!("{} ({} MB)", file.name, file.bytes / 1_048_576))
        .collect::<Vec<_>>();
    if !large.is_empty() {
        review.add(
            5,
            format!(
                "Very large files: {}. Remove them if the skill does not need them.",
                short_list(&large)
            ),
        );
    }
    let lost = review.advice.iter().map(|item| item.points).sum::<u32>();
    review.advice.sort_by_key(|item| Reverse(item.points));
    (100u32.saturating_sub(lost), review.advice)
}

fn short_list(items: &[String]) -> String {
    let mut text = items.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    if items.len() > 5 {
        text.push_str(&format!(" and {} more", items.len() - 5));
    }
    text
}

fn review_frontmatter(folder: &Path, text: &str, review: &mut Review) {
    let (frontmatter, _) = split_frontmatter(text);
    if frontmatter.is_empty() {
        let opened = text.trim_start_matches('\u{feff}').starts_with("---");
        review.add(
            45,
            if opened {
                "The block at the top is empty or its closing --- line is missing. It must hold the skill's name and description."
            } else {
                "SKILL.md does not start with a --- block that holds the skill's name and description, so agents may not find the skill."
            },
        );
        return;
    }
    let fields = frontmatter_fields(&frontmatter);
    if let Some(problem) = yaml_problem(&frontmatter, &fields) {
        review.add(15, problem);
    }
    let value = |key: &str| {
        fields
            .iter()
            .find(|field| field.key == key)
            .and_then(FrontmatterField::text)
    };

    match value("name") {
        None => review.add(15, "Add a name at the top of SKILL.md."),
        Some(name) => {
            if name.chars().count() > 64 {
                review.add(10, "Shorten the name to at most 64 characters.");
            }
            let plain = name
                .chars()
                .all(|c| c == '-' || (c.is_alphanumeric() && !c.is_uppercase()));
            let folder = folder.file_name().unwrap_or_default().to_string_lossy();
            if !plain || name.starts_with('-') || name.ends_with('-') {
                review.add(
                    5,
                    "Use only lower-case letters, numbers and hyphens in the name; some agents refuse other names.",
                );
            } else if name != folder {
                review.add(
                    5,
                    format!("The name differs from the folder name \"{folder}\"; some agents expect them to be the same."),
                );
            }
        }
    }

    let Some(description) = value("description") else {
        review.add(
            40,
            "Add a description. Agents use it to decide when to use the skill.",
        );
        return;
    };
    let length = description.chars().count();
    let lower = description.to_lowercase();
    // The word checks below only understand English.
    let english = description.chars().filter(char::is_ascii).count() * 10 >= length * 9;
    if length > 1024 {
        review.add(
            20,
            format!("Shorten the description from {length} to at most 1,024 characters; agents may cut it off or refuse the skill."),
        );
    }
    if english && length < 40 {
        review.add(
            15,
            "The description says very little. Say what the skill does and when to use it.",
        );
    } else if english {
        let says_when = [
            "when",
            "use for",
            "use this",
            "use it",
            "use to",
            "used for",
            "used to",
            "trigger",
            "if the user",
            "before ",
            "after ",
        ]
        .iter()
        .any(|words| lower.contains(words));
        let only_when = ["use when", "use this when", "when "]
            .iter()
            .any(|start| lower.starts_with(start))
            && !lower.trim_end_matches('.').contains(". ");
        if !says_when {
            review.add(
                15,
                "Say in the description when to use the skill, for example \"Use when the user asks for ...\".",
            );
        } else if only_when {
            review.add(
                5,
                "Start the description with what the skill does, then say when to use it.",
            );
        }
    }
}

/// Finds the first mistake that makes strict readers refuse the whole block.
fn yaml_problem(lines: &[&str], fields: &[FrontmatterField]) -> Option<String> {
    if lines.iter().any(|line| line.starts_with('\t')) {
        return Some(
            "A line at the top starts with a tab. Use spaces; some agents refuse tabs there."
                .into(),
        );
    }
    let stray = lines.iter().find(|line| {
        !line.is_empty()
            && !line.starts_with([' ', '#', '-', ']', '}'])
            && !line.contains(": ")
            && !line.ends_with(':')
    });
    if let Some(line) = stray {
        let start = line.chars().take(40).collect::<String>();
        return Some(format!(
            "The line \"{start}\" at the top is not written as \"key: value\"."
        ));
    }
    let mut keys = HashSet::new();
    for field in fields {
        if !keys.insert(field.key) {
            return Some(format!("\"{}\" is set twice at the top.", field.key));
        }
        // Text blocks, lists and nested values follow other rules.
        if field.value.is_empty() || field.value.starts_with(['>', '|', '[', '{']) {
            continue;
        }
        let raw = std::iter::once(field.value)
            .chain(field.continuation.iter().map(|line| line.trim()))
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if raw.starts_with(['"', '\'']) {
            // The reader returns the quotes too when they do not match.
            if field.text().as_deref() == Some(raw.as_str()) {
                return Some(format!(
                    "The quotes around \"{}\" at the top do not match.",
                    field.key
                ));
            }
            continue;
        }
        let plain = raw.split(" #").next().unwrap_or_default().trim_end();
        if plain.contains(": ")
            || plain.ends_with(':')
            || plain.starts_with(['@', '`', '%', '*', '&', '!'])
        {
            return Some(format!(
                "Put quotes around the text of \"{}\": it has a colon or sign that has a meaning there, and some agents refuse the skill.",
                field.key
            ));
        }
    }
    None
}

fn review_body(folder: &Path, body: &str, review: &mut Review) {
    if body.chars().filter(|c| !c.is_whitespace()).count() < 20 {
        review.add(
            35,
            "The skill has almost no instructions. Write what the agent should do.",
        );
        return;
    }
    if body.contains(TEMPLATE_STEP) {
        review.add(
            20,
            "The steps are still the example text. Write what the agent should do.",
        );
    }
    let lines = body.lines().count();
    let tokens = estimate_tokens(body);
    if lines > 500 || tokens > 10_000 {
        review.add(
            if lines > 1_000 || tokens > 20_000 {
                20
            } else {
                10
            },
            format!("The instructions are long ({lines} lines, about {tokens} tokens). Keep them under 500 lines and move details to other files that SKILL.md links to."),
        );
    }
    let prose = prose_lines(body);
    let structured = prose.iter().any(|line| {
        let line = line.trim_start();
        let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
        line.starts_with(['#', '-', '*', '+'])
            || (number.len() < line.len() && number.starts_with(['.', ')']))
    });
    if !structured {
        review.add(
            10,
            "Add headings or numbered steps, so an agent can follow the instructions.",
        );
    }
    let (outside, inside): (Vec<_>, Vec<_>) = linked_files(folder, &prose)
        .into_iter()
        .partition(|name| leaves_folder(Path::new(name)));
    let missing = inside
        .into_iter()
        .filter(|name| !folder.join(name).exists())
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        review.add(
            (missing.len() as u32 * 5).min(20),
            format!(
                "SKILL.md mentions files that are not in the skill: {}.",
                short_list(&missing)
            ),
        );
    }
    if !outside.is_empty() {
        review.add(
            5,
            format!(
                "SKILL.md links to files outside the skill's folder, which other agents or computers may not have: {}.",
                short_list(&outside)
            ),
        );
    }
}

/// The lines that are not part of a code block.
fn prose_lines(body: &str) -> Vec<&str> {
    let mut open: Option<&str> = None;
    body.lines()
        .filter(|line| {
            let marker = ["```", "~~~"]
                .into_iter()
                .find(|marker| line.trim_start().starts_with(marker));
            match (open, marker) {
                (None, None) => true,
                (None, Some(_)) => {
                    open = marker;
                    false
                }
                (Some(_), None) => false,
                (Some(_), Some(_)) => {
                    if open == marker {
                        open = None;
                    }
                    false
                }
            }
        })
        .collect()
}

/// Files that SKILL.md refers to: targets of links, and paths in code marks that start
/// with a folder this skill has.
fn linked_files(folder: &Path, prose: &[&str]) -> Vec<String> {
    let mut files = Vec::new();
    for line in prose {
        // Every second part is between code marks.
        for (index, part) in line.split('`').enumerate() {
            if index % 2 == 0 {
                files.extend(
                    part.split("](")
                        .skip(1)
                        .filter_map(|rest| rest.split_once(')'))
                        .filter_map(|(target, _)| link_target(target)),
                );
                continue;
            }
            let Some((first, rest)) = part.split_once('/') else {
                continue;
            };
            let known = ["scripts", "references", "assets", "resources", "templates"]
                .contains(&first)
                && folder.join(first).is_dir();
            let has_extension = Path::new(rest).extension().is_some();
            if known && has_extension && !part.contains(char::is_whitespace) {
                files.extend(link_target(part));
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

/// The file a link leads to, or None for a web address, a heading, or a placeholder.
fn link_target(target: &str) -> Option<String> {
    let target = target.trim();
    let target = match target.strip_prefix('<') {
        Some(rest) => rest.split('>').next()?,
        // A title can follow the path.
        None => target.split_whitespace().next()?,
    };
    let path = target.split(['#', '?']).next()?.replace("%20", " ");
    let placeholder = path.contains(['{', '}', '<', '>', '*', '$', '|', '"', '…']);
    // A colon means a web address or a drive.
    (!path.is_empty() && !placeholder && !path.contains(':') && !path.starts_with(['/', '\\', '~']))
        .then_some(path)
}

fn leaves_folder(relative: &Path) -> bool {
    let mut depth = 0;
    relative.components().any(|part| {
        match part {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => depth -= 1,
            _ => {}
        }
        depth < 0
    })
}

/// Words that say nothing about what a skill does.
const STOP_WORDS: &[&str] = &[
    "about",
    "after",
    "agent",
    "agents",
    "all",
    "also",
    "and",
    "any",
    "are",
    "ask",
    "asked",
    "asks",
    "available",
    "been",
    "before",
    "both",
    "but",
    "can",
    "description",
    "does",
    "each",
    "etc",
    "for",
    "from",
    "has",
    "have",
    "help",
    "helps",
    "how",
    "include",
    "includes",
    "including",
    "into",
    "its",
    "like",
    "may",
    "more",
    "must",
    "need",
    "needs",
    "not",
    "only",
    "other",
    "our",
    "over",
    "provided",
    "provides",
    "should",
    "skill",
    "skills",
    "such",
    "task",
    "tasks",
    "than",
    "that",
    "the",
    "their",
    "them",
    "then",
    "these",
    "they",
    "this",
    "through",
    "trigger",
    "triggers",
    "use",
    "used",
    "user",
    "users",
    "uses",
    "using",
    "various",
    "via",
    "want",
    "wants",
    "was",
    "well",
    "what",
    "when",
    "whenever",
    "where",
    "which",
    "while",
    "will",
    "with",
    "without",
    "you",
    "your",
];

fn telling_words(text: &str) -> HashSet<String> {
    let text = text.to_lowercase();
    let mut words = HashSet::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        if word.chars().any(is_cjk) {
            // These languages put no spaces between words, so compare pairs of characters.
            let characters = word.chars().collect::<Vec<_>>();
            words.extend(
                characters
                    .windows(2)
                    .map(|pair| pair.iter().collect::<String>()),
            );
        } else if word.chars().count() >= 3
            && !word.chars().all(|c| c.is_ascii_digit())
            && !STOP_WORDS.contains(&word)
        {
            // "file" and "files" are the same word.
            let plural =
                word.len() > 3 && !["ss", "us", "is"].iter().any(|end| word.ends_with(end));
            let singular = if plural {
                word.strip_suffix('s').unwrap_or(word)
            } else {
                word
            };
            words.insert(singular.to_string());
        }
    }
    words
}

/// Only words that at most this many skills use can show that two skills do the same job.
const FEW_SKILLS: usize = 4;
const MIN_TELLING_WORDS: usize = 3;
const MIN_SIMILARITY: f64 = 0.5;
const MAX_SIMILAR_PAIRS: usize = 50;

/// Finds skills that repeat each other. `texts` holds the SKILL.md of each skill.
pub(crate) fn find_overlaps(skills: &[Skill], texts: &[String]) -> Vec<SkillOverlap> {
    let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();

    // Whole folders are read only for skills whose SKILL.md is equal.
    let mut by_text: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, text) in texts.iter().enumerate() {
        by_text.entry(text).or_default().push(index);
    }
    for members in by_text.into_values().filter(|members| members.len() > 1) {
        let mut by_hash: HashMap<String, Vec<usize>> = HashMap::new();
        for index in members {
            if let Ok(hash) = directory_hash(Path::new(&skills[index].path)) {
                by_hash.entry(hash).or_default().push(index);
            }
        }
        let equal = by_hash.into_values().filter(|members| members.len() > 1);
        groups.extend(equal.map(|members| ("content", members)));
    }

    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, skill) in skills.iter().enumerate() {
        let name = skill.name.trim().to_lowercase();
        by_name.entry(name).or_default().push(index);
    }
    for members in by_name.into_values().filter(|members| members.len() > 1) {
        let known = groups
            .iter()
            .any(|(_, group)| members.iter().all(|index| group.contains(index)));
        if !known {
            groups.push(("name", members));
        }
    }
    groups.sort_by(|(_, left), (_, right)| left.cmp(right));

    let mut known: HashSet<(usize, usize)> = HashSet::new();
    for (_, members) in &groups {
        for (position, left) in members.iter().enumerate() {
            known.extend(members[position + 1..].iter().map(|right| (*left, *right)));
        }
    }
    let mut overlaps = groups
        .into_iter()
        .map(|(kind, members)| SkillOverlap {
            kind: kind.into(),
            skill_ids: members
                .into_iter()
                .map(|index| skills[index].id.clone())
                .collect(),
            shared_words: Vec::new(),
        })
        .collect::<Vec<_>>();
    overlaps.extend(similar_pairs(skills, &known).into_iter().map(
        |(left, right, shared_words)| SkillOverlap {
            kind: "similar".into(),
            skill_ids: vec![skills[left].id.clone(), skills[right].id.clone()],
            shared_words,
        },
    ));
    overlaps
}

/// The part of a name that a family of skills has in common, such as "reap" in "reap-01".
fn name_family(name: &str) -> String {
    name.to_lowercase()
        .split(['-', '_', ':', ' '])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Pairs of skills whose names and descriptions share most of their telling words. Rare
/// words count more, and words that a family of skills repeats in every description do not
/// count within that family.
fn similar_pairs(
    skills: &[Skill],
    known: &HashSet<(usize, usize)>,
) -> Vec<(usize, usize, Vec<String>)> {
    let words = skills
        .iter()
        .map(|skill| telling_words(&format!("{} {}", skill.name, skill.description)))
        .collect::<Vec<_>>();
    let mut used_by: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut families: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, skill) in skills.iter().enumerate() {
        for word in &words[index] {
            used_by.entry(word).or_default().push(index);
        }
        families
            .entry(name_family(&skill.name))
            .or_default()
            .push(index);
    }
    let weight = |word: &str| {
        let users = used_by.get(word).map_or(1, Vec::len);
        (1.0 + skills.len() as f64 / users as f64).ln()
    };

    let mut repeated: Vec<HashSet<&str>> = vec![HashSet::new(); skills.len()];
    for members in families.values().filter(|members| members.len() >= 3) {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for word in members.iter().flat_map(|index| &words[*index]) {
            *counts.entry(word).or_default() += 1;
        }
        let limit = members.len().div_ceil(2).max(3);
        counts.retain(|_, count| *count >= limit);
        for index in members {
            repeated[*index] = counts.keys().copied().collect();
        }
    }

    // Only pairs with enough rare words in common are compared, not every pair.
    let mut candidates: HashMap<(usize, usize), usize> = HashMap::new();
    for users in used_by
        .values()
        .filter(|users| (2..=FEW_SKILLS).contains(&users.len()))
    {
        for (position, left) in users.iter().enumerate() {
            for right in &users[position + 1..] {
                *candidates.entry((*left, *right)).or_default() += 1;
            }
        }
    }

    let mut pairs = Vec::new();
    for ((left, right), count) in candidates {
        if count < MIN_TELLING_WORDS || known.contains(&(left, right)) {
            continue;
        }
        let same_family = name_family(&skills[left].name) == name_family(&skills[right].name);
        let counts = |word: &&String| !same_family || !repeated[left].contains(word.as_str());
        let mut shared = words[left]
            .intersection(&words[right])
            .filter(counts)
            .map(|word| (weight(word), word.as_str()))
            .collect::<Vec<_>>();
        let telling = shared
            .iter()
            .filter(|(_, word)| {
                used_by
                    .get(word)
                    .is_some_and(|users| users.len() <= FEW_SKILLS)
            })
            .count();
        let total = words[left]
            .union(&words[right])
            .filter(counts)
            .map(|word| weight(word))
            .sum::<f64>();
        let similarity = shared.iter().map(|(weight, _)| weight).sum::<f64>() / total;
        if telling < MIN_TELLING_WORDS || similarity < MIN_SIMILARITY {
            continue;
        }
        shared.sort_by(|left, right| right.0.total_cmp(&left.0).then(left.1.cmp(right.1)));
        let shared = shared
            .into_iter()
            .take(8)
            .map(|(_, word)| word.to_string())
            .collect::<Vec<_>>();
        pairs.push((similarity, left, right, shared));
    }
    pairs.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then((left.1, left.2).cmp(&(right.1, right.2)))
    });
    pairs.truncate(MAX_SIMILAR_PAIRS);
    pairs
        .into_iter()
        .map(|(_, left, right, shared)| (left, right, shared))
        .collect()
}
