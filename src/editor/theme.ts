import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorView } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";

/** Los colores son variables CSS: cambiar de tema no reconfigura el editor. */
export const editorTheme = [
  EditorView.theme({
    "&": { height: "100%", color: "var(--fg)", backgroundColor: "transparent", fontSize: "var(--editor-size)" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--editor-font)", lineHeight: "1.65", scrollbarWidth: "thin", scrollbarColor: "var(--edge) transparent" },
    ".cm-content": { padding: "18px 0 40px", caretColor: "var(--fg)" },
    ".cm-line": { padding: "0 22px 0 10px" },
    ".cm-gutters": { backgroundColor: "var(--card)", color: "var(--gutter)", border: "none", fontFamily: "var(--font-mono)", fontSize: "0.88em" },
    ".cm-lineNumbers .cm-gutterElement": { padding: "0 10px 0 16px", minWidth: "44px" },
    ".cm-activeLineGutter": { backgroundColor: "transparent", color: "var(--fg)" },
    ".cm-activeLine": { backgroundColor: "var(--line-active)" },
    ".cm-cursor": { borderLeftColor: "var(--fg)", borderLeftWidth: "2px" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": { backgroundColor: "var(--selection)" },
    ".cm-selectionMatch": { backgroundColor: "color-mix(in oklab, var(--accent) 16%, transparent)" },
    ".cm-searchMatch": { backgroundColor: "var(--match)", borderRadius: "3px" },
    ".cm-searchMatch-selected": { backgroundColor: "var(--match-active)" },
    "&.cm-focused .cm-matchingBracket": { backgroundColor: "color-mix(in oklab, var(--accent) 24%, transparent)" },
    ".cm-specialChar": { color: "var(--danger)" },
    ".cm-panels": { display: "none" },
  }),
  syntaxHighlighting(
    HighlightStyle.define([
      { tag: [t.keyword, t.modifier, t.operatorKeyword, t.typeName, t.bool, t.null, t.atom], color: "var(--syn-keyword)" },
      { tag: [t.controlKeyword, t.moduleKeyword], color: "var(--syn-control)" },
      { tag: [t.string, t.special(t.string), t.regexp, t.attributeValue], color: "var(--syn-string)" },
      { tag: [t.number, t.unit, t.color], color: "var(--syn-number)" },
      { tag: [t.function(t.variableName), t.function(t.propertyName), t.macroName, t.labelName], color: "var(--syn-function)" },
      { tag: [t.propertyName, t.attributeName, t.tagName, t.className], color: "var(--syn-property)" },
      { tag: [t.comment, t.meta, t.processingInstruction], color: "var(--syn-comment)" },
      { tag: t.invalid, color: "var(--danger)", fontWeight: "600" },
      { tag: t.heading, fontWeight: "700" },
      { tag: t.strong, fontWeight: "700" },
      { tag: t.emphasis, fontStyle: "italic" },
      { tag: t.strikethrough, textDecoration: "line-through" },
      { tag: [t.link, t.url], color: "var(--syn-keyword)", textDecoration: "underline", textUnderlineOffset: "2px" },
    ]),
  ),
];
