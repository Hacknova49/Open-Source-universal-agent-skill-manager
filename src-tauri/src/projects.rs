//! Skills that live inside a code project, such as `<project>/.claude/skills`.
//!
//! A project is committed to Git and shared, so its skills are always real copies, never
//! links into the library. UASM writes only to the folders in `PROJECT_FOLDERS` and to the
//! team list, and it does not follow links it finds in a project.

use super::sources::github_repo_parts;
use super::*;

pub(crate) const TABLES: &str = "CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
 );";

/// The team list in the project's top folder.
pub(crate) const TEAM_FILE: &str = "uasm-skills.json";

/// Folders in a project that agents search for skills, with the agents that read them.
const PROJECT_FOLDERS: &[(&str, &[&str])] = &[
    (
        ".agents/skills",
        &[
            "codex",
            "gemini",
            "copilot",
            "cursor",
            "opencode",
            "antigravity",
            "cline",
            "amp",
            "goose",
        ],
    ),
    (".claude/skills", &["claude"]),
    (".github/skills", &["copilot"]),
    (".cursor/skills", &["cursor"]),
    (".windsurf/skills", &["windsurf"]),
    (".gemini/skills", &["gemini"]),
    (".opencode/skills", &["opencode"]),
    (".kiro/skills", &["kiro"]),
    (".trae/skills", &["trae"]),
    (".roo/skills", &["roo"]),
    (".kilocode/skills", &["kilo"]),
    (".junie/skills", &["junie"]),
    (".qwen/skills", &["qwen"]),
    (".factory/skills", &["droid"]),
    (".augment/skills", &["augment"]),
    (".continue/skills", &["continue"]),
    (".codebuddy/skills", &["codebuddy"]),
    (".iflow/skills", &["iflow"]),
    (".grok/skills", &["grok"]),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Project {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) path: String,
    /// The folder cannot be found, for example because its drive is disconnected.
    pub(crate) missing: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectFolder {
    /// Relative to the project, with forward slashes.
    pub(crate) path: String,
    pub(crate) agent_ids: Vec<String>,
    pub(crate) exists: bool,
    /// Why UASM does not use this folder.
    pub(crate) problem: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectSkill {
    pub(crate) name: String,
    pub(crate) description: String,
    /// The project skill folder that holds it, such as `.claude/skills`.
    pub(crate) folder: String,
    pub(crate) directory: String,
    pub(crate) path: String,
    /// "same", "different", "project" (not in the library), "linked", or "unreadable".
    pub(crate) status: String,
    pub(crate) detail: String,
    pub(crate) library_skill_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamSkillStatus {
    pub(crate) name: String,
    pub(crate) folder: String,
    pub(crate) targets: Vec<String>,
    pub(crate) missing_targets: Vec<String>,
    /// "installed", "library" (can be copied), "github" (can be previewed), "unavailable",
    /// or "invalid".
    pub(crate) status: String,
    pub(crate) detail: String,
    pub(crate) library_skill_id: Option<String>,
    /// The GitHub repository, as `owner/repository`.
    pub(crate) source: Option<String>,
    pub(crate) link: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TeamList {
    pub(crate) error: Option<String>,
    pub(crate) skills: Vec<TeamSkillStatus>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectTechnology {
    pub(crate) name: String,
    /// The project file that shows it.
    pub(crate) file: String,
    pub(crate) search_term: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectSuggestion {
    pub(crate) skill_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectDetails {
    pub(crate) project: Project,
    pub(crate) folders: Vec<ProjectFolder>,
    pub(crate) skills: Vec<ProjectSkill>,
    pub(crate) team: Option<TeamList>,
    pub(crate) technologies: Vec<ProjectTechnology>,
    pub(crate) suggestions: Vec<ProjectSuggestion>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectResult {
    pub(crate) details: ProjectDetails,
    pub(crate) changed: usize,
    /// What was left alone, and why.
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectSkillReview {
    pub(crate) name: String,
    pub(crate) folder: String,
    pub(crate) directory: String,
    pub(crate) in_library: bool,
    /// Identifies the reviewed version, so no other version can be saved instead.
    pub(crate) hash: String,
    /// How the project version differs from the library: "added", "removed" or "changed".
    pub(crate) files: Vec<(String, String)>,
    pub(crate) security_report: SecurityReport,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TeamManifest {
    version: u32,
    skills: Vec<TeamSkill>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TeamSkill {
    name: String,
    folder: String,
    targets: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    github: Option<TeamSource>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TeamSource {
    /// `owner/repository`.
    repository: String,
    /// Branch, tag or commit as written in a GitHub link; empty for the default branch.
    #[serde(default)]
    reference: String,
    #[serde(default)]
    folder: String,
}

fn nonce() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

fn io_error(error: std::io::Error) -> String {
    error.to_string()
}

/// One file or folder name, without anything that leads to another place.
pub(crate) fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let single = matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    );
    single
        && name.len() <= 255
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

/// Folders that start with a dot belong to the agent, not to the user.
fn is_skill_folder_name(name: &str) -> bool {
    is_plain_name(name) && !name.starts_with('.')
}

/// The library, read once per command.
struct Library {
    storage: PathBuf,
    folder: PathBuf,
    skills: Vec<Skill>,
    origins: HashMap<String, (updates::Origin, String)>,
}

impl Library {
    fn open() -> Result<Self, String> {
        let storage =
            storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
        let folder = skills_root(&storage);
        Ok(Self {
            skills: scan_central_skills(&folder)?,
            origins: skill_origins(&db()?)?,
            storage,
            folder,
        })
    }

    /// The library skill that a project folder with this name is a copy of.
    fn find(&self, directory: &str) -> Option<&Skill> {
        let name = safe_destination_name(directory);
        let mut names = vec![directory.to_lowercase(), name.clone()];
        // A category folder, such as "Research", makes the library use another name.
        let taken = self.folder.join(&name);
        if !name.is_empty() && taken.is_dir() && !taken.join("SKILL.md").is_file() {
            names.push(format!("{name}-skill"));
        }
        names.iter().find_map(|name| {
            self.skills
                .iter()
                .find(|skill| folder_key(Path::new(&skill.path)) == *name)
        })
    }

    fn comes_from(&self, skill: &Skill, source: &TeamSource) -> bool {
        self.origins.get(&skill.id).is_some_and(|(origin, _)| {
            format!("{}/{}", origin.owner, origin.repository)
                .eq_ignore_ascii_case(&source.repository)
                && origin.folder == source.folder
        })
    }

    /// The library skill for an entry of a team list. Its source is a better sign than its
    /// folder name, which can differ between libraries.
    fn find_listed(&self, entry: &TeamSkill) -> Option<&Skill> {
        entry
            .github
            .as_ref()
            .and_then(|source| {
                self.skills
                    .iter()
                    .find(|skill| self.comes_from(skill, source))
            })
            .or_else(|| self.find(&entry.folder))
    }

    /// A new backup folder for files of this project.
    fn project_backup(&self, root: &Path) -> PathBuf {
        self.storage.join("Backups").join(format!(
            "project-{}-{}",
            safe_destination_name(&project_name(root)),
            nonce()
        ))
    }
}

fn project_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .to_string()
}

/// Checks that a folder can be used as a project, and returns its full path.
fn check_project_folder(folder: &Path) -> Result<PathBuf, String> {
    if !folder.is_absolute() {
        return Err("Choose a project folder".into());
    }
    let root = folder
        .canonicalize()
        .map_err(|_| format!("{} could not be found", folder.display()))?;
    if !root.is_dir() {
        return Err("Choose a folder, not a file".into());
    }
    if root.parent().is_none() {
        return Err("Choose the folder of one project, not a whole drive".into());
    }
    if home_directory()
        .canonicalize()
        .is_ok_and(|home| home.starts_with(&root))
    {
        return Err("Choose the folder of one project, not your home folder. Skills in your home folder are managed in Agents.".into());
    }
    if let Some(storage) = storage_path()?.and_then(|storage| storage.canonicalize().ok()) {
        if root.starts_with(&storage) || storage.starts_with(&root) {
            return Err(
                "A project cannot be inside your skill library, and cannot contain it".into(),
            );
        }
    }
    Ok(PathBuf::from(plain_path(&root.to_string_lossy())))
}

fn project_path(project_id: i64) -> Result<PathBuf, String> {
    db()?
        .query_row(
            "SELECT path FROM projects WHERE id=?1",
            [project_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .map(PathBuf::from)
        .ok_or_else(|| "This project is no longer in the list".to_string())
}

/// The folder of a registered project, checked again: it can have changed since it was
/// added, and the library can have moved.
fn open_project(project_id: i64) -> Result<PathBuf, String> {
    let path = project_path(project_id)?;
    let root = check_project_folder(&path)?;
    let comparable = |path: &Path| {
        let text = path.to_string_lossy().to_string();
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    if comparable(&root) != comparable(&path) {
        return Err(
            "The project folder now leads to another place. Forget the project and add it again."
                .into(),
        );
    }
    Ok(root)
}

fn describe_project(id: i64, path: &Path) -> Project {
    Project {
        id,
        name: project_name(path),
        path: path.to_string_lossy().to_string(),
        missing: !path.is_dir(),
    }
}

/// The full path of a known project skill folder, which may not exist yet. Links on the
/// way are refused, because they can lead out of the project.
fn project_skill_folder(root: &Path, folder: &str) -> Result<PathBuf, String> {
    if !PROJECT_FOLDERS.iter().any(|(known, _)| *known == folder) {
        return Err(format!(
            "\"{folder}\" is not a project skill folder that UASM knows."
        ));
    }
    let mut path = root.to_path_buf();
    for part in folder.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!(
                    "{} is a link. UASM does not follow links in a project.",
                    path.display()
                ));
            }
            Ok(metadata) if !metadata.is_dir() => {
                return Err(format!("{} is not a folder.", path.display()));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(path)
}

/// The full path of a skill that is in the project now.
fn project_skill_path(root: &Path, folder: &str, directory: &str) -> Result<PathBuf, String> {
    if !is_skill_folder_name(directory) {
        return Err("The skill folder name is not valid".into());
    }
    let path = project_skill_folder(root, folder)?.join(directory);
    let has_document =
        fs::symlink_metadata(path.join("SKILL.md")).is_ok_and(|metadata| metadata.is_file());
    if is_link(&path) || !has_document {
        return Err(format!(
            "\"{directory}\" is no longer a skill in {folder} of this project"
        ));
    }
    Ok(path)
}

fn with_unix_lines(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .enumerate()
        .filter(|(index, byte)| **byte != b'\r' || bytes.get(index + 1) != Some(&b'\n'))
        .map(|(_, byte)| *byte)
        .collect()
}

/// Git can change the line endings of a text file on another computer; such a file still
/// has the same content.
fn same_file(left: &Path, right: &Path) -> Result<bool, String> {
    let left = fs::read(left).map_err(io_error)?;
    let right = fs::read(right).map_err(io_error)?;
    if left == right {
        return Ok(true);
    }
    let text = !left.contains(&0) && !right.contains(&0);
    Ok(text && with_unix_lines(&left) == with_unix_lines(&right))
}

/// The files that differ in the project version, compared with the library version.
fn differences(library: &Path, project: &Path) -> Result<Vec<(String, String)>, String> {
    let files = |root: &Path| -> Result<HashMap<String, PathBuf>, String> {
        let mut files = Vec::new();
        collect_zip_files(root, root, "", &mut files).map_err(|_| {
            "This skill contains a link or a file that UASM cannot read, so it is left alone."
                .to_string()
        })?;
        Ok(files.into_iter().collect())
    };
    let (library, project) = (files(library)?, files(project)?);
    let mut changes = Vec::new();
    for (name, path) in &project {
        let change = match library.get(name) {
            None => "added",
            Some(known) => {
                if same_file(known, path)? {
                    continue;
                }
                "changed"
            }
        };
        changes.push((name.clone(), change.to_string()));
    }
    for name in library.keys().filter(|name| !project.contains_key(*name)) {
        changes.push((name.clone(), "removed".to_string()));
    }
    changes.sort();
    Ok(changes)
}

fn read_project_skill(
    path: &Path,
    folder: &str,
    directory: String,
    library: &Library,
) -> Option<ProjectSkill> {
    let mut skill = ProjectSkill {
        name: directory.clone(),
        folder: folder.to_string(),
        directory,
        path: path.to_string_lossy().to_string(),
        ..Default::default()
    };
    if is_link(path) {
        if !path.is_dir() {
            return None;
        }
        skill.status = "linked".into();
        skill.detail = "This is a link to another folder. UASM leaves links alone.".into();
        return Some(skill);
    }
    let document = fs::symlink_metadata(path.join("SKILL.md")).ok()?;
    if document.file_type().is_symlink() {
        skill.status = "unreadable".into();
        skill.detail = "Its SKILL.md is a link. UASM does not follow links in a project.".into();
        return Some(skill);
    }
    if !document.is_file() {
        return None;
    }
    let metadata = read_skill_metadata(path)?;
    skill.name = metadata.name;
    skill.description = metadata.description;
    let known = library.find(&skill.directory);
    skill.library_skill_id = known.map(|known| known.id.clone());
    let status = match known.map(|known| differences(Path::new(&known.path), path)) {
        None => "project",
        Some(Ok(files)) if files.is_empty() => "same",
        Some(Ok(_)) => "different",
        Some(Err(error)) => {
            skill.detail = error;
            "unreadable"
        }
    };
    skill.status = status.into();
    Some(skill)
}

fn read_project(root: &Path, library: &Library) -> (Vec<ProjectFolder>, Vec<ProjectSkill>) {
    let mut folders = Vec::new();
    let mut skills: Vec<ProjectSkill> = Vec::new();
    for (folder, agents) in PROJECT_FOLDERS {
        let path = project_skill_folder(root, folder);
        folders.push(ProjectFolder {
            path: folder.to_string(),
            agent_ids: agents.iter().map(|agent| agent.to_string()).collect(),
            exists: path.as_ref().is_ok_and(|path| path.is_dir()),
            problem: path.as_ref().err().cloned(),
        });
        let Ok(path) = path else {
            continue;
        };
        for entry in fs::read_dir(&path).into_iter().flatten().flatten() {
            let directory = entry.file_name().to_string_lossy().to_string();
            if is_skill_folder_name(&directory) {
                skills.extend(read_project_skill(
                    &entry.path(),
                    folder,
                    directory,
                    library,
                ));
            }
        }
    }
    skills.sort_by_key(|skill| (skill.name.to_lowercase(), skill.folder.clone()));
    (folders, skills)
}

fn project_details(project_id: i64) -> Result<ProjectDetails, String> {
    let project = describe_project(project_id, &project_path(project_id)?);
    if project.missing {
        return Ok(ProjectDetails {
            project,
            ..Default::default()
        });
    }
    let root = open_project(project_id)?;
    let library = Library::open()?;
    let (folders, skills) = read_project(&root, &library);
    let team = match read_team_manifest(&root) {
        Ok(None) => None,
        Ok(Some(manifest)) => Some(TeamList {
            error: None,
            skills: team_skills(&root, &library, manifest),
        }),
        Err(error) => Some(TeamList {
            error: Some(error),
            skills: Vec::new(),
        }),
    };
    let found = find_technologies(&root);
    let suggestions = suggest_skills(&found, &library.skills, &skills);
    let technologies = found
        .into_iter()
        .map(|(technology, file)| ProjectTechnology {
            name: technology.name.into(),
            file,
            search_term: technology.words[0].into(),
        })
        .collect();
    Ok(ProjectDetails {
        project,
        folders,
        skills,
        team,
        technologies,
        suggestions,
    })
}

/// Records what was done, if anything was, and reads the project again.
fn finish(
    project_id: i64,
    changed: usize,
    notes: Vec<String>,
    activity: &str,
) -> Result<ProjectResult, String> {
    if changed > 0 {
        record_activity("project", activity);
    }
    Ok(ProjectResult {
        details: project_details(project_id)?,
        changed,
        notes,
    })
}

#[tauri::command(async)]
pub(crate) fn get_projects() -> Result<Vec<Project>, String> {
    let conn = db()?;
    let mut statement = conn
        .prepare("SELECT id, path FROM projects")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let mut projects = rows
        .into_iter()
        .map(|(id, path)| describe_project(id, Path::new(&path)))
        .collect::<Vec<_>>();
    projects.sort_by_key(|project| (project.name.to_lowercase(), project.path.clone()));
    Ok(projects)
}

#[tauri::command(async)]
pub(crate) fn add_project(path: String) -> Result<Vec<Project>, String> {
    let root = check_project_folder(Path::new(&path))?;
    db()?
        .execute(
            "INSERT OR IGNORE INTO projects(path) VALUES (?1)",
            [root.to_string_lossy().to_string()],
        )
        .map_err(|error| error.to_string())?;
    get_projects()
}

/// Takes a project off the list. Its files are left alone.
#[tauri::command(async)]
pub(crate) fn forget_project(project_id: i64) -> Result<Vec<Project>, String> {
    db()?
        .execute("DELETE FROM projects WHERE id=?1", [project_id])
        .map_err(|error| error.to_string())?;
    get_projects()
}

#[tauri::command(async)]
pub(crate) fn get_project(project_id: i64) -> Result<ProjectDetails, String> {
    project_details(project_id)
}

fn copy_verified(source: &Path, destination: &Path) -> Result<(), String> {
    copy_directory(source, destination)?;
    if directory_hash(source)? != directory_hash(destination)? {
        return Err("The copy could not be verified".into());
    }
    Ok(())
}

/// Puts a skill back after a failure. If even that fails, the text says where it is.
fn put_back(moved: &Path, original: &Path, error: String) -> String {
    match fs::rename(moved, original) {
        Ok(()) => error,
        Err(_) => format!("{error}. The skill is now at {}", moved.display()),
    }
}

/// Moves a project skill to `aside`, next to it, and copies it to `backup`, which can be on
/// another drive. When this succeeds, `aside` can be deleted.
fn take_out(skill: &Path, aside: &Path, backup: &Path) -> Result<(), String> {
    fs::create_dir_all(aside.parent().unwrap_or(aside)).map_err(io_error)?;
    fs::rename(skill, aside).map_err(|error| {
        format!("The skill folder is in use; close programs that use it and try again ({error})")
    })?;
    copy_verified(aside, backup).map_err(|error| {
        let _ = fs::remove_dir_all(backup);
        put_back(aside, skill, error)
    })
}

/// A temporary folder on the project's drive, outside the folder that agents search.
fn work_folder(skill: &Path) -> Result<PathBuf, String> {
    skill
        .parent()
        .and_then(Path::parent)
        .map(|folder| folder.join(format!(".uasm-{}", nonce())))
        .ok_or_else(|| "The skill folder is not valid".to_string())
}

/// Puts a copy of `source` at `target`. A version that is already there goes to `backup`.
fn place_in_project(source: &Path, target: &Path, backup: &Path) -> Result<(), String> {
    let work = work_folder(target)?;
    let (incoming, outgoing) = (work.join("new"), work.join("old"));
    fs::create_dir_all(target.parent().unwrap_or(target)).map_err(io_error)?;
    let placed = copy_verified(source, &incoming).and_then(|()| {
        let replaces = fs::symlink_metadata(target).is_ok();
        if replaces {
            take_out(target, &outgoing, backup)?;
        }
        fs::rename(&incoming, target).map_err(|error| {
            if replaces {
                put_back(&outgoing, target, error.to_string())
            } else {
                error.to_string()
            }
        })
    });
    let _ = fs::remove_dir_all(&incoming);
    if placed.is_ok() {
        let _ = fs::remove_dir_all(&outgoing);
    }
    // This deletes only an empty folder.
    let _ = fs::remove_dir(&work);
    placed
}

/// Copies library skills into project folders. A skill that is already there is not touched.
#[tauri::command(async)]
pub(crate) fn add_skills_to_project(
    project_id: i64,
    skill_ids: Vec<String>,
    folders: Vec<String>,
) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let library = Library::open()?;
    if skill_ids.is_empty() || folders.is_empty() {
        return Err("Choose at least one skill and one project folder".into());
    }
    let mut targets = Vec::new();
    for folder in &folders {
        let path = project_skill_folder(&root, folder)?;
        for skill_id in &skill_ids {
            let skill = library
                .skills
                .iter()
                .find(|skill| skill.id == *skill_id)
                .ok_or_else(|| "A selected skill is not in the library".to_string())?;
            let name = Path::new(&skill.path).file_name().unwrap_or_default();
            targets.push((skill, folder, path.join(name), name));
        }
    }
    let backup = library.project_backup(&root);
    let mut added: Vec<&str> = Vec::new();
    let mut notes = Vec::new();
    for (skill, folder, target, name) in targets {
        let source = Path::new(&skill.path);
        if fs::symlink_metadata(&target).is_ok() {
            let same = !is_link(&target)
                && differences(source, &target).is_ok_and(|files| files.is_empty());
            if !same {
                notes.push(format!(
                    "{folder} already has another version of \"{}\"; it was left unchanged.",
                    skill.name
                ));
            }
            continue;
        }
        match place_in_project(source, &target, &backup.join(name)) {
            Ok(()) => added.push(&skill.name),
            Err(error) => notes.push(format!(
                "\"{}\" was not added to {folder}: {error}",
                skill.name
            )),
        }
    }
    let changed = added.len();
    // A skill that went to several folders is named once.
    added.sort();
    added.dedup();
    let activity = format!("Added {} to {}", added.join(", "), project_name(&root));
    finish(project_id, changed, notes, &activity)
}

/// Shows how a project skill differs from the library and inspects it, before it is saved
/// to the library or replaced.
#[tauri::command(async)]
pub(crate) fn review_project_skill(
    project_id: i64,
    folder: String,
    directory: String,
) -> Result<ProjectSkillReview, String> {
    let root = open_project(project_id)?;
    let path = project_skill_path(&root, &folder, &directory)?;
    let library = Library::open()?;
    let known = library.find(&directory);
    let hash = directory_hash(&path)?;
    let files = match known {
        Some(known) => differences(Path::new(&known.path), &path)?,
        None => Vec::new(),
    };
    let security_report = inspect_skill_path(&path)?;
    Ok(ProjectSkillReview {
        name: security_report.skill_name.clone(),
        folder,
        directory,
        in_library: known.is_some(),
        hash,
        files,
        security_report,
    })
}

/// Replaces a project skill with the library version.
#[tauri::command(async)]
pub(crate) fn update_project_skill(
    project_id: i64,
    folder: String,
    directory: String,
) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let target = project_skill_path(&root, &folder, &directory)?;
    let library = Library::open()?;
    let skill = library
        .find(&directory)
        .ok_or_else(|| "This skill is not in the library".to_string())?;
    let backup = library.project_backup(&root).join(&directory);
    place_in_project(Path::new(&skill.path), &target, &backup)
        .map_err(|error| format!("Could not update \"{}\": {error}", skill.name))?;
    let activity = format!("Updated {} in {}", skill.name, project_name(&root));
    finish(project_id, 1, Vec::new(), &activity)
}

/// Copies a reviewed project skill into the library, which shares it with connected agents.
/// The library version it replaces is kept in `Backups`.
#[tauri::command(async)]
pub(crate) fn save_project_skill_to_library(
    project_id: i64,
    folder: String,
    directory: String,
    reviewed_hash: String,
) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let source = project_skill_path(&root, &folder, &directory)?;
    let library = Library::open()?;
    let known = library.find(&directory);
    let destination = match known {
        Some(known) => PathBuf::from(&known.path),
        None => new_skill_destination(&library.folder, &directory)?,
    };
    let name = destination.file_name().unwrap_or_default();
    let stamp = nonce();
    let staging = library
        .storage
        .join("Cache")
        .join(format!("project-{stamp}"));
    let staged = staging.join(name);
    let saved = copy_directory(&source, &staged).and_then(|()| {
        if directory_hash(&staged)? != reviewed_hash {
            return Err("it changed since you reviewed it; review it again".to_string());
        }
        if known.is_none() {
            return fs::rename(&staged, &destination).map_err(io_error);
        }
        let backups = library
            .storage
            .join("Backups")
            .join(format!("library-{stamp}"));
        let backup = backups.join(name);
        fs::create_dir_all(&backups).map_err(io_error)?;
        fs::rename(&destination, &backup).map_err(io_error)?;
        fs::rename(&staged, &destination)
            .map_err(|error| put_back(&backup, &destination, error.to_string()))
    });
    let _ = fs::remove_dir_all(&staging);
    saved.map_err(|error| format!("Could not save \"{directory}\" to the library: {error}"))?;
    // The skill is saved; a problem from here on must not look like a failure to save it.
    if let Err(error) =
        inspect_skill_path(&destination).and_then(|report| persist_security_report(&report))
    {
        eprintln!("{error}");
    }
    if let Err(error) = reconcile_locked(SETTLE) {
        eprintln!("{error}");
    }
    let activity = format!(
        "Saved {directory} from {} to the library",
        project_name(&root)
    );
    finish(project_id, 1, Vec::new(), &activity)
}

/// Removes a skill from the project. It is kept in the library's `Backups`.
#[tauri::command(async)]
pub(crate) fn remove_project_skill(
    project_id: i64,
    folder: String,
    directory: String,
) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let skill = project_skill_path(&root, &folder, &directory)?;
    let backup = Library::open()?.project_backup(&root).join(&directory);
    let work = work_folder(&skill)?;
    let aside = work.join("old");
    let removed = take_out(&skill, &aside, &backup);
    if removed.is_ok() {
        let _ = fs::remove_dir_all(&aside);
    }
    let _ = fs::remove_dir(&work);
    removed.map_err(|error| format!("Could not remove \"{directory}\": {error}"))?;
    let activity = format!("Removed {directory} from {}", project_name(&root));
    finish(project_id, 1, Vec::new(), &activity)
}

/// Reads the team list. It comes from other people, so nothing in it is trusted yet.
fn read_team_manifest(root: &Path) -> Result<Option<TeamManifest>, String> {
    const MAX_BYTES: u64 = 256 * 1024;
    const MAX_SKILLS: usize = 500;
    let path = root.join(TEAM_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(format!(
            "{TEAM_FILE} is not a normal file, or it is too large."
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes))
        .map_err(io_error)?;
    let text = String::from_utf8_lossy(&bytes);
    let manifest: TeamManifest = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| {
            format!("{TEAM_FILE} is damaged. Correct it, or delete it and save a new list.")
        })?;
    if manifest.version != 1 || manifest.skills.len() > MAX_SKILLS {
        return Err(format!(
            "{TEAM_FILE} was made by a newer version of UASM, or it lists too many skills."
        ));
    }
    Ok(Some(manifest))
}

/// The GitHub page of a listed skill, built only from checked parts.
fn github_link(source: &TeamSource) -> Result<String, String> {
    let invalid = || "Its GitHub source in the team list is not valid.".to_string();
    let page = format!("https://github.com/{}", source.repository);
    let (owner, repository) = github_repo_parts(&page).map_err(|_| invalid())?;
    if page != format!("https://github.com/{owner}/{repository}") {
        return Err(invalid());
    }
    let mut parts = Vec::new();
    for part in source.reference.split('/').filter(|part| !part.is_empty()) {
        let part = percent_encoding::percent_decode_str(part)
            .decode_utf8()
            .map_err(|_| invalid())?;
        parts.push(part.to_string());
    }
    if parts.is_empty() && !source.folder.is_empty() {
        // GitHub's name for the newest commit of the default branch.
        parts.push("HEAD".to_string());
    }
    parts.extend(
        source
            .folder
            .split('/')
            .filter(|part| !part.is_empty())
            .map(str::to_string),
    );
    if parts.len() > 20 || !parts.iter().all(|part| is_plain_name(part)) {
        return Err(invalid());
    }
    let mut url = reqwest::Url::parse(&page).map_err(|_| invalid())?;
    if !parts.is_empty() {
        let mut segments = url.path_segments_mut().map_err(|()| invalid())?;
        segments.push("tree");
        segments.extend(&parts);
    }
    Ok(url.to_string())
}

fn team_skill_status(root: &Path, library: &Library, entry: TeamSkill) -> TeamSkillStatus {
    let mut item = TeamSkillStatus {
        name: entry
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect(),
        folder: entry.folder.clone(),
        ..Default::default()
    };
    if !is_skill_folder_name(&entry.folder) {
        item.status = "invalid".into();
        item.detail = "Its folder name in the team list is not valid.".into();
        return item;
    }
    let mut notes = Vec::new();
    for target in &entry.targets {
        if item.targets.contains(target) {
            continue;
        }
        match project_skill_folder(root, target) {
            Ok(path) => {
                item.targets.push(target.clone());
                if fs::symlink_metadata(path.join(&entry.folder)).is_err() {
                    item.missing_targets.push(target.clone());
                }
            }
            Err(error) => notes.push(error),
        }
    }
    if let Some(source) = &entry.github {
        match github_link(source) {
            Ok(link) => {
                item.source = Some(source.repository.clone());
                item.link = Some(link);
            }
            Err(error) => notes.push(error),
        }
    }
    let known = library.find_listed(&entry);
    item.library_skill_id = known.map(|skill| skill.id.clone());
    let status = if item.targets.is_empty() {
        "invalid"
    } else if item.missing_targets.is_empty() {
        "installed"
    } else if known.is_some() {
        "library"
    } else if item.link.is_some() {
        "github"
    } else {
        "unavailable"
    };
    item.status = status.into();
    if let (Some(skill), Some(source)) = (known, &entry.github) {
        if status == "library" && !library.comes_from(skill, source) {
            notes.push(
                "Your library has a skill with this name, but not from this source.".to_string(),
            );
        }
    }
    item.detail = notes.join(" ");
    item
}

fn team_skills(root: &Path, library: &Library, manifest: TeamManifest) -> Vec<TeamSkillStatus> {
    manifest
        .skills
        .into_iter()
        .map(|entry| team_skill_status(root, library, entry))
        .collect()
}

/// Writes the list of the project's skills, so other people can install the same ones.
#[tauri::command(async)]
pub(crate) fn write_team_manifest(project_id: i64) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let library = Library::open()?;
    let previous = read_team_manifest(&root)?
        .map(|manifest| manifest.skills)
        .unwrap_or_default();
    let mut skills: Vec<TeamSkill> = Vec::new();
    for skill in read_project(&root, &library).1 {
        if !["same", "different", "project"].contains(&skill.status.as_str()) {
            continue;
        }
        if let Some(entry) = skills
            .iter_mut()
            .find(|entry| entry.folder == skill.directory)
        {
            entry.targets.push(skill.folder);
            continue;
        }
        let known = skill
            .library_skill_id
            .as_ref()
            .and_then(|id| library.origins.get(id))
            .map(|(origin, _)| TeamSource {
                repository: format!("{}/{}", origin.owner, origin.repository),
                reference: origin.reference.clone(),
                folder: origin.folder.clone(),
            });
        // This library may not know a source that a colleague's library knew.
        let listed = previous
            .iter()
            .find(|entry| entry.folder == skill.directory)
            .and_then(|entry| entry.github.clone())
            .filter(|source| github_link(source).is_ok());
        let github = if skill.status == "same" {
            known.or(listed)
        } else {
            listed.or(known)
        };
        skills.push(TeamSkill {
            name: skill.name,
            folder: skill.directory,
            targets: vec![skill.folder],
            github,
        });
    }
    if skills.is_empty() {
        return Err("Add skills to the project first; there is nothing to list yet".into());
    }
    // A fixed order keeps the changes in Git small.
    skills.sort_by(|left, right| left.folder.cmp(&right.folder));
    for skill in &mut skills {
        skill.targets.sort();
    }
    let mut bytes = serde_json::to_vec_pretty(&TeamManifest { version: 1, skills })
        .map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    let path = root.join(TEAM_FILE);
    let activity = format!("Saved the team list of {}", project_name(&root));
    if path.is_file() {
        let current = fs::read(&path).map_err(io_error)?;
        if with_unix_lines(&current) == bytes {
            return finish(project_id, 0, Vec::new(), &activity);
        }
        let backup = library.project_backup(&root);
        fs::create_dir_all(&backup).map_err(io_error)?;
        fs::write(backup.join(TEAM_FILE), &current).map_err(io_error)?;
    }
    let staged = root.join(format!(".{TEAM_FILE}.{}", nonce()));
    fs::write(&staged, &bytes)
        .and_then(|()| fs::rename(&staged, &path))
        .map_err(|error| {
            let _ = fs::remove_file(&staged);
            format!("Could not save {TEAM_FILE}: {error}")
        })?;
    finish(project_id, 1, Vec::new(), &activity)
}

/// Copies the listed skills that the library has into the project. Skills that must come
/// from GitHub are only reported; the user reviews each one before it is installed.
#[tauri::command(async)]
pub(crate) fn install_team_skills(project_id: i64) -> Result<ProjectResult, String> {
    let _guard = lock_library();
    let root = open_project(project_id)?;
    let library = Library::open()?;
    let manifest =
        read_team_manifest(&root)?.ok_or_else(|| format!("This project has no {TEAM_FILE} yet"))?;
    let backup = library.project_backup(&root);
    let mut changed = 0;
    let mut notes = Vec::new();
    for item in team_skills(&root, &library, manifest) {
        if item.status != "library" {
            continue;
        }
        let Some(source) = library
            .skills
            .iter()
            .find(|skill| item.library_skill_id.as_ref() == Some(&skill.id))
        else {
            continue;
        };
        for folder in &item.missing_targets {
            let placed = project_skill_folder(&root, folder).and_then(|path| {
                place_in_project(
                    Path::new(&source.path),
                    &path.join(&item.folder),
                    &backup.join(&item.folder),
                )
            });
            match placed {
                Ok(()) => changed += 1,
                Err(error) => notes.push(format!(
                    "\"{}\" was not added to {folder}: {error}",
                    item.name
                )),
            }
        }
    }
    let activity = format!("Added skills of the team list to {}", project_name(&root));
    finish(project_id, changed, notes, &activity)
}

/// Something a project is made with, and how to recognize it.
struct Technology {
    name: &'static str,
    /// Project files that can show it, as written in `PROJECT_FILES`.
    files: &'static [&'static str],
    /// Packages that show it, in lower case. Without any, the file itself is enough.
    packages: &'static [&'static str],
    /// How skill names write it, in lower case. The first one is the search term.
    words: &'static [&'static str],
    /// How descriptions write it. Upper and lower case count, because many names are also
    /// ordinary words.
    mentions: &'static [&'static str],
}

const fn technology(
    name: &'static str,
    files: &'static [&'static str],
    packages: &'static [&'static str],
    words: &'static [&'static str],
    mentions: &'static [&'static str],
) -> Technology {
    Technology {
        name,
        files,
        packages,
        words,
        mentions,
    }
}

