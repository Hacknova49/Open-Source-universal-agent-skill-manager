//! Tags that UASM gives a skill by itself, from words in its name and description.
//!
//! Nothing is sent anywhere. A skill is tagged once: what the user changes afterwards stays.

use super::*;

pub(crate) const TABLES: &str = "CREATE TABLE IF NOT EXISTS auto_tagged (
        skill_folder TEXT PRIMARY KEY
     );";

const MAX_SUGGESTED: usize = 4;
const MAX_DECLARED: usize = 5;

/// Words that lead to a tag. One that starts with `=` only counts in the skill's name,
/// because it has another meaning in ordinary text.
const VOCABULARY: &[(&str, &[&str])] = &[
    ("Blender", &["blender", "bpy"]),
    (
        "Unreal Engine",
        &["unreal", "=ue", "ue5", "uobject", "uclass"],
    ),
    ("Unity", &["unity", "unity3d"]),
    ("Godot", &["godot"]),
    ("Game dev", &["game", "games", "gameplay", "npc"]),
    (
        "3D",
        &[
            "3d",
            "mesh",
            "meshes",
            "low poly",
            "polycount",
            "retopology",
            "rigging",
            "sculpting",
            "gltf",
            "glb",
            "fbx",
        ],
    ),
    (
        "Animation",
        &[
            "animation",
            "animations",
            "animate",
            "keyframe",
            "keyframes",
        ],
    ),
    (
        "Rendering",
        &["rendering", "shader", "shaders", "shading", "lighting"],
    ),
    ("Android", &["android", "kotlin", "jetpack compose"]),
    ("iOS", &["ios", "swift", "swiftui", "xcode"]),
    (
        "Mobile",
        &[
            "mobile app",
            "mobile apps",
            "react native",
            "flutter",
            "expo",
        ],
    ),
    ("React", &["react", "nextjs", "next js", "jsx"]),
    (
        "Frontend",
        &[
            "frontend",
            "front end",
            "vue",
            "svelte",
            "angular",
            "css",
            "html",
            "tailwind",
            "web app",
        ],
    ),
    (
        "UI design",
        &[
            "ui",
            "ux",
            "figma",
            "design system",
            "web design",
            "typography",
            "accessibility",
        ],
    ),
    (
        "Backend",
        &[
            "backend",
            "back end",
            "fastapi",
            "django",
            "flask",
            "microservices",
        ],
    ),
    (
        "API",
        &["api", "apis", "openapi", "graphql", "grpc", "asyncapi"],
    ),
    (
        "Database",
        &[
            "database",
            "databases",
            "sql",
            "postgres",
            "postgresql",
            "mysql",
            "sqlite",
            "mongodb",
            "redis",
            "supabase",
        ],
    ),
    (
        "Python",
        &["python", "django", "fastapi", "pytest", "pandas"],
    ),
    ("JavaScript", &["javascript", "nodejs", "node js", "npm"]),
    ("TypeScript", &["typescript"]),
    ("Rust", &["=rust", "rustc", "rust code", "clippy"]),
    ("Go", &["=go", "golang"]),
    ("Java", &["java", "spring boot"]),
    ("C++", &["c++", "cmake"]),
    (".NET", &["c#", "dotnet", "csharp"]),
    (
        "Testing",
        &[
            "testing",
            "unit test",
            "unit tests",
            "tdd",
            "playwright",
            "cypress",
            "jest",
            "vitest",
            "pytest",
            "e2e",
        ],
    ),
    (
        "Debugging",
        &["debug", "debugging", "troubleshoot", "troubleshooting"],
    ),
    (
        "Code review",
        &[
            "code review",
            "review code",
            "code reviews",
            "=reviewer",
            "refactor",
            "refactoring",
        ],
    ),
    (
        "Git",
        &["git", "github", "gitlab", "pull request", "pull requests"],
    ),
    (
        "DevOps",
        &[
            "devops",
            "docker",
            "kubernetes",
            "terraform",
            "ci cd",
            "github actions",
            "helm",
            "ansible",
            "deployment",
        ],
    ),
    (
        "Cloud",
        &[
            "aws",
            "azure",
            "gcp",
            "google cloud",
            "cloudflare",
            "vercel",
        ],
    ),
    (
        "Security",
        &[
            "security",
            "vulnerability",
            "vulnerabilities",
            "exploit",
            "exploitation",
            "malware",
            "pentest",
            "owasp",
        ],
    ),
    (
        "Reverse engineering",
        &[
            "reverse engineering",
            "decompile",
            "decompiler",
            "disassembly",
            "ghidra",
            "obfuscation",
        ],
    ),
    (
        "AI",
        &[
            "llm",
            "llms",
            "machine learning",
            "deep learning",
            "rag",
            "prompt engineering",
            "openai",
            "ai agent",
            "ai agents",
            "pytorch",
            "hugging face",
        ],
    ),
    ("MCP", &["=mcp", "mcp server", "mcp servers"]),
    (
        "Data",
        &[
            "data analysis",
            "data science",
            "pandas",
            "csv",
            "dataset",
            "datasets",
            "analytics",
            "data visualization",
            "charts",
            "dashboard",
            "dashboards",
        ],
    ),
    (
        "Documents",
        &[
            "pdf",
            "pdfs",
            "docx",
            "word document",
            "word documents",
            "pptx",
            "powerpoint",
            "slides",
            "xlsx",
            "spreadsheet",
            "spreadsheets",
            "excel",
        ],
    ),
    (
        "Documentation",
        &["documentation", "readme", "changelog", "=docs"],
    ),
    (
        "Writing",
        &[
            "=writing",
            "copywriting",
            "blog",
            "article",
            "articles",
            "proofread",
        ],
    ),
    (
        "Marketing",
        &["marketing", "seo", "social media", "newsletter", "ad copy"],
    ),
    ("Research", &["=research", "citations", "literature review"]),
    (
        "Images",
        &["image", "images", "photo", "photos", "illustration", "svg"],
    ),
    ("Video", &["video", "videos", "ffmpeg", "remotion"]),
    ("Audio", &["audio", "music", "speech", "podcast"]),
    (
        "Automation",
        &[
            "automation",
            "automate",
            "automates",
            "web scraping",
            "scraper",
        ],
    ),
    (
        "Productivity",
        &[
            "calendar",
            "email",
            "emails",
            "gmail",
            "notion",
            "slack",
            "jira",
            "project management",
        ],
    ),
    (
        "Blockchain",
        &[
            "blockchain",
            "solidity",
            "smart contract",
            "smart contracts",
            "ethereum",
            "solana",
            "web3",
            "algorand",
        ],
    ),
    (
        "Finance",
        &["finance", "financial", "accounting", "invoice", "invoices"],
    ),
    (
        "Embedded",
        &["firmware", "embedded", "arduino", "raspberry pi"],
    ),
];

