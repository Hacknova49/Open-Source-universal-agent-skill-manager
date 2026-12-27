//! Searching the public skills.sh directory.

use super::sources::*;
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MarketplaceSkill {
    pub(crate) id: String,
    pub(crate) skill_id: String,
    pub(crate) name: String,
    /// The GitHub repository, as `owner/repository`.
    pub(crate) source: String,
    pub(crate) installs: u64,
}

/// Keeps the results that UASM can preview: skills in a GitHub repository.
pub(crate) fn parse_marketplace_results(bytes: &[u8]) -> Result<Vec<MarketplaceSkill>, String> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| "skills.sh sent an answer that UASM does not understand".to_string())?;
    let items = value
        .get("skills")
        .unwrap_or(&value)
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(items
        .iter()
        .filter_map(|item| {
            let text = |key: &str| item.get(key)?.as_str().map(str::to_string);
            let source = text("source")?;
            let skill_id = text("skillId")?;
            let (owner, repository) =
                github_repo_parts(&format!("https://github.com/{source}")).ok()?;
            (format!("{owner}/{repository}") == source).then(|| MarketplaceSkill {
                id: format!("{source}/{skill_id}"),
                name: text("name").unwrap_or_else(|| skill_id.clone()),
                installs: item
                    .get("installs")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                skill_id,
                source,
            })
        })
        .collect())
}

#[tauri::command(async)]
pub(crate) fn search_marketplace(query: String) -> Result<Vec<MarketplaceSkill>, String> {
    let query = query.trim();
    if query.chars().count() < 2 || query.chars().count() > 100 {
        return Err("Enter 2-100 characters to search for".into());
    }
    let url = reqwest::Url::parse_with_params(
        "https://skills.sh/api/search",
        [("q", query), ("limit", "40")],
    )
    .map_err(|error| error.to_string())?;
    let bytes = download_https_archive(
        url.as_str(),
        2 * 1024 * 1024,
        "Universal-Agent-Skill-Manager/0.1",
        None,
        false,
    )
    .map_err(|error| format!("Could not search skills.sh: {error}"))?;
    parse_marketplace_results(&bytes)
}

/// Downloads the repository of a search result and stages only the chosen skill.
#[tauri::command(async)]
pub(crate) fn preview_marketplace_skill(
    source: String,
    skill_id: String,
) -> Result<Vec<StagedSkill>, String> {
    preview_repository(&format!("https://github.com/{source}"), Some(&skill_id))
}
