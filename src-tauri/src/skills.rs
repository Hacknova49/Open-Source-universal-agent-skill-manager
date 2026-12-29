//! Reading skill folders and their metadata.

use super::*;

pub(crate) fn read_skill_metadata(dir: &Path) -> Option<Skill> {
    let skill_file = dir.join("SKILL.md");
    if !dir.is_dir() {
        return None;
    }
    let folder_name = dir.file_name()?.to_string_lossy().to_string();
    // The metadata is at the start, so a huge file is not read whole.
    let mut bytes = Vec::new();
    if let Ok(file) = fs::File::open(&skill_file) {
        let _ = file.take(1024 * 1024).read_to_end(&mut bytes);
    }
    let text = String::from_utf8_lossy(&bytes);
    let (frontmatter, body) = split_frontmatter(&text);
    let mut name = folder_name;
    let mut description = String::new();
    let mut category = "General".to_string();
    let mut version = None;
    let mut author = None;
    let mut compatibility = Vec::new();
    let mut dependencies = Vec::new();
    let mut declared_tags = Vec::new();

    for field in frontmatter_fields(&frontmatter) {
        match field.key {
            "name" => {
                if let Some(value) = field.text() {
                    name = value;
                }
            }
            "description" => description = field.text().unwrap_or_default(),
            "category" => category = field.text().unwrap_or(category),
            "version" => version = field.text(),
            "author" => author = field.text(),
            "compatibility" | "agents" => compatibility.extend(field.list()),
            "dependencies" => dependencies.extend(field.list()),
            "tags" | "keywords" => declared_tags.extend(field.list()),
            // The skill format allows extra details in a nested `metadata` map.
            "metadata" => {
                for nested in frontmatter_fields(&dedent(&field.continuation)) {
                    match nested.key {
                        "category" => category = nested.text().unwrap_or(category),
                        "version" => version = version.or(nested.text()),
                        "author" => author = author.or(nested.text()),
                        "compatibility" | "agents" => compatibility.extend(nested.list()),
                        "dependencies" => dependencies.extend(nested.list()),
                        "tags" | "keywords" => declared_tags.extend(nested.list()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    if description.is_empty() {
        description = body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with(['#', '-']))
            .unwrap_or("No description provided")
            .to_string();
    }

    let id = format!("{:x}", simple_hash(&dir.to_string_lossy()));
    let tags = tagging::suggest_tags(&name, &description, &category, &declared_tags);
    Some(Skill {
        id,
        name,
        description,
        category,
        path: dir.to_string_lossy().to_string(),
        source: "Local".to_string(),
        version,
        author,
        compatibility,
        dependencies,
        tags,
    })
}

/// Splits a SKILL.md file into its frontmatter lines and the text after them.
pub(crate) fn split_frontmatter(text: &str) -> (Vec<&str>, &str) {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == "---") else {
        return (Vec::new(), text);
    };
    let mut offset = first.len();
    let mut frontmatter = Vec::new();
    for line in lines {
        offset += line.len();
        if line.trim_end() == "---" {
            return (frontmatter, &text[offset..]);
        }
        frontmatter.push(line.trim_end());
    }
    (Vec::new(), text)
}

pub(crate) struct FrontmatterField<'a> {
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
    /// Lines that belong to this key: indented lines, and list items at any indentation.
    pub(crate) continuation: Vec<&'a str>,
}

impl FrontmatterField<'_> {
    pub(crate) fn text(&self) -> Option<String> {
        let continued = self
            .continuation
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty());
        let text = if self.value.starts_with(['>', '|']) {
            continued.collect::<Vec<_>>().join(" ")
        } else {
            let joined = std::iter::once(self.value)
                .chain(continued)
                .collect::<Vec<_>>()
                .join(" ");
            yaml_scalar(&joined)
        };
        (!text.is_empty()).then_some(text)
    }

    pub(crate) fn list(&self) -> Vec<String> {
        let items = self
            .continuation
            .iter()
            .filter_map(|line| line.trim().strip_prefix("- "))
            .map(yaml_scalar)
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>();
        if items.is_empty() {
            self.text()
                .map(|text| parse_metadata_list(&text))
                .unwrap_or_default()
        } else {
            items
        }
    }
}

/// Reads the unindented `key: value` pairs, so text inside a value is never taken for a key.
pub(crate) fn frontmatter_fields<'a>(lines: &[&'a str]) -> Vec<FrontmatterField<'a>> {
    let mut fields: Vec<FrontmatterField<'a>> = Vec::new();
    for &line in lines {
        if line.is_empty() || line.starts_with([' ', '\t']) || line.starts_with("- ") {
            if let Some(field) = fields.last_mut() {
                field.continuation.push(line);
            }
        } else if let Some((key, value)) = line.split_once(':') {
            if !line.starts_with('#') {
                fields.push(FrontmatterField {
                    key: key.trim(),
                    value: value.trim(),
                    continuation: Vec::new(),
                });
            }
        }
    }
    fields
}

