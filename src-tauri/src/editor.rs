//! Creating skills from a form, and editing the instructions of library skills.

use super::*;

/// Larger instruction files are not opened, so the window stays responsive.
const MAX_DOCUMENT_BYTES: u64 = 1_048_576;
const MAX_LISTED_FILES: usize = 500;

/// Stands in a new skill until the user writes the steps. The health report looks for it.
pub(crate) const TEMPLATE_STEP: &str = "Replace this line with the first step.";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillFile {
    /// Path inside the skill folder, with forward slashes.
    pub(crate) name: String,
    pub(crate) bytes: u64,
}

/// A skill opened in the editor.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillDocument {
    pub(crate) skill_id: String,
    pub(crate) skill_name: String,
    pub(crate) path: String,
    pub(crate) text: String,
    /// Identifies the version on disk, so a change made by another program is noticed.
    pub(crate) hash: String,
    /// The other files of the skill.
    pub(crate) files: Vec<SkillFile>,
    /// Where the replaced version is kept, after saving a change.
    pub(crate) backup_path: Option<String>,
    /// The new inspection, after creating a skill or saving a change.
    pub(crate) security_report: Option<SecurityReport>,
    /// Problems with bringing the change to the connected agents.
    pub(crate) warnings: Vec<String>,
}

fn nonce() -> Result<u128, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .map_err(|error| error.to_string())
}

/// Lists at most `limit` files of a skill. Links are left out and never followed.
pub(crate) fn skill_files(root: &Path, limit: usize) -> Vec<SkillFile> {
    let mut files = Vec::new();
    let mut pending = vec![(root.to_path_buf(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if metadata.is_dir() {
                pending.push((entry.path(), format!("{name}/")));
            } else if files.len() < limit {
                files.push(SkillFile {
                    name,
                    bytes: metadata.len(),
                });
            } else {
                pending.clear();
                break;
            }
        }
    }
    files.sort_by_key(|file| file.name.to_lowercase());
    files
}

/// Finds a library skill whose SKILL.md may be changed: a normal file in a folder that is
/// really inside the library, and not reached through a link.
fn editable_skill(storage: &Path, skill_id: &str) -> Result<Skill, String> {
    let root = skills_root(storage);
    let skill = scan_directory(&root)
        .into_iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| "The selected skill is not in the library".to_string())?;
    let folder = Path::new(&skill.path);
    let inside = match (folder.canonicalize(), root.canonicalize()) {
        (Ok(folder), Ok(root)) => folder != root && folder.starts_with(root),
        _ => false,
    };
    let regular = fs::symlink_metadata(folder.join("SKILL.md"))
        .is_ok_and(|metadata| metadata.file_type().is_file());
    if !inside || !regular {
        return Err("Only skills that are stored in the library can be edited".into());
    }
    Ok(skill)
}

fn read_raw(file: &Path) -> Result<String, String> {
    let size = fs::metadata(file).map_err(|error| error.to_string())?.len();
    if size > MAX_DOCUMENT_BYTES {
        return Err("SKILL.md is larger than 1 MB. Edit it in another program.".into());
    }
    let bytes = fs::read(file).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|_| {
        "SKILL.md is not saved as UTF-8 text. Convert it in another program before editing it here."
            .to_string()
    })
}

fn text_hash(raw: &str) -> String {
    format!("{:x}-{}", simple_hash(raw), raw.len())
}

/// Text fields only know `\n`, so the file's own line endings are put back when saving.
fn without_file_format(raw: &str) -> String {
    raw.strip_prefix('\u{feff}')
        .unwrap_or(raw)
        .replace("\r\n", "\n")
}

fn with_file_format(text: &str, raw: &str) -> String {
    let mut contents = text.replace("\r\n", "\n");
    if raw.contains("\r\n") {
        contents = contents.replace('\n', "\r\n");
    }
    if raw.starts_with('\u{feff}') && !contents.starts_with('\u{feff}') {
        contents.insert(0, '\u{feff}');
    }
    contents
}

fn document(folder: &Path, raw: &str) -> Result<SkillDocument, String> {
    let skill =
        read_skill_metadata(folder).ok_or_else(|| "The skill could not be read".to_string())?;
    let mut files = skill_files(folder, MAX_LISTED_FILES);
    files.retain(|file| !file.name.eq_ignore_ascii_case("SKILL.md"));
    Ok(SkillDocument {
        skill_id: skill.id,
        skill_name: skill.name,
        path: skill.path,
        text: without_file_format(raw),
        hash: text_hash(raw),
        files,
        backup_path: None,
        security_report: None,
        warnings: Vec::new(),
    })
}

