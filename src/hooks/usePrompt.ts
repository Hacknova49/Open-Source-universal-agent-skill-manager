import { useState } from "react";

export type PromptRequest = { title: string; message?: string; label: string; value?: string; placeholder?: string; action: string };

/** Asks for one line of text in the app's own dialog. Answers null when the user cancels. */
export function usePrompt() {
  const [prompt, setPrompt] = useState<(PromptRequest & { answer: (value: string | null) => void }) | null>(null);

  const ask = (request: PromptRequest) => new Promise<string | null>((resolve) => {
    setPrompt({
      ...request,
      answer: (value) => {
        setPrompt(null);
        resolve(value);
      },
    });
  });

  return { ask, prompt };
}