pub(crate) fn dedent<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let common = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent(line))
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(common..).unwrap_or_default())
        .collect()
}

/// Removes matching quotes, or a trailing comment from an unquoted value.
pub(crate) fn yaml_scalar(value: &str) -> String {
    let value = value.trim();
    for quote in ['"', '\''] {
        let Some(rest) = value.strip_prefix(quote) else {
            continue;
        };
        let mut text = String::new();
        let mut characters = rest.char_indices().peekable();
        while let Some((index, character)) = characters.next() {
            let next = characters.peek().map(|(_, next)| *next);
            if quote == '"' && character == '\\' && matches!(next, Some('"' | '\\')) {
                text.extend(characters.next().map(|(_, escaped)| escaped));
            } else if quote == '\'' && character == quote && next == Some(quote) {
                text.push(quote);
                characters.next();
            } else if character == quote {
                let after = rest[index + 1..].trim_start();
                if after.is_empty() || after.starts_with('#') {
                    return text;
                }
                break;
            } else {
                text.push(character);
            }
        }
        return value.to_string();
    }
    if value.starts_with('#') {
        return String::new();
    }
    value
        .split(" #")
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub(crate) fn exact_version(spec: &str) -> Option<&str> {
    let version = spec.trim().trim_start_matches('=').trim();
    (version.starts_with(|c: char| c.is_ascii_digit())
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
        && version.split('.').count() >= 3)
        .then_some(version)
}

pub(crate) fn parse_metadata_list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|item| item.trim().trim_matches('"').trim_matches('\''))
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn simple_hash(value: &str) -> u64 {
    value.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x100000001b3)
    })
}

pub(crate) fn directory_hash(root: &Path) -> Result<String, String> {
    fn collect(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
        for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "Cannot synchronize a skill containing a symbolic link: {}",
                    path.display()
                ));
            }
            if metadata.is_dir() {
                collect(root, &path, files)?;
            } else {
                files.push(
                    path.strip_prefix(root)
                        .map_err(|error| error.to_string())?
                        .to_path_buf(),
                );
            }
        }
        Ok(())
    }

    let root_metadata = fs::symlink_metadata(root).map_err(|error| error.to_string())?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(format!("Expected a regular directory: {}", root.display()));
    }
    let mut files = Vec::new();
    collect(root, root, &mut files)?;
    files.sort();
    let mut hash = 0xcbf29ce484222325u64;
    for relative in files {
        for byte in relative.to_string_lossy().bytes().chain([0]) {
            hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
        }
        let mut file = fs::File::open(root.join(relative)).map_err(|error| error.to_string())?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read =
                std::io::Read::read(&mut file, &mut buffer).map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }
            for byte in &buffer[..read] {
                hash = (hash ^ *byte as u64).wrapping_mul(0x100000001b3);
            }
        }
    }
    Ok(format!("{hash:x}"))
}

