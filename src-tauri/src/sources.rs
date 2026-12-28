//! Downloading skills from GitHub and the web.

use super::*;

pub(crate) fn builtin_sources() -> Vec<SkillSource> {
    vec![
        SkillSource {
            id: "skill-buddy".into(),
            name: "Skill Buddy".into(),
            url: "https://github.com/konnga/skill-buddy".into(),
            description: "Community repository for reusable agent skills.".into(),
            category: "Community".into(),
            built_in: true,
        },
        SkillSource {
            id: "skills-registry".into(),
            name: "Skills Registry".into(),
            url: "https://github.com/nikships/skills-registry".into(),
            description: "Community-maintained collection and registry of agent skills.".into(),
            category: "Community".into(),
            built_in: true,
        },
        SkillSource {
            id: "skills-tree".into(),
            name: "Skills Tree".into(),
            url: "https://github.com/SamoTech/skills-tree".into(),
            description: "Browse a tree of agent skill collections.".into(),
            category: "Community".into(),
            built_in: true,
        },
        SkillSource {
            id: "skillsregistry-net".into(),
            name: "Skills Registry Directory".into(),
            url: "https://skillsregistry.net/".into(),
            description: "Public directory for discovering agent skills.".into(),
            category: "Directory".into(),
            built_in: true,
        },
    ]
}

pub(crate) fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(address) => {
            let [a, b, c, _] = address.octets();
            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_unspecified()
                || address.is_broadcast()
                || address.is_multicast()
                || a == 0
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 192 && b == 0)
                || (a == 192 && b == 0 && c == 2)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && (b == 18 || b == 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113)
        }
        IpAddr::V6(address) => {
            let segments = address.segments();
            address.is_loopback()
                || address.is_unique_local()
                || address.is_unicast_link_local()
                || address.is_unspecified()
                || address.is_multicast()
                || (segments[0] & 0xe000) != 0x2000
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
                || (segments[0] == 0x2001 && (segments[1] == 0x0010 || segments[1] == 0x0020))
                || segments[0] == 0x2002
        }
    }
}

pub(crate) fn resolve_public_https_host(
    url: &reqwest::Url,
) -> Result<(String, Vec<SocketAddr>), String> {
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err("Remote skill archives must use HTTPS and include a valid host".into());
    }
    if url.username() != "" || url.password().is_some() {
        return Err("Credentials must not be embedded in archive URLs".into());
    }
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_matches(&['[', ']'][..])
        .to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return Err("Local URLs cannot be used as remote skill archives".into());
    }
    let port = url.port_or_known_default().unwrap_or(443);
    let addresses = if let Ok(ip) = host.parse::<IpAddr>() {
        vec![SocketAddr::new(ip, port)]
    } else {
        (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|error| format!("Could not resolve archive host: {error}"))?
            .collect::<Vec<_>>()
    };
    if addresses.is_empty()
        || addresses
            .iter()
            .any(|address| is_non_public_ip(address.ip()))
    {
        return Err("Archive hosts must resolve only to public IP addresses".into());
    }
    Ok((host, addresses))
}

