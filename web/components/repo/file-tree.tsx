"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { ChevronRight } from "lucide-react";
import type { TreeEntry } from "@/lib/api";
import { entryHref, fileIconName, sortEntries } from "@/lib/utils";
import { FileIcon } from "@/components/ui/file-icon";

const ROW =
  "flex w-full items-center gap-2 rounded-md py-1.5 pr-2 text-sm no-underline transition-colors";
const indent = (depth: number) => ({ paddingLeft: `${depth * 16 + 8}px` });

function TreeNode({
  owner,
  repo,
  refName,
  entry,
  parentPath,
  depth,
  currentPath,
}: {
  owner: string;
  repo: string;
  refName: string;
  entry: TreeEntry;
  parentPath: string;
  depth: number;
  currentPath: string;
}) {
  const path = parentPath ? `${parentPath}/${entry.name}` : entry.name;
  const isDir = entry.kind === "tree";
  const onPath = currentPath === path || currentPath.startsWith(`${path}/`);
  const active = currentPath === path;
  const [open, setOpen] = useState(isDir && onPath);
  const [children, setChildren] = useState<TreeEntry[] | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!isDir || !open || children !== null || loading) return;
    setLoading(true);
    fetch(
      `/api/tree?owner=${encodeURIComponent(owner)}&repo=${encodeURIComponent(repo)}&ref=${encodeURIComponent(refName)}&path=${encodeURIComponent(path)}`,
    )
      .then((r) => (r.ok ? r.json() : []))
      .then((d: TreeEntry[]) => setChildren(sortEntries(Array.isArray(d) ? d : [])))
      .catch(() => setChildren([]))
      .finally(() => setLoading(false));
  }, [isDir, open, children, loading, owner, repo, refName, path]);

  if (!isDir) {
    return (
      <Link
        href={entryHref(owner, repo, refName, parentPath, entry)}
        style={indent(depth)}
        className={`${ROW} ${active ? "bg-surface-secondary font-medium text-foreground" : "text-muted hover:bg-surface-secondary hover:text-foreground"}`}
      >
        <span className="w-4 shrink-0" />
        <FileIcon icon={fileIconName(entry)} className="shrink-0 text-sm" />
        <span className="truncate">{entry.name}</span>
      </Link>
    );
  }

  return (
    <div>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        style={indent(depth)}
        className={`${ROW} text-left ${active ? "bg-surface-secondary font-medium text-foreground" : "text-foreground hover:bg-surface-secondary"}`}
      >
        <ChevronRight
          className={`size-4 shrink-0 text-muted transition-transform ${open ? "rotate-90" : ""}`}
        />
        <FileIcon icon="vscode-icons:default-folder" className="shrink-0 text-sm" />
        <span className="truncate">{entry.name}</span>
      </button>
      {open ? (
        <div>
          {children === null ? (
            <div style={indent(depth + 1)} className="py-1 text-xs text-muted">
              Loading...
            </div>
          ) : (
            children.map((c) => (
              <TreeNode
                key={c.name}
                owner={owner}
                repo={repo}
                refName={refName}
                entry={c}
                parentPath={path}
                depth={depth + 1}
                currentPath={currentPath}
              />
            ))
          )}
        </div>
      ) : null}
    </div>
  );
}

/** Recursive, lazy-loaded repo file tree for the Files sidebar. */
export function FileTree({
  owner,
  repo,
  refName,
  entries,
  currentPath,
}: {
  owner: string;
  repo: string;
  refName: string;
  entries: TreeEntry[];
  currentPath: string;
}) {
  return (
    <div className="flex flex-col">
      {sortEntries(entries).map((e) => (
        <TreeNode
          key={e.name}
          owner={owner}
          repo={repo}
          refName={refName}
          entry={e}
          parentPath=""
          depth={0}
          currentPath={currentPath}
        />
      ))}
    </div>
  );
}
