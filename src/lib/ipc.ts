import { invoke, isTauri } from "@tauri-apps/api/core";
import type { SessionData } from "./session";

export type Encoding = "utf-8" | "utf-8-bom" | "utf-16le" | "utf-16be" | "windows-1252";
export type Eol = "lf" | "crlf";

export interface FileInfo {
  path: string;
  key: string;
  name: string;
  encoding: Encoding;
  eol: Eol;
  /** Fecha y tamaño en disco, para detectar cambios externos. */
  stamp: string;
  /** Guardar unificará los finales de línea. */
  mixedEol: boolean;
  size: number;
}

export interface IpcError {
  kind: string;
  message: string;
}

export const inTauri = isTauri();

export const toIpcError = (e: unknown): IpcError =>
  e && typeof e === "object" && "kind" in e && "message" in e
    ? (e as IpcError)
    : { kind: "unknown", message: e instanceof Error ? e.message : String(e) };

/** Cabecera JSON + "\n" + texto UTF-8; ver `src-tauri/src/wire.rs`. */
const pack = (header: object, text: string) => new TextEncoder().encode(`${JSON.stringify(header)}\n${text}`);

const decode = (bytes: Uint8Array) => new TextDecoder("utf-8", { ignoreBOM: true }).decode(bytes);

export async function readFile(path: string): Promise<{ info: FileInfo; text: string }> {
  const bytes = new Uint8Array(await invoke<ArrayBuffer>("read_file", { path }));
  const cut = bytes.indexOf(10);
  return { info: JSON.parse(decode(bytes.subarray(0, cut))), text: decode(bytes.subarray(cut + 1)) };
}

export const saveFile = (
  header: { path: string; encoding: Encoding; eol: Eol; expectedStamp?: string },
  text: string,
) => invoke<FileInfo>("save_file", pack(header, text));

export const loadSession = () => invoke<SessionData | { recovered: string[] } | null>("load_session");
export const saveSession = (session: SessionData, keep: string[]) => invoke<void>("save_session", { session, keep });
export const writeDraft = (id: string, text: string) => invoke<void>("write_draft", pack({ id }, text));
export const readDraft = async (id: string) => decode(new Uint8Array(await invoke<ArrayBuffer>("read_draft", { id })));
export const takePendingFiles = () => invoke<string[]>("take_pending_files");