pub(crate) fn download_https_archive(
    url: &str,
    max_bytes: u64,
    user_agent: &str,
    bearer_token: Option<&str>,
    show_progress: bool,
) -> Result<Vec<u8>, String> {
    let mut current =
        reqwest::Url::parse(url).map_err(|error| format!("Invalid archive URL: {error}"))?;
    let (initial_host, initial_port) = {
        let (host, _) = resolve_public_https_host(&current)?;
        (host, current.port_or_known_default().unwrap_or(443))
    };

    for redirect_number in 0..=5 {
        let (host, addresses) = resolve_public_https_host(&current)?;
        let port = current.port_or_known_default().unwrap_or(443);
        let mut builder = Client::builder()
            .user_agent(user_agent)
            .timeout(std::time::Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none());
        if host.parse::<IpAddr>().is_err() {
            builder = builder.resolve_to_addrs(&host, &addresses);
        }
        let client = builder.build().map_err(|error| error.to_string())?;
        let mut request = client.get(current.clone());
        if host == initial_host && port == initial_port {
            if let Some(token) = bearer_token {
                request = request.bearer_auth(token);
            }
        }
        let response = request
            .send()
            .map_err(|error| format!("Could not download archive: {error}"))?;
        if response.status().is_redirection() {
            if redirect_number == 5 {
                return Err("Archive URL redirected too many times".into());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Archive redirect did not include a valid location".to_string())?;
            current = current
                .join(location)
                .map_err(|error| format!("Archive redirect URL is invalid: {error}"))?;
            continue;
        }
        if !response.status().is_success() {
            return Err(format!(
                "Archive server returned status {}",
                response.status()
            ));
        }
        if response
            .content_length()
            .is_some_and(|size| size > max_bytes)
        {
            return Err("Archive exceeds the 50 MB download safety limit".into());
        }
        let mut progress =
            show_progress.then(|| Progress::new("download", response.content_length()));
        let mut limited = response.take(max_bytes + 1);
        let mut bytes = Vec::new();
        // Reading in parts makes it possible to report how much has arrived.
        while limited
            .by_ref()
            .take(64 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("The download was interrupted: {error}"))?
            > 0
        {
            if let Some(progress) = &mut progress {
                progress.report(bytes.len() as u64);
            }
        }
        if bytes.len() as u64 > max_bytes {
            return Err("Archive exceeds the 50 MB download safety limit".into());
        }
        return Ok(bytes);
    }
    Err("Archive URL redirected too many times".into())
}

pub(crate) fn github_repo_parts(url: &str) -> Result<(String, String), String> {
    let parsed =
        reqwest::Url::parse(url).map_err(|error| format!("Invalid repository URL: {error}"))?;
    if parsed.scheme() != "https"
        || !matches!(parsed.host_str(), Some("github.com" | "www.github.com"))
    {
        return Err(
            "Only HTTPS GitHub repository URLs are supported for repository imports".into(),
        );
    }
    let segments = parsed
        .path_segments()
        .ok_or_else(|| "Invalid GitHub repository URL".to_string())?
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    if segments.len() < 2 {
        return Err(
            "Enter a GitHub repository URL in the form https://github.com/owner/repository".into(),
        );
    }
    let owner = segments[0];
    let repository = segments[1].strip_suffix(".git").unwrap_or(segments[1]);
    let safe = |value: &str| {
        !["", ".", ".."].contains(&value)
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    if !safe(owner) || !safe(repository) {
        return Err("GitHub repository URL contains an invalid owner or repository name".into());
    }
    Ok((owner.into(), repository.into()))
}

/// Returns the URL-encoded parts after `/tree/` or `/blob/`: a branch, then a folder.
pub(crate) fn github_tree_segments(url: &str) -> Result<Vec<String>, String> {
    let parsed =
        reqwest::Url::parse(url).map_err(|error| format!("Invalid repository URL: {error}"))?;
    let mut segments = parsed
        .path_segments()
        .into_iter()
        .flatten()
        .filter(|segment| !segment.is_empty())
        .skip(2);
    let kind = segments.next();
    let mut tree = segments.map(str::to_string).collect::<Vec<_>>();
    match kind {
        Some("tree") => Ok(tree),
        Some("blob") => {
            // A file link means the folder that contains the file.
            tree.pop();
            Ok(tree)
        }
        _ => Ok(Vec::new()),
    }
}

pub(crate) fn decode_repository_folder(segments: &[String]) -> Result<PathBuf, String> {
    let mut folder = PathBuf::new();
    for segment in segments {
        let decoded = percent_encoding::percent_decode_str(segment)
            .decode_utf8()
            .map_err(|_| "GitHub link contains an invalid folder name".to_string())?;
        let mut components = Path::new(decoded.as_ref()).components();
        if !matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(_)), None)
        ) {
            return Err("GitHub link contains an invalid folder name".into());
        }
        folder.push(decoded.as_ref());
    }
    Ok(folder)
}

#[tauri::command]
pub(crate) fn get_skill_sources() -> Result<Vec<SkillSource>, String> {
    let mut sources = builtin_sources();
    let conn = db()?;
    let mut statement = conn.prepare(
        "SELECT id, name, url, description, category, built_in FROM skill_sources ORDER BY name",
    ).map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok(SkillSource {
                id: row.get(0)?,
                name: row.get(1)?,
                url: row.get(2)?,
                description: row.get(3)?,
                category: row.get(4)?,
                built_in: row.get::<_, i64>(5)? != 0,
            })
        })
        .map_err(|error| error.to_string())?;
    for row in rows {
        let source = row.map_err(|error| error.to_string())?;
        if !sources.iter().any(|builtin| builtin.url == source.url) {
            sources.push(source);
        }
    }
    Ok(sources)
}

#[tauri::command]
pub(crate) fn add_skill_source(
    name: String,
    url: String,
    description: String,
    category: String,
) -> Result<Vec<SkillSource>, String> {
    if name.trim().is_empty() {
        return Err("Source name is required".into());
    }
    let parsed =
        reqwest::Url::parse(url.trim()).map_err(|error| format!("Invalid source URL: {error}"))?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err("Source URL must use HTTPS and include a host".into());
    }
    let id = format!("{:x}", simple_hash(parsed.as_str()));
    db()?.execute(
        "INSERT INTO skill_sources(id, name, url, description, category, built_in) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
        params![id, name.trim(), parsed.as_str(), description.trim(), if category.trim().is_empty() { "Custom" } else { category.trim() }],
    ).map_err(|error| format!("Could not add source: {error}"))?;
    get_skill_sources()
}