/// The only project files that are read, in lower case. A name that starts with a dot is a
/// file ending.
const PROJECT_FILES: &[&str] = &[
    "package.json",
    "tsconfig.json",
    "cargo.toml",
    "requirements.txt",
    "pyproject.toml",
    "go.mod",
    "dockerfile",
    ".csproj",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "composer.json",
    "gemfile",
];
const NODE: &[&str] = &["package.json"];
const RUST: &[&str] = &["cargo.toml"];
const PYTHON: &[&str] = &["requirements.txt", "pyproject.toml"];
const JAVA: &[&str] = &["pom.xml", "build.gradle", "build.gradle.kts"];

/// Frameworks come first: they say more about a project than its language.
#[rustfmt::skip]
const TECHNOLOGIES: &[Technology] = &[
    technology("Next.js", NODE, &["next"], &["nextjs", "next-js", "next.js"], &["Next.js"]),
    technology("React Native", NODE, &["react-native"], &["react-native", "react native"], &["React Native"]),
    technology("Expo", NODE, &["expo"], &["expo"], &["Expo"]),
    technology("React", NODE, &["react"], &["react"], &["React"]),
    technology("Nuxt", NODE, &["nuxt"], &["nuxt"], &["Nuxt"]),
    technology("Vue", NODE, &["vue"], &["vue"], &["Vue"]),
    technology("Svelte", NODE, &["svelte"], &["svelte"], &["Svelte", "SvelteKit"]),
    technology("Angular", NODE, &["@angular/core"], &["angular"], &["Angular"]),
    technology("Astro", NODE, &["astro"], &["astro"], &["Astro"]),
    technology("NestJS", NODE, &["@nestjs/core"], &["nestjs"], &["NestJS"]),
    technology("Express", NODE, &["express"], &["express"], &["Express.js"]),
    technology("Electron", NODE, &["electron"], &["electron"], &["Electron"]),
    technology("Tauri", &["package.json", "cargo.toml"], &["@tauri-apps/api", "tauri"], &["tauri"], &["Tauri"]),
    technology("Three.js", NODE, &["three"], &["threejs", "three.js"], &["Three.js"]),
    technology("Tailwind CSS", NODE, &["tailwindcss"], &["tailwind", "tailwindcss"], &["Tailwind"]),
    technology("Prisma", NODE, &["prisma", "@prisma/client"], &["prisma"], &["Prisma"]),
    technology("Playwright", NODE, &["@playwright/test", "playwright"], &["playwright"], &["Playwright"]),
    technology("Cypress", NODE, &["cypress"], &["cypress"], &["Cypress"]),
    technology("Vitest", NODE, &["vitest"], &["vitest"], &["Vitest"]),
    technology("Jest", NODE, &["jest"], &["jest"], &["Jest"]),
    technology("Axum", RUST, &["axum"], &["axum"], &["Axum"]),
    technology("Bevy", RUST, &["bevy"], &["bevy"], &["Bevy"]),
    technology("Django", PYTHON, &["django"], &["django"], &["Django"]),
    technology("FastAPI", PYTHON, &["fastapi"], &["fastapi"], &["FastAPI"]),
    technology("Flask", PYTHON, &["flask"], &["flask"], &["Flask"]),
    technology("PyTorch", PYTHON, &["torch"], &["pytorch"], &["PyTorch"]),
    technology("TensorFlow", PYTHON, &["tensorflow"], &["tensorflow"], &["TensorFlow"]),
    technology("pandas", PYTHON, &["pandas"], &["pandas"], &["pandas", "Pandas"]),
    technology("pytest", PYTHON, &["pytest"], &["pytest"], &["pytest", "Pytest"]),
    technology("Gin", &["go.mod"], &["github.com/gin-gonic/gin"], &["gin"], &["Gin"]),
    technology("Spring Boot", JAVA, &["org.springframework.boot"], &["spring-boot", "spring boot", "springboot"], &["Spring Boot"]),
    technology("Android", JAVA, &["com.android.application", "com.android.library"], &["android"], &["Android"]),
    technology("Kotlin", JAVA, &["kotlin", "org.jetbrains.kotlin"], &["kotlin"], &["Kotlin"]),
    technology("ASP.NET Core", &[".csproj"], &["microsoft.net.sdk.web"], &["aspnet", "asp.net"], &["ASP.NET"]),
    technology("Laravel", &["composer.json"], &["laravel/framework"], &["laravel"], &["Laravel"]),
    technology("Symfony", &["composer.json"], &["symfony/framework-bundle"], &["symfony"], &["Symfony"]),
    technology("Ruby on Rails", &["gemfile"], &["rails"], &["rails"], &["Rails"]),
    technology("Docker", &["dockerfile"], &[], &["docker"], &["Docker", "Dockerfile"]),
    technology("TypeScript", &["tsconfig.json"], &[], &["typescript"], &["TypeScript"]),
    technology("Rust", RUST, &[], &["rust"], &["Rust"]),
    technology("Python", PYTHON, &[], &["python"], &["Python"]),
    technology("Go", &["go.mod"], &[], &["golang", "go"], &["Golang"]),
    technology(".NET", &[".csproj"], &[], &["dotnet", "csharp"], &[".NET", "C#"]),
    technology("Java", JAVA, &[], &["java"], &["Java"]),
    technology("PHP", &["composer.json"], &[], &["php"], &["PHP"]),
    technology("Ruby", &["gemfile"], &[], &["ruby"], &["Ruby"]),
    technology("Node.js", NODE, &[], &["nodejs", "node.js"], &["Node.js"]),
];

