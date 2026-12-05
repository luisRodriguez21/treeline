import type { DiffFile, DiffLine, Hunk } from "./api";

export function timeAgo(unix: number): string {
  const s = Math.max(0, Date.now() / 1000 - unix);
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 86400 * 2) return "yesterday";
  if (s < 86400 * 30) return `${Math.floor(s / 86400)} d ago`;
  return new Date(unix * 1000).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });
}

export function fullDate(unix: number): string {
  return new Date(unix * 1000).toLocaleString("en", { dateStyle: "medium", timeStyle: "short" });
}

export const STATUS_INFO: Record<string, { label: string; cls: string; glyph: string }> = {
  M: { label: "Modified", cls: "mod", glyph: "M" },
  A: { label: "Added", cls: "add", glyph: "+" },
  D: { label: "Deleted", cls: "del", glyph: "−" },
  R: { label: "Renamed", cls: "ren", glyph: "R" },
  C: { label: "Copied", cls: "add", glyph: "C" },
  T: { label: "Type changed", cls: "mod", glyph: "T" },
  U: { label: "Conflict", cls: "del", glyph: "!" },
  "?": { label: "New file", cls: "add", glyph: "+" },
};

export const CHANGE_STATUS: Record<string, string> = { added: "A", deleted: "D", renamed: "R", modified: "M" };

export function splitPath(p: string): { dir: string; file: string } {
  const i = p.lastIndexOf("/");
  return i === -1 ? { dir: "", file: p } : { dir: p.slice(0, i + 1), file: p.slice(i + 1) };
}

export function errText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

// ---------- Autores ----------

const AVATAR = ["#2DD4BF", "#F59E0B", "#A78BFA", "#F472B6", "#60A5FA", "#34D399", "#FB923C", "#E879F9"];

export function initials(name: string): string {
  const parts = name.trim().split(/[\s._-]+/).filter(Boolean);
  if (!parts.length) return "?";
  return ((parts[0][0] ?? "") + (parts.length > 1 ? parts[parts.length - 1][0] : parts[0][1] ?? "")).toUpperCase();
}

export function avatarColor(key: string): string {
  let h = 0;
  for (const ch of key.toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return AVATAR[h % AVATAR.length];
}

// ---------- Diff ----------

export interface Segments { pre: string; mid: string; post: string }

/** Parte exacta que cambió entre dos líneas (prefijo y sufijo comunes fuera). */
export function intraline(a: string, b: string): [Segments, Segments] {
  let p = 0;
  while (p < a.length && p < b.length && a[p] === b[p]) p++;
  let s = 0;
  while (s < a.length - p && s < b.length - p && a[a.length - 1 - s] === b[b.length - 1 - s]) s++;
  const seg = (x: string): Segments => ({ pre: x.slice(0, p), mid: x.slice(p, x.length - s), post: x.slice(x.length - s) });
  return [seg(a), seg(b)];
}

export interface RenderLine extends DiffLine { seg?: Segments }

/** Añade el resaltado dentro de la línea emparejando bloques de borrado y alta. */
export function withIntraline(lines: DiffLine[]): RenderLine[] {
  const out: RenderLine[] = lines.map((l) => ({ ...l }));
  let i = 0;
  while (i < out.length) {
    if (out[i].kind !== "del") { i++; continue; }
    const ds = i;
    while (i < out.length && out[i].kind === "del") i++;
    const as = i;
    while (i < out.length && out[i].kind === "add") i++;
    const n = Math.min(as - ds, i - as);
    for (let k = 0; k < n; k++) {
      const [x, y] = intraline(out[ds + k].text, out[as + k].text);
      // Solo vale la pena si las líneas se parecen.
      if (x.pre.length + x.post.length > 2) { out[ds + k].seg = x; out[as + k].seg = y; }
    }
  }
  return out;
}

export interface SplitRow { left: RenderLine | null; right: RenderLine | null }

/** Filas para la vista lado a lado. */
export function splitRows(lines: RenderLine[]): SplitRow[] {
  const rows: SplitRow[] = [];
  let i = 0;
  while (i < lines.length) {
    const l = lines[i];
    if (l.kind === "context" || l.kind === "meta") { rows.push({ left: l, right: l }); i++; continue; }
    const dels: RenderLine[] = [], adds: RenderLine[] = [];
    while (i < lines.length && lines[i].kind === "del") dels.push(lines[i++]);
    while (i < lines.length && lines[i].kind === "add") adds.push(lines[i++]);
    for (let k = 0; k < Math.max(dels.length, adds.length); k++) rows.push({ left: dels[k] ?? null, right: adds[k] ?? null });
  }
  return rows;
}

/** Parche de un solo bloque, para `git apply`. */
export function hunkPatch(file: DiffFile, hunk: Hunk): string {
  const oldP = file.change === "added" ? "/dev/null" : `a/${file.old_path ?? file.path}`;
  const newP = file.change === "deleted" ? "/dev/null" : `b/${file.path}`;
  let p = `diff --git a/${file.old_path ?? file.path} b/${file.path}\n`;
  if (file.change === "added") p += "new file mode 100644\n";
  p += `--- ${oldP}\n+++ ${newP}\n${hunk.header}\n`;
  for (const l of hunk.lines) {
    if (l.kind === "meta") p += `${l.text}\n`;
    else p += `${l.kind === "add" ? "+" : l.kind === "del" ? "-" : " "}${l.text}\n`;
  }
  return p;
}
