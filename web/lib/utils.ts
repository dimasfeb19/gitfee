import type { EntryKind, TreeEntry } from "@/lib/api";

/** Cookie storing the Files-explorer collapsed state (read server-side to avoid
 *  a reload flash). Lives here (not in the "use client" TreeExplorer) so a
 *  server component importing it gets the real string, not a client reference. */
export const FILES_COLLAPSED_COOKIE = "gf_files_collapsed";

/** Cookie storing the Symbols-panel collapsed state on the file view (read
 *  server-side to avoid a reload flash, same as {@link FILES_COLLAPSED_COOKIE}).
 *  Value "1" = collapsed/closed; absent = open (the default). */
export const SYMBOLS_COLLAPSED_COOKIE = "gf_symbols_collapsed";

/** Cookie storing the commit-view diff layout ("split" | "unified"). */
export const DIFF_LAYOUT_COOKIE = "gf_diff_layout";
/** Cookie storing the commit-view file sidebar collapsed state ("1" = collapsed). */
export const COMMIT_SIDEBAR_COOKIE = "gf_commit_sidebar_collapsed";

/** Map a filename to a Shiki language id (falls back to "text"). */
export function langFromName(name: string): string {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  const map: Record<string, string> = {
    rs: "rust", ts: "typescript", tsx: "tsx", js: "javascript",
    jsx: "jsx", json: "json", md: "markdown", toml: "toml",
    py: "python", go: "go", sh: "bash", html: "html", css: "css",
  };
  return map[ext] ?? "text";
}

const encPath = (p: string) => p.split("/").map(encodeURIComponent).join("/");

/** Route to a tree (dir) or blob (file) view. */
export function refHref(
  kind: EntryKind,
  owner: string,
  repo: string,
  refName: string,
  path: string,
): string {
  const view = kind === "tree" ? "tree" : "blob";
  const tail = path ? `/${encPath(path)}` : "";
  return `/${owner}/${repo}/${view}/${encodeURIComponent(refName)}${tail}`;
}

/** Href for a repo's landing page. */
export function repoHref(owner: string, repo: string): string {
  return `/${owner}/${repo}`;
}

/** Href for a repo's commit log at a ref (ref encoded to a single segment). */
export function commitsHref(owner: string, repo: string, ref: string): string {
  return `/${owner}/${repo}/commits/${encodeURIComponent(ref)}`;
}

/** Href for a single commit's view page. */
export function commitShaHref(owner: string, repo: string, sha: string): string {
  return `/${owner}/${repo}/commit/${encodeURIComponent(sha)}`;
}

/**
 * Iconify (vscode-icons set) icon name for a tree entry, chosen by kind then
 * filename/extension. Colored file-type icons; falls back to a default file/folder.
 */
export function fileIconName(entry: { name: string; kind: EntryKind }): string {
  if (entry.kind === "tree") return "vscode-icons:default-folder";
  const lower = entry.name.toLowerCase();
  const byName: Record<string, string> = {
    "cargo.toml": "vscode-icons:file-type-cargo",
    "cargo.lock": "vscode-icons:file-type-cargo",
    dockerfile: "vscode-icons:file-type-docker",
    ".gitignore": "vscode-icons:file-type-git",
    license: "vscode-icons:file-type-license",
  };
  if (byName[lower]) return byName[lower];
  const ext = lower.includes(".") ? (lower.split(".").pop() ?? "") : "";
  const byExt: Record<string, string> = {
    rs: "vscode-icons:file-type-rust",
    ts: "vscode-icons:file-type-typescript",
    tsx: "vscode-icons:file-type-reactts",
    js: "vscode-icons:file-type-js",
    jsx: "vscode-icons:file-type-reactjs",
    json: "vscode-icons:file-type-json",
    md: "vscode-icons:file-type-markdown",
    mdx: "vscode-icons:file-type-mdx",
    toml: "vscode-icons:file-type-toml",
    yaml: "vscode-icons:file-type-yaml",
    yml: "vscode-icons:file-type-yaml",
    py: "vscode-icons:file-type-python",
    go: "vscode-icons:file-type-go",
    sh: "vscode-icons:file-type-shell",
    html: "vscode-icons:file-type-html",
    css: "vscode-icons:file-type-css",
    lock: "vscode-icons:file-type-lock",
  };
  return byExt[ext] ?? "vscode-icons:default-file";
}

/** Href for a tree entry within the current directory (`basePath`). */
export function entryHref(
  owner: string,
  repo: string,
  refName: string,
  basePath: string,
  entry: TreeEntry,
): string {
  const p = basePath ? `${basePath}/${entry.name}` : entry.name;
  return refHref(entry.kind, owner, repo, refName, p);
}

/** Uppercase 1-2 letter initials from a name (for Avatar fallbacks). */
export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  const first = parts[0][0] ?? "";
  const last = parts.length > 1 ? (parts[parts.length - 1][0] ?? "") : "";
  return (first + last).toUpperCase();
}

/** Tree entries sorted directories first, then by name. */
export function sortEntries(entries: TreeEntry[]): TreeEntry[] {
  return [...entries].sort((a, b) => {
    if (a.kind !== b.kind) return a.kind === "tree" ? -1 : 1;
    return a.name.localeCompare(b.name);
  });
}

/** Coarse relative time ("3 days ago"). Client-only (uses the current time). */
export function relativeTime(iso: string): string {
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "";
  const secs = Math.round((Date.now() - then) / 1000);
  const abs = Math.abs(secs);
  const steps: [number, Intl.RelativeTimeFormatUnit][] = [
    [60, "second"], [3600, "minute"], [86400, "hour"],
    [604800, "day"], [2629800, "week"], [31557600, "month"], [Infinity, "year"],
  ];
  const divisors: Record<string, number> = {
    second: 1, minute: 60, hour: 3600, day: 86400, week: 604800, month: 2629800, year: 31557600,
  };
  const unit = steps.find(([limit]) => abs < limit)![1];
  const rtf = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  return rtf.format(-Math.round(secs / divisors[unit]), unit);
}

/** Human-readable byte size: bytes < 1024 as "B", else KB/MB/GB. */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = n / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  // 2 decimals under 10, 1 decimal under 100, none above.
  const decimals = value < 10 ? 2 : value < 100 ? 1 : 0;
  return `${value.toFixed(decimals)} ${units[unit]}`;
}

/** Href for the plain-text raw view of a blob (served by the raw route handler). */
export function rawHref(owner: string, repo: string, refName: string, path: string): string {
  return `/${owner}/${repo}/raw/${encodeURIComponent(refName)}/${encPath(path)}`;
}