/// Lower-case words between single spaces, with a space at both ends.
fn words(text: &str) -> String {
    let spaced = text
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "+#".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect::<String>();
    format!(
        " {} ",
        spaced.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// Tags for a skill: those its author declared, then those its name and description suggest.
/// The category is used when nothing else fits.
pub(crate) fn suggest_tags(
    name: &str,
    description: &str,
    category: &str,
    declared: &[String],
) -> Vec<String> {
    let (name, description) = (words(name), words(description));
    let has = |text: &str, word: &str| text.contains(&format!(" {word} "));
    let mut found = VOCABULARY
        .iter()
        .filter_map(|(tag, keywords)| {
            let score: usize = keywords
                .iter()
                .map(|keyword| match keyword.strip_prefix('=') {
                    Some(keyword) => 4 * usize::from(has(&name, keyword)),
                    None => {
                        4 * usize::from(has(&name, keyword))
                            + usize::from(has(&description, keyword))
                    }
                })
                .sum();
            (score > 0).then_some((score, *tag))
        })
        .collect::<Vec<_>>();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));

    let mut tags: Vec<String> = Vec::new();
    let mut add = |tag: &str| {
        let tag = tag.trim().trim_start_matches('#').trim();
        // `code-review` by one author and `Code review` by another are the same tag.
        let key = words(tag);
        let tag = VOCABULARY
            .iter()
            .map(|(known, _)| *known)
            .find(|known| words(known) == key)
            .unwrap_or(tag);
        let fits =
            !tag.is_empty() && tag.chars().count() <= 32 && !tag.chars().any(char::is_control);
        if fits && !tags.iter().any(|known| words(known) == key) {
            tags.push(tag.to_string());
        }
    };
    declared.iter().take(MAX_DECLARED).for_each(|tag| add(tag));
    found
        .iter()
        .take(MAX_SUGGESTED)
        .for_each(|(_, tag)| add(tag));
    if declared.is_empty() && found.is_empty() && category != "General" {
        add(category);
    }
    tags
}

/// From now on the tags of this skill are only changed by the user.
pub(crate) fn mark_tagged(conn: &Connection, folder: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO auto_tagged(skill_folder) VALUES (?1)",
        [folder],
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

/// A skill that is added again later is tagged again.
pub(crate) fn forget_tagged(conn: &Connection, folder: &str) -> Result<(), String> {
    conn.execute("DELETE FROM auto_tagged WHERE skill_folder=?1", [folder])
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Saves the suggested tags of library skills that were not tagged yet, next to the tags
/// the user gave them. `skills` still have the suggestions from reading their files.
pub(crate) fn tag_new_skills(conn: &mut Connection, skills: &[Skill]) -> Result<(), String> {
    let tagged = {
        let mut statement = conn
            .prepare("SELECT skill_folder FROM auto_tagged")
            .map_err(|error| error.to_string())?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<HashSet<String>, _>>()
            .map_err(|error| error.to_string())?
    };
    // Without a suggestion the skill stays open: its text may not be written yet.
    let new = skills
        .iter()
        .map(|skill| (folder_key(Path::new(&skill.path)), &skill.tags))
        .filter(|(folder, tags)| !tags.is_empty() && !tagged.contains(folder))
        .collect::<Vec<_>>();
    if new.is_empty() {
        return Ok(());
    }
    let given = skill_tags(conn)?;
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    for (folder, tags) in new {
        let room = 20usize.saturating_sub(given.get(&folder).map_or(0, Vec::len));
        for tag in tags.iter().take(room) {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO skill_tags(skill_folder, tag) VALUES (?1, ?2)",
                    params![folder, tag],
                )
                .map_err(|error| error.to_string())?;
        }
        mark_tagged(&transaction, &folder)?;
    }
    transaction.commit().map_err(|error| error.to_string())
}
