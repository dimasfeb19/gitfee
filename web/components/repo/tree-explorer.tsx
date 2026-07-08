"use client";

import { useState } from "react";
import { PanelLeft, Plus, Search } from "lucide-react";
import type { TreeEntry } from "@/lib/api";
import { FILES_COLLAPSED_COOKIE } from "@/lib/utils";
import { BranchSelect } from "@/components/repo/branch-select";
import { FileTree } from "@/components/repo/file-tree";
import { GoToFile } from "@/components/repo/go-to-file";

/**
 * Two-pane tree view with a collapsible Files sidebar. Collapse state persists in
 * localStorage; when collapsed the branch selector + go-to-file move into a top
 * toolbar so they stay reachable. `breadcrumb`/`actions`/`children` are rendered
 * (server) content placed by this client shell.
 */
export function TreeExplorer({
  owner,
  repo,
  refName,
  branches,
  tags,
  rootEntries,
  currentPath,
  breadcrumb,
  actions,
  children,
  initialCollapsed = false,
}: {
  owner: string;
  repo: string;
  refName: string;
  branches: string[];
  tags: string[];
  rootEntries: TreeEntry[];
  currentPath: string;
  breadcrumb: React.ReactNode;
  actions: React.ReactNode;
  children: React.ReactNode;
  /** Server-read cookie value so the initial render matches (no reload flash). */
  initialCollapsed?: boolean;
}) {
  const [collapsed, setCollapsed] = useState(initialCollapsed);

  const toggle = () =>
    setCollapsed((c) => {
      const next = !c;
      document.cookie = `${FILES_COLLAPSED_COOKIE}=${next ? "1" : "0"}; path=/; max-age=31536000; samesite=lax`;
      return next;
    });

  const branchSelect = (block: boolean) => (
    <BranchSelect
      owner={owner}
      repo={repo}
      branches={branches}
      tags={tags}
      current={refName}
      block={block}
    />
  );

  // Initial state comes from the server-read cookie, so SSR and the first client
  // render agree: no hydration mismatch and no expand/collapse flash on reload.
  if (collapsed) {
    return (
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          <button
            type="button"
            onClick={toggle}
            title="Expand file tree"
            aria-label="Expand file tree"
            className="flex size-8 shrink-0 items-center justify-center rounded-md border border-border text-muted hover:bg-surface-secondary"
          >
            <PanelLeft className="size-4" />
          </button>
          {branchSelect(false)}
          {breadcrumb}
          <div className="ml-auto flex items-center gap-2">
            <span className="hidden md:block">
              <GoToFile owner={owner} repo={repo} refName={refName} />
            </span>
            {actions}
          </div>
        </div>
        {children}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-6 lg:flex-row">
      <aside className="w-full shrink-0 lg:w-72">
        <div className="mb-3 flex items-center gap-2">
          <button
            type="button"
            onClick={toggle}
            title="Collapse file tree"
            aria-label="Collapse file tree"
            className="flex size-7 items-center justify-center rounded-md text-muted hover:bg-surface-secondary"
          >
            <PanelLeft className="size-4" />
          </button>
          <span className="text-sm font-semibold text-foreground">Files</span>
        </div>

        <div className="mb-2 flex items-center gap-2">
          <div className="min-w-0 flex-1">{branchSelect(true)}</div>
          <div className="flex shrink-0 items-center divide-x divide-border overflow-hidden rounded-md border border-border">
            <span
              title="Not implemented yet"
              aria-disabled="true"
              className="flex size-8 items-center justify-center text-muted hover:bg-surface-secondary"
            >
              <Plus className="size-4" />
            </span>
            <span
              title="Search is not implemented yet"
              aria-disabled="true"
              className="flex size-8 items-center justify-center text-muted hover:bg-surface-secondary"
            >
              <Search className="size-4" />
            </span>
          </div>
        </div>

        <div className="mb-3">
          <GoToFile owner={owner} repo={repo} refName={refName} block />
        </div>

        <FileTree
          owner={owner}
          repo={repo}
          refName={refName}
          entries={rootEntries}
          currentPath={currentPath}
        />
      </aside>

      <div className="min-w-0 flex-1">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          {breadcrumb}
          {actions}
        </div>
        {children}
      </div>
    </div>
  );
}