/// Brings a change to the connected agents. The caller holds the library lock.
fn share_change() -> Vec<String> {
    match reconcile_locked(SETTLE) {
        Ok(report) => report.problems,
        Err(error) => vec![error],
    }
}

/// Inspects a changed skill. A report about the old text must not stay behind.
fn inspect_again(document: &mut SkillDocument) {
    let inspected = inspect_skill_path(Path::new(&document.path))
        .and_then(|report| persist_security_report(&report).map(|()| report));
    match inspected {
        Ok(report) => document.security_report = Some(report),
        Err(error) => {
            document
                .warnings
                .push(format!("The skill could not be inspected again: {error}"));
            let forgotten = db().and_then(|conn| {
                conn.execute(
                    "DELETE FROM security_reports WHERE skill_id=?1",
                    [&document.skill_id],
                )
                .map_err(|error| error.to_string())
            });
            if let Err(error) = forgotten {
                eprintln!("{error}");
            }
        }
    }
}

/// Opens the instructions of a library skill for editing.
#[tauri::command(async)]
pub(crate) fn open_skill_document(skill_id: String) -> Result<SkillDocument, String> {
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let skill = editable_skill(&storage, &skill_id)?;
    let folder = Path::new(&skill.path);
    document(folder, &read_raw(&folder.join("SKILL.md"))?)
}

/// Saves the instructions if the file is still the version with this hash. The replaced
/// version is kept in `Backups`, and connected agents get the new one at once.
#[tauri::command(async)]
pub(crate) fn save_skill_document(
    skill_id: String,
    text: String,
    hash: String,
) -> Result<SkillDocument, String> {
    if text.trim().is_empty() {
        return Err("SKILL.md cannot be empty".into());
    }
    let mut saved = {
        let _guard = lock_library();
        let storage =
            storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
        let skill = editable_skill(&storage, &skill_id)?;
        let folder = Path::new(&skill.path);
        let file = folder.join("SKILL.md");
        let raw = read_raw(&file)?;
        if text_hash(&raw) != hash {
            return Err("SKILL.md was changed by another program after you opened it. Copy your text, load the new version, and add your changes to it.".into());
        }
        let contents = with_file_format(&text, &raw);
        if contents.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err("SKILL.md can be at most 1 MB".into());
        }
        if contents == raw {
            return document(folder, &raw);
        }
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let stamp = nonce()?;
        // The skill's name is repeated, so Restore finds a skill folder in the backup.
        let backup = storage.join("Backups").join(format!("{name}-{stamp}"));
        let kept = backup.join(name.as_ref());
        fs::create_dir_all(&kept)
            .and_then(|()| fs::copy(&file, kept.join("SKILL.md")))
            .map_err(|error| format!("The old version could not be kept in Backups: {error}"))?;
        let staging = storage.join("Cache").join(format!("edit-{stamp}"));
        let staged = staging.join("SKILL.md");
        let written = fs::create_dir_all(&staging)
            .and_then(|()| fs::write(&staged, &contents))
            .and_then(|()| fs::rename(&staged, &file));
        let _ = fs::remove_dir_all(&staging);
        if let Err(error) = written {
            // The skill still has this version, so the copy is not needed.
            let _ = fs::remove_dir_all(&backup);
            return Err(format!("SKILL.md could not be saved: {error}"));
        }
        let warnings = share_change();
        let mut saved = document(folder, &contents)?;
        saved.backup_path = Some(backup.to_string_lossy().to_string());
        saved.warnings = warnings;
        saved
    };
    record_activity("edit", &format!("Edited {}", saved.skill_name));
    inspect_again(&mut saved);
    Ok(saved)
}

/// Text for one line of frontmatter: no line breaks and no characters YAML refuses.
fn one_line(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{fffe}' | '\u{ffff}'))
        .collect()
}

/// Single quotes keep every other character as it is; only the quote itself is doubled.
fn yaml_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Agents choose a skill by its description, so it says what the skill does and when.
fn full_description(what: &str, when: &str) -> String {
    let lower = when.to_lowercase();
    let when = if lower.starts_with("use ") {
        when.to_string()
    } else if lower.starts_with("when ") || lower.starts_with("whenever ") {
        let (word, rest) = when.split_once(' ').unwrap_or((when, ""));
        format!("Use {} {rest}", word.to_lowercase())
    } else {
        format!("Use when {when}")
    };
    let stop = if what.ends_with(['.', '!', '?', '。']) {
        ""
    } else {
        "."
    };
    format!("{what}{stop} {when}")
}

