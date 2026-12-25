import type { ViewProps } from "../../hooks/useUasm";

/** Shows SKILL.md as plain text, so nothing in an unreviewed skill is rendered or loaded. */
export function SkillDocumentDialog({ app }: ViewProps) {
  const { setSkillDocument, skillDocument } = app;
  if (!skillDocument) return null;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setSkillDocument(null); }}>
      <section className="dialog document-dialog" role="dialog" aria-modal="true" aria-label={`${skillDocument.title} instructions`}>
        <div className="dialog-head"><div><p className="eyebrow">SKILL.MD</p><h2>{skillDocument.title}</h2></div><button onClick={() => setSkillDocument(null)} aria-label="Close instructions">×</button></div>
        <pre tabIndex={0}>{skillDocument.text}</pre>
      </section>
    </div>
  );
}