/// Whether `word` occurs on its own. Letters, digits and the characters in `joining` next to
/// it make it part of a longer word.
fn contains_word(text: &str, word: &str, joining: &str) -> bool {
    let joins = |c: char| c.is_alphanumeric() || joining.contains(c);
    text.match_indices(word).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + word.len()..].chars().next();
        !before.is_some_and(joins) && !after.is_some_and(joins)
    })
}

/// The package names in a JSON project file, one per line.
fn json_packages(text: &str) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'));
    let Ok(value) = parsed else {
        return String::new();
    };
    let mut packages: Vec<String> = Vec::new();
    for key in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "require",
        "require-dev",
    ] {
        if let Some(group) = value.get(key).and_then(serde_json::Value::as_object) {
            packages.extend(group.keys().cloned());
        }
    }
    packages.join("\n")
}

/// Finds out what a project is made with, from known files in its top folder only.
fn find_technologies(root: &Path) -> Vec<(&'static Technology, String)> {
    const MAX_BYTES: u64 = 512 * 1024;
    // The kind of file, its name, and its package names or text in lower case.
    let mut files: Vec<(&'static str, String, String)> = Vec::new();
    for entry in fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .take(5_000)
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let kind = PROJECT_FILES
            .iter()
            .copied()
            .find(|kind| lower == *kind || (kind.starts_with('.') && lower.ends_with(*kind)));
        let Some(kind) = kind else {
            continue;
        };
        // A link is not a file here, so it is never followed.
        if !entry.file_type().is_ok_and(|entry| entry.is_file()) {
            continue;
        }
        let mut bytes = Vec::new();
        // A file that is too large still shows the language of the project.
        if entry
            .metadata()
            .is_ok_and(|metadata| metadata.len() <= MAX_BYTES)
        {
            let _ = fs::File::open(entry.path())
                .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes));
        }
        let text = String::from_utf8_lossy(&bytes);
        let text = if kind.ends_with(".json") {
            json_packages(&text)
        } else {
            text.lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
        };
        files.push((kind, name, text.to_lowercase()));
    }
    files.sort();
    let shows = |technology: &Technology, kind: &'static str, text: &str| {
        technology.files.contains(&kind)
            && (technology.packages.is_empty()
                || technology
                    .packages
                    .iter()
                    .any(|package| contains_word(text, package, "-_/@")))
    };
    TECHNOLOGIES
        .iter()
        .filter_map(|technology| {
            let (_, name, _) = files
                .iter()
                .find(|(kind, _, text)| shows(technology, *kind, text))?;
            Some((technology, name.clone()))
        })
        .collect()
}