fn title(name: &str) -> String {
    let words = name.replace('-', " ");
    let mut characters = words.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => words,
    }
}

fn new_skill_text(
    name: &str,
    what: &str,
    when: &str,
    instructions: &str,
    category: &str,
) -> Result<String, String> {
    let description = full_description(what, when);
    if description.chars().count() > 1024 {
        return Err("The description and \"when to use it\" can have at most 1,024 characters together. Move details to the instructions.".into());
    }
    let mut text = format!(
        "---\nname: {}\ndescription: {}\n",
        yaml_quoted(name),
        yaml_quoted(&description)
    );
    if !category.is_empty() {
        text.push_str(&format!(
            "metadata:\n  category: {}\n",
            yaml_quoted(category)
        ));
    }
    text.push_str("---\n\n");
    let instructions = instructions.replace("\r\n", "\n");
    let instructions = instructions.trim();
    if !instructions.starts_with('#') {
        text.push_str(&format!("# {}\n\n", title(name)));
    }
    if instructions.is_empty() {
        text.push_str(&format!("{what}\n\n## Steps\n\n1. {TEMPLATE_STEP}\n"));
    } else {
        text.push_str(instructions);
        text.push('\n');
    }
    if text.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err("The instructions can be at most 1 MB".into());
    }
    Ok(text)
}

/// Creates a skill in the library and opens it. Connected agents get it at once.
#[tauri::command(async)]
pub(crate) fn create_skill(
    name: String,
    description: String,
    when_to_use: String,
    instructions: String,
    category: String,
) -> Result<SkillDocument, String> {
    let what = one_line(&description);
    let when = one_line(&when_to_use);
    let category = one_line(&category);
    if what.is_empty() || when.is_empty() {
        return Err("Describe what the skill does and when an agent should use it".into());
    }
    if category.chars().count() > 48 {
        return Err("Category names must be at most 48 characters".into());
    }
    // Agents expect lower-case words joined by hyphens, the same as the folder name.
    let wanted = safe_destination_name(&name.replace(['.', '_'], "-"));
    if wanted.is_empty() {
        return Err("Enter a name with at least one letter or number".into());
    }
    if wanted.chars().count() > 64 {
        return Err("The name can have at most 64 characters".into());
    }
    let mut created = {
        let _guard = lock_library();
        let storage =
            storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
        let root = skills_root(&storage);
        let destination = new_skill_destination(&root, &wanted)?;
        let name = destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if name.chars().count() > 64 {
            return Err("The name can have at most 64 characters".into());
        }
        // Also in a category folder: an agent's folder can show only one of the two.
        let taken = scan_directory(&root).iter().any(|skill| {
            folder_key(Path::new(&skill.path)) == name || skill.name.to_lowercase() == name
        });
        if taken {
            return Err(format!(
                "A skill named \"{name}\" is already in the library"
            ));
        }
        let contents = new_skill_text(&name, &what, &when, &instructions, &category)?;
        let staging = storage.join("Cache").join(format!("create-{}", nonce()?));
        let staged = staging.join(&name);
        let written = fs::create_dir_all(&staged)
            .and_then(|()| fs::write(staged.join("SKILL.md"), &contents))
            .and_then(|()| fs::rename(&staged, &destination));
        let _ = fs::remove_dir_all(&staging);
        written.map_err(|error| format!("The skill could not be created: {error}"))?;
        let mut created = document(&destination, &contents)?;
        created.warnings = forget_earlier_skill(&destination, &created.skill_id)
            .err()
            .into_iter()
            .chain(share_change())
            .collect();
        created
    };
    record_activity("edit", &format!("Created {}", created.skill_name));
    inspect_again(&mut created);
    Ok(created)
}

/// Settings of a deleted skill that had the same folder must not apply to the new one.
fn forget_earlier_skill(folder: &Path, skill_id: &str) -> Result<(), String> {
    let conn = db()?;
    let key = folder_key(folder);
    for (statement, value) in [
        (
            "DELETE FROM global_exclusions WHERE skill_folder=?1",
            key.as_str(),
        ),
        (
            "DELETE FROM skill_category_overrides WHERE skill_id=?1",
            skill_id,
        ),
        ("DELETE FROM skill_origins WHERE skill_id=?1", skill_id),
    ] {
        conn.execute(statement, [value])
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
