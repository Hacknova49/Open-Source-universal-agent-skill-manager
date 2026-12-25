import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";

export function PromptDialog({ app }: Pick<ViewProps, "app">) {
  return app.prompt && <PromptForm key={app.prompt.title} prompt={app.prompt} />;
}

function PromptForm({ prompt }: { prompt: NonNullable<ViewProps["app"]["prompt"]> }) {
  const [value, setValue] = useState(prompt.value ?? "");

  return (
    <Dialog
      title={prompt.title}
      closeOnBackdrop={false}
      onClose={() => prompt.answer(null)}
      footer={<>
        <button type="button" className="secondary" onClick={() => prompt.answer(null)}>Cancel</button>
        <button type="submit" form="prompt-form" className="primary">{prompt.action}</button>
      </>}
    >
      <form id="prompt-form" onSubmit={(event) => { event.preventDefault(); prompt.answer(value); }}>
        {prompt.message && <p>{prompt.message}</p>}
        <label className="field">{prompt.label}<input autoFocus onFocus={(event) => event.target.select()} placeholder={prompt.placeholder} value={value} onChange={(event) => setValue(event.target.value)} /></label>
      </form>
    </Dialog>
  );
}
