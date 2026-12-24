import { create } from "zustand";

export interface Choice {
  title: string;
  body: string;
  /** La primera opción es la principal. "cancel" se añade siempre. */
  actions: { id: string; label: string; danger?: boolean }[];
}

interface UiState {
  palette: boolean;
  settings: boolean;
  dropping: boolean;
  find: { replace: boolean; nonce: number } | null;
  toast: { text: string; error: boolean; nonce: number } | null;
  choice: (Choice & { nonce: number; resolve: (id: string) => void }) | null;
  position: { line: number; col: number; selected: number };
}

export const useUi = create<UiState>()(() => ({
  palette: false,
  settings: false,
  dropping: false,
  find: null,
  toast: null,
  choice: null,
  position: { line: 1, col: 1, selected: 0 },
}));

let nonce = 0;

export const toast = (text: string, error = false) => useUi.setState({ toast: { text, error, nonce: ++nonce } });
export const openFind = (replace: boolean) => useUi.setState({ find: { replace, nonce: ++nonce } });

/** Solo hay una pregunta a la vez: una nueva cancela la anterior para que nadie quede esperando. */
export function ask(choice: Choice): Promise<string> {
  useUi.getState().choice?.resolve("cancel");
  return new Promise((resolve) => {
    const current = {
      ...choice,
      nonce: ++nonce,
      resolve: (id: string) => {
        if (useUi.getState().choice === current) useUi.setState({ choice: null });
        resolve(id);
      },
    };
    useUi.setState({ choice: current });
  });
}
