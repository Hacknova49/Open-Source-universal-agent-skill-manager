//! Sharing a group without its files: a code that lists where its skills are on GitHub.
//!
//! A code comes from someone else. It only says what to download; every skill is inspected
//! and shown for review like any other, and nothing is installed by reading a code.

use super::sources::{download_github_archive, github_repo_parts};
use super::*;

const MAX_CODE: usize = 20_000;
const MAX_SKILLS: usize = 100;
const MAX_REPOSITORIES: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShareCode {
    pub(crate) code: String,
    pub(crate) included: usize,
    /// Skills without a known GitHub source.
    pub(crate) left_out: Vec<String>,
    /// Skills the user changed; the code leads to the version without these changes.
    pub(crate) edited: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SharedPreview {
    pub(crate) skills: Vec<StagedSkill>,
    /// Skills of the code that could not be downloaded, and why.
    pub(crate) problems: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SharedRepository {
    pub(crate) owner: String,
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) folders: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SharedGroup {
    pub(crate) name: String,
    pub(crate) repositories: Vec<SharedRepository>,
}

/// Readable on purpose, so people see what they pass on:
/// `uasm://group?name=Web&from=acme/skills&ref=main&skill=skills/testing`.
pub(crate) fn write_code(group: &SharedGroup) -> String {
    let mut url = reqwest::Url::parse("uasm://group").expect("a valid address");
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("name", &group.name);
        for repository in &group.repositories {
            query.append_pair("from", &format!("{}/{}", repository.owner, repository.name));
            if !repository.reference.is_empty() {
                query.append_pair("ref", &repository.reference);
            }
            for folder in &repository.folders {
                query.append_pair("skill", folder);
            }
        }
    }
    url.to_string()
}

pub(crate) fn read_code(code: &str) -> Result<SharedGroup, String> {
    let invalid = || "This is not a complete share code. Copy the whole code and try again.";
    let code = code.trim();
    if code.len() > MAX_CODE {
        return Err("This share code is too long".into());
    }
    let url = reqwest::Url::parse(code).map_err(|_| invalid())?;
    if url.scheme() != "uasm" || url.host_str() != Some("group") {
        return Err(invalid().into());
    }
    let mut name = None;
    let mut repositories: Vec<SharedRepository> = Vec::new();
    for (key, value) in url.query_pairs() {
        match (key.as_ref(), repositories.last_mut()) {
            ("name", _) => name = Some(value.to_string()),
            ("from", _) => {
                let page = format!("https://github.com/{value}");
                let (owner, repository) = github_repo_parts(&page)?;
                if page != format!("https://github.com/{owner}/{repository}") {
                    return Err(invalid().into());
                }
                repositories.push(SharedRepository {
                    owner,
                    name: repository,
                    reference: String::new(),
                    folders: Vec::new(),
                });
            }
            ("ref", Some(repository)) => repository.reference = value.to_string(),
            ("skill", Some(repository)) => {
                let plain = value.is_empty() || value.split('/').all(projects::is_plain_name);
                if !plain {
                    return Err("The share code contains an invalid folder name".into());
                }
                if !repository.folders.contains(&value.to_string()) {
                    repository.folders.push(value.to_string());
                }
            }
            // Something a later version adds.
            _ => {}
        }
    }
    let skills = repositories
        .iter()
        .map(|repository| repository.folders.len())
        .sum::<usize>();
    if skills == 0 {
        return Err(invalid().into());
    }
    if skills > MAX_SKILLS || repositories.len() > MAX_REPOSITORIES {
        return Err(format!(
            "The share code lists too many skills; the limit is {MAX_SKILLS} skills from {MAX_REPOSITORIES} repositories"
        ));
    }
    let name = presets::chosen_group(name.as_deref())?
        .ok_or_else(invalid)?
        .to_string();
    Ok(SharedGroup { name, repositories })
}

#[tauri::command(async)]
pub(crate) fn share_group(id: i64) -> Result<ShareCode, String> {
    let group = presets::get_groups()?
        .into_iter()
        .find(|group| group.id == id)
        .ok_or_else(|| "This group no longer exists".to_string())?;
    let storage =
        storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
    let origins = skill_origins(&db()?)?;
    let mut shared = SharedGroup {
        name: group.name,
        repositories: Vec::new(),
    };
    let (mut included, mut left_out, mut edited) = (0, Vec::new(), Vec::new());
    for skill in scan_central_skills(&skills_root(&storage))? {
        if !group.skill_ids.contains(&skill.id) {
            continue;
        }
        let Some((origin, hash)) = origins.get(&skill.id) else {
            left_out.push(skill.name);
            continue;
        };
        if directory_hash(Path::new(&skill.path))? != *hash {
            edited.push(skill.name);
        }
        included += 1;
        let known = shared.repositories.iter_mut().find(|repository| {
            (&repository.owner, &repository.name, &repository.reference)
                == (&origin.owner, &origin.repository, &origin.reference)
        });
        match known {
            Some(repository) => repository.folders.push(origin.folder.clone()),
            None => shared.repositories.push(SharedRepository {
                owner: origin.owner.clone(),
                name: origin.repository.clone(),
                reference: origin.reference.clone(),
                folders: vec![origin.folder.clone()],
            }),
        }
    }
    if included == 0 {
        return Err("UASM knows no GitHub source for the skills of this group. Share it as a ZIP file instead.".into());
    }
    let code = write_code(&shared);
    // For example when there are too many skills: better to hear it here than at a friend's.
    read_code(&code).map_err(|error| format!("{error}. Share it as a ZIP file instead."))?;
    Ok(ShareCode {
        code,
        included,
        left_out,
        edited,
    })
}

/// Downloads and inspects the skills of a share code for review.
#[tauri::command(async)]
pub(crate) fn preview_shared_group(code: String) -> Result<SharedPreview, String> {
    stage_shared_group(&read_code(&code)?, download_github_archive)
}

pub(crate) fn stage_shared_group(
    group: &SharedGroup,
    download: impl Fn(&str, &str, &[String]) -> Result<Vec<u8>, String>,
) -> Result<SharedPreview, String> {
    let mut problems = Vec::new();
    let skills = with_staging_folder(|folder| {
        let mut skills = Vec::new();
        for (index, repository) in group.repositories.iter().enumerate() {
            let label = format!("{}/{}", repository.owner, repository.name);
            // Two sources can have the same repository name.
            let root = folder.join(format!("{}-{index}", repository.name));
            let staged = stage_repository(repository, &root, &download).and_then(|found| {
                let (staged, missing) = found;
                problems.extend(missing.iter().map(|name| {
                    format!("{name}: it is no longer in {label}, or could not be read")
                }));
                let origin = updates::Origin {
                    owner: repository.owner.clone(),
                    repository: repository.name.clone(),
                    reference: repository.reference.clone(),
                    folder: String::new(),
                };
                note_staged_origin(&staged, &origin)?;
                Ok(staged)
            });
            match staged {
                Ok(staged) => skills.extend(staged),
                Err(error) => problems.push(format!("{label}: {error}")),
            }
        }
        if skills.is_empty() {
            return Err(format!(
                "No skill of the group could be downloaded.\n{}",
                problems.join("\n")
            ));
        }
        for item in &mut skills {
            item.group = Some(group.name.clone());
        }
        Ok(skills)
    })?;
    Ok(SharedPreview { skills, problems })
}

/// Stages the listed skills of one repository. Also returns the folders without a skill.
fn stage_repository(
    repository: &SharedRepository,
    root: &Path,
    download: impl Fn(&str, &str, &[String]) -> Result<Vec<u8>, String>,
) -> Result<(Vec<StagedSkill>, Vec<String>), String> {
    let reference = repository
        .reference
        .split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let bytes = download(&repository.owner, &repository.name, &reference)?;
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    extract_zip_archive(&bytes, root, true)?;
    let mut missing = Vec::new();
    let mut directories = Vec::new();
    for folder in &repository.folders {
        let directory = folder
            .split('/')
            .filter(|part| !part.is_empty())
            .fold(root.to_path_buf(), |path, part| path.join(part));
        if directory.join("SKILL.md").is_file() {
            directories.push(directory);
        } else {
            missing.push(folder.clone());
        }
    }
    let staged = in_parallel("inspect", &directories, |directory| {
        Ok(match read_skill_metadata(directory) {
            Some(skill) => Some(StagedSkill {
                skill,
                security_report: inspect_skill_path(directory)?,
                group: None,
            }),
            None => None,
        })
    })?;
    for (directory, item) in directories.iter().zip(&staged) {
        if item.is_none() {
            missing.push(text_of(directory.file_name()));
        }
    }
    Ok((staged.into_iter().flatten().collect(), missing))
}

fn text_of(name: Option<&std::ffi::OsStr>) -> String {
    name.unwrap_or_default().to_string_lossy().to_string()
}
