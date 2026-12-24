import { StreamLanguage } from "@codemirror/language";

/** Resaltado mínimo para logs: nivel, fecha, cadenas y números. */
export const logLanguage = StreamLanguage.define({
  name: "log",
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.match(/^\[?\d{4}-\d{2}-\d{2}(?:[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?)?\]?/)) return "comment";
    if (stream.match(/^\[?\d{2}:\d{2}:\d{2}(?:[.,]\d+)?\]?/)) return "comment";
    if (stream.match(/^(?:FATAL|CRITICAL|ERROR|ERR)\b/i)) return "invalid";
    if (stream.match(/^(?:WARNING|WARN)\b/i)) return "number";
    if (stream.match(/^(?:INFO|NOTICE)\b/i)) return "keyword";
    if (stream.match(/^(?:DEBUG|TRACE)\b/i)) return "meta";
    if (stream.match(/^"(?:[^"\\]|\\.)*"/)) return "string";
    if (stream.match(/^https?:\/\/\S+/)) return "link";
    if (stream.match(/^\d+(?:\.\d+)*\b/)) return "number";
    if (!stream.match(/^[\p{L}\p{N}_]+/u)) stream.next();
    return null;
  },
});
