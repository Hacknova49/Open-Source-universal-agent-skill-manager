import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";

/** Shows SKILL.md as plain text, so nothing in an unreviewed skill is rendered or loaded. */
export function SkillDocumentDialog({ app }: ViewProps) {
  const { setSkillDocument, skillDocument } = app;
  if (!skillDocument) return null;

  return (
    <Dialog label={`${skillDocument.title} instructions`} eyebrow="SKILL.md" title={skillDocument.title} size="large" onClose={() => setSkillDocument(null)} closeLabel="Close instructions">
      <pre className="document" tabIndex={0}>{skillDocument.text}</pre>
    </Dialog>
  );
}
