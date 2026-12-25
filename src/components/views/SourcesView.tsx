import { openUrl } from "@tauri-apps/plugin-opener";
import type { ViewProps } from "../../hooks/useUasm";

export function SourcesView({ app, state }: ViewProps) {
  const {
    addSource,
    busy,
    githubAuthStatus,
    githubTokenDraft,
    marketplaceQuery,
    marketplaceResults,
    previewCustomRepository,
    previewMarketplaceSkill,
    previewSource,
    removeGitHubToken,
    removeSource,
    saveGitHubToken,
    searchMarketplace,
    setError,
    setMarketplaceQuery,
    setGithubTokenDraft,
    setSourceCategory,
    setSourceDescription,
    setSourceName,
    setSourceUrl,
    sourceCategory,
    sourceDescription,
    sourceName,
    sourceUrl,
    sources,
  } = app;

  return (
    <div className="sources-layout">
      <section className="panel source-panel">
        <div className="panel-heading"><h2>Marketplace</h2></div>
        <form className="source-form" onSubmit={(event) => { event.preventDefault(); searchMarketplace(); }}>
          <div className="source-form-actions">
            <input type="search" aria-label="Search the marketplace" value={marketplaceQuery} onChange={(event) => setMarketplaceQuery(event.target.value)} placeholder="Search skills.sh, for example testing or pdf" maxLength={100} />
            <button type="submit" className="primary" disabled={marketplaceQuery.trim().length < 2 || Boolean(busy)}>Search</button>
          </div>
          <small className="marketplace-note">Searches are sent to skills.sh. Every skill is downloaded from GitHub and inspected before you install it. Install counts are not a safety rating.</small>
        </form>
        {marketplaceResults && (
          <div className="source-list custom-source-list">
            {marketplaceResults.length === 0 && <div className="empty"><strong>No skills found</strong><p>Try another word.</p></div>}
            {marketplaceResults.map((item) => {
              const installed = state.skills.some((skill) => skill.source === `github.com/${item.source}` && [item.name, item.skillId].includes(skill.name));
              return (
                <article className="source-row" key={item.id}>
                  <span className="source-info"><strong>{item.name}</strong><small>{item.installs.toLocaleString()} installs</small><button className="source-link" onClick={() => openUrl(`https://github.com/${item.source}`).catch((reason) => setError(String(reason)))}>{item.source}</button></span>
                  {installed ? <span className="tag success">In library</span> : <button className="secondary" aria-label={`Preview ${item.name} from ${item.source}`} onClick={() => previewMarketplaceSkill(item)} disabled={Boolean(busy)}>Preview</button>}
                </article>
              );
            })}
          </div>
        )}
      </section>
      <section className="panel source-panel">
        <div className="panel-heading"><h2>Built-in skill sources</h2></div>
        <div className="source-list">
          {sources.filter((source) => source.builtIn).map((source) => (
            <article className="source-row" key={source.id}>
              <span className="source-icon">↗</span>
              <span className="source-info"><strong>{source.name}</strong><small>{source.description}</small><button className="source-link" onClick={() => previewSource(source)}>{source.url}</button></span>
              <button className="secondary" onClick={() => previewSource(source)}>{source.url.includes("github.com") ? "Preview skills" : "Open directory"}</button>
            </article>
          ))}
        </div>
      </section>
      <section className="panel source-panel">
        <div className="panel-heading"><h2>Your sources</h2></div>
        <div className="source-form">
          <div className="github-token-settings">
            <strong>Private GitHub repositories</strong>
            <small>{githubAuthStatus.tokenStored ? "A token is stored securely on this device." : "Optional: add a token to preview private repositories."}</small>
            <div className="source-form-actions">
              <input type="password" autoComplete="new-password" value={githubTokenDraft} onChange={(event) => setGithubTokenDraft(event.target.value)} placeholder="GitHub personal access token" aria-label="GitHub personal access token" />
              <button className="secondary" onClick={saveGitHubToken} disabled={!githubTokenDraft || Boolean(busy)}>Save token</button>
              {githubAuthStatus.tokenStored && <button className="text-button" onClick={removeGitHubToken} disabled={Boolean(busy)}>Remove</button>}
            </div>
          </div>
          <input value={sourceName} onChange={(event) => setSourceName(event.target.value)} placeholder="Source name" />
          <input value={sourceUrl} onChange={(event) => setSourceUrl(event.target.value)} placeholder="Repository or source URL" />
          <input value={sourceDescription} onChange={(event) => setSourceDescription(event.target.value)} placeholder="Description (optional)" />
          <div className="source-form-actions">
            <input value={sourceCategory} onChange={(event) => setSourceCategory(event.target.value)} placeholder="Category" />
            <button className="secondary" onClick={addSource} disabled={!sourceName || !sourceUrl}>Add source</button>
            <button className="primary" onClick={previewCustomRepository} disabled={!sourceUrl.includes("github.com")}>Preview GitHub skills</button>
          </div>
        </div>
        <div className="source-list custom-source-list">
          {sources.filter((source) => !source.builtIn).map((source) => (
            <article className="source-row" key={source.id}>
              <span className="source-icon">↗</span>
              <span className="source-info"><strong>{source.name}</strong><small>{source.description || source.category}</small><button className="source-link" onClick={() => previewSource(source)}>{source.url}</button></span>
              <button className="secondary" onClick={() => previewSource(source)}>{source.url.includes("github.com") ? "Preview" : "Open"}</button>
              <button className="text-button" onClick={() => removeSource(source)}>Remove</button>
            </article>
          ))}
        </div>
      </section>
    </div>
  );
}