/// Removes the `\\?\` prefix that Windows canonicalization adds. Agents cannot open such a
/// path once it is written with forward slashes.
pub(crate) fn plain_path(path: &str) -> String {
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    path.strip_prefix(r"\\?\")
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
        .unwrap_or(path)
        .to_string()
}

pub(crate) fn scan_directory(root: &Path) -> Vec<Skill> {
    let mut skills = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.join("SKILL.md").exists() {
                    if let Some(skill) = read_skill_metadata(&path) {
                        skills.push(skill);
                    }
                } else if let Ok(nested) = fs::read_dir(&path) {
                    for child in nested.flatten() {
                        if child.path().is_dir() && child.path().join("SKILL.md").exists() {
                            if let Some(skill) = read_skill_metadata(&child.path()) {
                                skills.push(skill);
                            }
                        }
                    }
                }
            }
        }
    }
    skills.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    skills
}

pub(crate) fn scan_central_skills(root: &Path) -> Result<Vec<Skill>, String> {
    let mut skills = scan_directory(root);
    let mut conn = db()?;
    // Tags are a convenience, so a problem with them must not hide the library.
    if let Err(error) = tagging::tag_new_skills(&mut conn, &skills) {
        eprintln!("Could not tag new skills: {error}");
    }
    let mut statement = conn
        .prepare("SELECT skill_id, category FROM skill_category_overrides")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| error.to_string())?;
    let categories = rows
        .collect::<Result<HashMap<_, _>, _>>()
        .map_err(|error| error.to_string())?;
    let origins = skill_origins(&conn)?;
    let mut tags = skill_tags(&conn)?;
    for skill in &mut skills {
        skill.tags = tags
            .remove(&folder_key(Path::new(&skill.path)))
            .unwrap_or_default();
        if let Some((origin, _)) = origins.get(&skill.id) {
            skill.source = format!("github.com/{}/{}", origin.owner, origin.repository);
        }
        if let Some(category) = categories.get(&skill.id) {
            skill.category = category.clone();
        }
    }
    Ok(skills)
}

pub(crate) fn copy_directory(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let source_path = entry.path();
        let metadata = fs::symlink_metadata(&source_path).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "Skill contains a symbolic link that cannot be safely copied: {}",
                source_path.display()
            ));
        }
        let destination_path = destination.join(entry.file_name());
        if metadata.is_dir() {
            copy_directory(&source_path, &destination_path)?;
        } else {
            fs::copy(&source_path, &destination_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn safe_destination_name(skill_name: &str) -> String {
    let mut result = skill_name
        .chars()
        .map(|c| {
            let invisible = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            let allowed = if c.is_ascii() {
                c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'
            } else {
                !c.is_whitespace() && !c.is_control() && !invisible
            };
            if allowed { c } else { '-' }
        })
        .collect::<String>();
    while result.contains("--") {
        result = result.replace("--", "-");
    }
    let mut result = result.trim_matches(['-', '.']).to_lowercase();
    // Device names are invalid folder names on Windows, and a "skills" folder would be
    // mistaken for the library root.
    let stem = result.split('.').next().unwrap_or_default();
    let numbered_device = ["com", "lpt"].iter().any(|device| {
        stem.strip_prefix(device)
            .is_some_and(|number| number.len() == 1 && number.as_bytes()[0].is_ascii_digit())
    });
    if numbered_device || ["con", "prn", "aux", "nul"].contains(&stem) || result == "skills" {
        result = format!("skill-{result}");
    }
    result
}

/// Picks the folder for a new skill. A folder that is not a skill, such as the built-in
/// "Research" category, does not block a skill with the same name.
pub(crate) fn new_skill_destination(library: &Path, skill_name: &str) -> Result<PathBuf, String> {
    let name = safe_destination_name(skill_name);
    if name.is_empty() {
        return Err("Skill name cannot be used as a storage folder name".into());
    }
    for candidate in [name.clone(), format!("{name}-skill")] {
        let destination = library.join(candidate);
        if !destination.exists() {
            return Ok(destination);
        }
        if destination.join("SKILL.md").is_file() {
            break;
        }
    }
    Err(format!(
        "A skill named '{skill_name}' already exists in central storage"
    ))
}
