"use client";

import { useState } from "react";
import { ChevronDown, ChevronRight, Filter, Folder, Search } from "lucide-react";
import { Popover } from "@heroui/react";
import type { HighlightedFile } from "@/lib/highlight-diff";
import { DiffStatusIcon } from "@/components/repo/diff-status-icon";

function ext(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base.includes(".") ? `.${base.split(".").pop()}` : "(none)";
}

type TreeNode = { dirs: Map<string, TreeNode>; files: HighlightedFile[] };

/** Group changed files into a directory tree keyed by path segments. */
function buildTree(files: HighlightedFile[]): TreeNode {
  const root: TreeNode = { dirs: new Map(), files: [] };
  for (const f of files) {
    const segs = f.path.split("/").slice(0, -1);
    let node = root;
    for (const seg of segs) {
      let child = node.dirs.get(seg);
      if (!child) {
        child = { dirs: new Map(), files: [] };
        node.dirs.set(seg, child);
      }
      node = child;
    }
    node.files.push(f);
  }
  return root;
}

/** Collapse single-child directory chains: a dir with exactly one subdir
 *  and no files merges its name with the child's. */
function collapseChain(name: string, node: TreeNode): { name: string; node: TreeNode } {
  while (node.dirs.size === 1 && node.files.length === 0) {
    const [childName, childNode] = node.dirs.entries().next().value as [string, TreeNode];
    name = `${name}/${childName}`;
    node = childNode;
  }
  return { name, node };
}

function DirTree({
  node,
  path,
  depth,
  collapsed,
  onToggleDir,
}: {
  node: TreeNode;
  path: string;
  depth: number;
  collapsed: Set<string>;
  onToggleDir: (p: string) => void;
}) {
  const dirs = [...node.dirs.entries()]
    .map(([name, child]) => collapseChain(name, child))
    .sort((a, b) => a.name.localeCompare(b.name));
  const files = [...node.files].sort((a, b) => a.path.localeCompare(b.path));

  return (
    <>
      {dirs.map(({ name, node: child }) => {
        const fullPath = path ? `${path}/${name}` : name;
        const isOpen = !collapsed.has(fullPath);
        return (
          <div key={`d:${fullPath}`}>
            <button
              type="button"
              onClick={() => onToggleDir(fullPath)}
              style={{ paddingLeft: `${0.5 + depth * 0.9}rem` }}
              className="flex w-full items-center gap-1.5 rounded-md py-1 pr-2 text-sm text-foreground hover:bg-surface-secondary"
            >
              {isOpen ? (
                <ChevronDown className="size-4 shrink-0 text-muted" />
              ) : (
                <ChevronRight className="size-4 shrink-0 text-muted" />
              )}
              <Folder className="size-4 shrink-0 text-muted" />
              <span className="truncate font-medium">{name}</span>
            </button>
            {isOpen ? (
              <DirTree
                node={child}
                path={fullPath}
                depth={depth + 1}
                collapsed={collapsed}
                onToggleDir={onToggleDir}
              />
            ) : null}
          </div>
        );
      })}
      {files.map((f) => (
        <a
          key={`f:${f.path}`}
          href={`#file-${f.path}`}
          style={{ paddingLeft: `${0.5 + depth * 0.9 + 1.4}rem` }}
          className="flex items-center gap-2 rounded-md py-1 pr-2 text-sm text-muted hover:bg-surface-secondary hover:text-foreground"
        >
          <DiffStatusIcon status={f.status} />
          <span className="truncate">{f.path.split("/").pop()}</span>
        </a>
      ))}
    </>
  );
}

export function DiffFileSidebar({
  files,
  fileFilter,
  onFileFilter,
  enabledExts,
  onToggleExt,
  extCounts,
  query,
}: {
  files: HighlightedFile[];
  fileFilter: string;
  onFileFilter: (v: string) => void;
  enabledExts: Set<string>;
  onToggleExt: (e: string) => void;
  extCounts: Record<string, number>;
  query?: string;
}) {
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(new Set());
  const toggleDir = (p: string) =>
    setCollapsedDirs((s) => {
      const next = new Set(s);
      if (next.has(p)) next.delete(p);
      else next.add(p);
      return next;
    });

  const visible = files.filter(
    (f) =>
      f.path.toLowerCase().includes(fileFilter.toLowerCase()) &&
      enabledExts.has(ext(f.path)) &&
      (!query ||
        f.hunks.some((h) => h.lines.some((l) => l.content.toLowerCase().includes(query.toLowerCase())))),
  );
  const tree = buildTree(visible);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <div className="flex h-8 flex-1 items-center gap-2 rounded-lg border border-border bg-surface px-3 text-sm">
          <Search className="size-4 shrink-0 text-muted" />
          <input
            value={fileFilter}
            onChange={(e) => onFileFilter(e.target.value)}
            placeholder="Filter files..."
            className="w-full bg-transparent text-foreground outline-none placeholder:text-muted"
          />
        </div>
        <Popover>
          <Popover.Trigger>
            <button
              type="button"
              aria-label="Filter by file extension"
              className="flex size-8 items-center justify-center rounded-md border border-border text-muted hover:bg-surface-secondary hover:text-foreground"
            >
              <Filter className="size-4" />
            </button>
          </Popover.Trigger>
          <Popover.Content className="w-56 p-2">
            <p className="px-2 py-1 text-xs font-semibold text-muted">File extensions</p>
            {Object.entries(extCounts).map(([e, count]) => (
              <button
                key={e}
                type="button"
                onClick={() => onToggleExt(e)}
                className="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-sm hover:bg-surface-secondary"
              >
                <span className="flex items-center gap-2">
                  <span className="w-4 text-accent">{enabledExts.has(e) ? "✓" : ""}</span>
                  <span className="font-mono text-foreground">{e}</span>
                </span>
                <span className="rounded-full bg-surface-secondary px-2 text-xs text-muted">{count}</span>
              </button>
            ))}
          </Popover.Content>
        </Popover>
      </div>

      <div className="flex flex-col">
        {visible.length === 0 ? (
          <p className="px-2 py-1 text-sm text-muted">No files match.</p>
        ) : (
          <DirTree node={tree} path="" depth={0} collapsed={collapsedDirs} onToggleDir={toggleDir} />
        )}
      </div>
    </div>
  );
}