#[tauri::command]
pub(crate) fn remove_skill_source(source_id: String) -> Result<Vec<SkillSource>, String> {
    let changed = db()?
        .execute(
            "DELETE FROM skill_sources WHERE id=?1 AND built_in=0",
            [&source_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("Built-in or unknown sources cannot be removed".into());
    }
    get_skill_sources()
}

#[tauri::command]
pub(crate) async fn preview_github_source(
    repository_url: String,
) -> Result<Vec<StagedSkill>, String> {
    tauri::async_runtime::spawn_blocking(move || preview_github_source_blocking(repository_url))
        .await
        .map_err(|error| format!("Repository preview task failed: {error}"))?
}

pub(crate) fn preview_github_source_blocking(
    repository_url: String,
) -> Result<Vec<StagedSkill>, String> {
    preview_repository(&repository_url, None)
}

pub(crate) const USER_AGENT: &str =
    concat!("Universal-Agent-Skill-Manager/", env!("CARGO_PKG_VERSION"));

/// Downloads a repository at a branch, tag or commit; an empty reference is its default
/// branch.
pub(crate) fn download_github_archive(
    owner: &str,
    repository: &str,
    reference: &[String],
) -> Result<Vec<u8>, String> {
    let mut url = format!("https://api.github.com/repos/{owner}/{repository}/zipball");
    for segment in reference {
        if matches!(segment.as_str(), "" | "." | "..")
            || segment
                .chars()
                .any(|c| matches!(c, '?' | '#' | '\\') || c.is_control())
        {
            return Err("GitHub reference contains an invalid path segment".into());
        }
        url.push('/');
        url.push_str(segment);
    }
    download_https_archive(
        &url,
        50 * 1024 * 1024,
        USER_AGENT,
        get_github_token()?.as_deref(),
        true,
    )
}

/// Stages the skills of a GitHub link, or only the skill named `only`.
pub(crate) fn preview_repository(
    repository_url: &str,
    only: Option<&str>,
) -> Result<Vec<StagedSkill>, String> {
    let (owner, repository) = github_repo_parts(repository_url)?;
    let tree = github_tree_segments(repository_url)?;
    // Branch names can contain slashes, so extend the branch until GitHub finds it.
    let mut branch_length = tree.len().min(1);
    let bytes = loop {
        match download_github_archive(&owner, &repository, &tree[..branch_length]) {
            Err(error) if error.contains("status 404") && branch_length < tree.len() => {
                branch_length += 1;
            }
            result => break result?,
        }
    };
    let folder = decode_repository_folder(&tree[branch_length..])?;
    let staged = stage_matching_skills(&bytes, &repository, Some(&folder), only)?;
    let origin = updates::Origin {
        owner,
        repository,
        reference: tree[..branch_length].join("/"),
        folder: String::new(),
    };
    note_staged_origin(&staged, &origin)?;
    Ok(staged)
}

#[tauri::command]
pub(crate) async fn preview_skill_archive(url: String) -> Result<Vec<StagedSkill>, String> {
    tauri::async_runtime::spawn_blocking(move || preview_skill_archive_blocking(url))
        .await
        .map_err(|error| format!("Archive preview task failed: {error}"))?
}

pub(crate) fn preview_skill_archive_blocking(url: String) -> Result<Vec<StagedSkill>, String> {
    let bytes = download_https_archive(url.trim(), 50 * 1024 * 1024, USER_AGENT, None, true)?;
    let name = reqwest::Url::parse(url.trim())
        .ok()
        .and_then(|url| {
            let file = url.path_segments()?.next_back()?;
            let file = percent_encoding::percent_decode_str(file).decode_utf8_lossy();
            Some(file.trim_end_matches(".zip").to_string())
        })
        .unwrap_or_default();
    stage_archive_bytes(&bytes, &name, None)
}

pub(crate) fn github_token_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Universal Agent Skill Manager", "github-access-token")
        .map_err(|error| error.to_string())
}

pub(crate) fn get_github_token() -> Result<Option<String>, String> {
    match github_token_entry()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!("Could not read GitHub token securely: {error}")),
    }
}

#[tauri::command]
pub(crate) fn get_github_auth_status() -> Result<GitHubAuthStatus, String> {
    Ok(GitHubAuthStatus {
        token_stored: get_github_token()?.is_some(),
    })
}

#[tauri::command]
pub(crate) fn set_github_token(token: String) -> Result<GitHubAuthStatus, String> {
    if token.is_empty() || token.len() > 512 || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("Enter a valid GitHub personal access token".into());
    }
    github_token_entry()?
        .set_password(&token)
        .map_err(|error| format!("Could not store GitHub token securely: {error}"))?;
    Ok(GitHubAuthStatus { token_stored: true })
}

#[tauri::command]
pub(crate) fn delete_github_token() -> Result<GitHubAuthStatus, String> {
    match github_token_entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(GitHubAuthStatus {
            token_stored: false,
        }),
        Err(error) => Err(format!("Could not remove GitHub token securely: {error}")),
    }
}
