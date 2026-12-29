import { openUrl } from "@tauri-apps/plugin-opener";
import type { ViewProps } from "../../hooks/useUasm";
import { Hint } from "../ui/Hint";
import { Monogram, SearchField, SkillDot } from "../ui/controls";

export function SourcesView({ app, state }: ViewProps) {
  const {
    addSource,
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
  const busy = Boolean(app.busy);

  return (
    <div className="stack narrow">
      <section className="panel">
        <div className="panel-heading"><h2>Marketplace</h2><Hint label="the marketplace">Every skill is downloaded from GitHub and inspected before you install it. Install counts are not a safety rating.</Hint></div>
        <div className="rows">
          <form className="group" onSubmit={(event) => { event.preventDefault(); searchMarketplace(); }}>
            <div className="form-line">
              <SearchField aria-label="Search the marketplace" value={marketplaceQuery} onChange={(event) => setMarketplaceQuery(event.target.value)} placeholder="Search skills.sh, for example testing or pdf" maxLength={100} />
              <button type="submit" className="primary" disabled={marketplaceQuery.trim().length < 2 || busy}>Search</button>
            </div>
            <p className="footnote">Searches are sent to skills.sh.</p>
          </form>
          {marketplaceResults?.length === 0 && <div className="empty"><strong>No skills found</strong><p>Try another word.</p></div>}
          {marketplaceResults?.map((item) => {
            const installed = state.skills.find((skill) => skill.source === `github.com/${item.source}` && [item.name, item.skillId].includes(skill.name));
            return (
              <article className="row" key={item.id}>
                <SkillDot active={installed !== undefined && app.activeSkillIds.has(installed.id)} />
                <span className="row-text"><strong>{item.name}</strong><small title={`${item.installs.toLocaleString()} installs`}>{item.source}</small></span>
                <button type="button" className="link-button" onClick={() => openUrl(`https://github.com/${item.source}`).catch((reason) => setError(String(reason)))}>GitHub</button>
                {installed ? <span className="tag success">In library</span> : <button type="button" className="secondary" aria-label={`Preview ${item.name} from ${item.source}`} onClick={() => previewMarketplaceSkill(item)} disabled={busy}>Preview</button>}
              </article>
            );
          })}
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>Sources</h2></div>
        <div className="rows">
          {sources.filter((source) => source.builtIn).map((source) => (
            <article className="row" key={source.id} title={source.url}>
              <Monogram name={source.name} />
              <span className="row-text"><strong>{source.name}</strong></span>
              <button type="button" className="secondary" aria-label={`${source.url.includes("github.com") ? "Preview" : "Open"} ${source.name}`} onClick={() => previewSource(source)} disabled={busy}>{source.url.includes("github.com") ? "Preview" : "Open"}</button>
            </article>
          ))}
          {sources.filter((source) => !source.builtIn).map((source) => (
            <article className="row" key={source.id} title={source.url}>
              <Monogram name={source.name} />
              <span className="row-text"><strong>{source.name}</strong><small>{source.description || source.category}</small></span>
              <button type="button" className="link-button danger" aria-label={`Remove ${source.name}`} onClick={() => removeSource(source)}>Remove</button>
              <button type="button" className="secondary" aria-label={`${source.url.includes("github.com") ? "Preview" : "Open"} ${source.name}`} onClick={() => previewSource(source)} disabled={busy}>{source.url.includes("github.com") ? "Preview" : "Open"}</button>
            </article>
          ))}
        </div>
      </section>
      <details className="fold">
        <summary>Add a source</summary>
        <div className="rows">
          <div className="group">
            <div className="form-line">
              <input aria-label="Source name" value={sourceName} onChange={(event) => setSourceName(event.target.value)} placeholder="Source name" />
              <input aria-label="Category" value={sourceCategory} onChange={(event) => setSourceCategory(event.target.value)} placeholder="Category" />
            </div>
            <input aria-label="Repository or source URL" value={sourceUrl} onChange={(event) => setSourceUrl(event.target.value)} placeholder="Repository or source URL" />
            <input aria-label="Description" value={sourceDescription} onChange={(event) => setSourceDescription(event.target.value)} placeholder="Description (optional)" />
            <div className="form-line">
              <button type="button" className="primary" onClick={previewCustomRepository} disabled={!sourceUrl.includes("github.com") || busy}>Preview GitHub skills</button>
              <button type="button" className="secondary" onClick={addSource} disabled={!sourceName || !sourceUrl}>Add source</button>
            </div>
          </div>
        </div>
      </details>
      <details className="fold">
        <summary>Private GitHub repositories</summary>
        <div className="rows">
          <div className="group">
            <p>{githubAuthStatus.tokenStored ? "A token is stored securely on this device." : "Optional: add a token to preview private repositories."}</p>
            <div className="form-line">
              <input type="password" autoComplete="new-password" value={githubTokenDraft} onChange={(event) => setGithubTokenDraft(event.target.value)} placeholder="GitHub personal access token" aria-label="GitHub personal access token" />
              <button type="button" className="secondary" onClick={saveGitHubToken} disabled={!githubTokenDraft || busy}>Save token</button>
              {githubAuthStatus.tokenStored && <button type="button" className="link-button danger" aria-label="Remove the GitHub token" onClick={removeGitHubToken} disabled={busy}>Remove</button>}
            </div>
          </div>
        </div>
      </details>
    </div>
  );
}
