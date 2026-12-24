import { Braces, FileCode2, FileText, ScrollText, type LucideProps } from "lucide-react";
import type { Family } from "../lib/file-types";

const ICONS = { text: FileText, data: Braces, code: FileCode2, log: ScrollText };

export function FamilyIcon({ family, ...props }: { family: Family } & LucideProps) {
  const Icon = ICONS[family];
  return <Icon aria-hidden strokeWidth={1.8} {...props} />;
}