/// Library skills that fit the project and are not in it yet.
fn suggest_skills(
    technologies: &[(&'static Technology, String)],
    library: &[Skill],
    project: &[ProjectSkill],
) -> Vec<ProjectSuggestion> {
    const MAX_SUGGESTIONS: usize = 12;
    let mut suggestions: Vec<ProjectSuggestion> = Vec::new();
    for (technology, file) in technologies {
        for skill in library {
            let known = project
                .iter()
                .any(|item| item.library_skill_id.as_ref() == Some(&skill.id))
                || suggestions.iter().any(|item| item.skill_id == skill.id);
            if known {
                continue;
            }
            let names = [
                skill.name.to_lowercase(),
                folder_key(Path::new(&skill.path)),
            ];
            let named = technology
                .words
                .iter()
                .any(|word| names.iter().any(|name| contains_word(name, word, "")));
            let mentioned = technology
                .mentions
                .iter()
                .any(|word| contains_word(&skill.description, word, ""));
            if named || mentioned {
                suggestions.push(ProjectSuggestion {
                    skill_id: skill.id.clone(),
                    name: skill.name.clone(),
                    description: skill.description.clone(),
                    reason: format!("This project uses {} ({file})", technology.name),
                });
            }
        }
    }
    suggestions.truncate(MAX_SUGGESTIONS);
    suggestions
}
