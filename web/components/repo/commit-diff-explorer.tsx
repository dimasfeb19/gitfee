"use client";

import { useMemo, useState } from "react";
import type { HighlightedFile } from "@/lib/highlight-diff";
import { COMMIT_SIDEBAR_COOKIE, DIFF_LAYOUT_COOKIE } from "@/lib/utils";
import { DiffFileSidebar } from "@/components/repo/diff-file-sidebar";
import { DiffToolbar } from "@/components/repo/diff-toolbar";
import { FileDiffCard } from "@/components/repo/file-diff-card";
import { CommentsPlaceholder } from "@/components/repo/comments-placeholder";

const setCookie = (name: string, value: string) => {
  document.cookie = `${name}=${value}; path=/; max-age=31536000; samesite=lax`;
};

function ext(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base.includes(".") ? `.${base.split(".").pop()}` : "(none)";
}

export function CommitDiffExplorer({
  owner,
  repo,
  sha,
  files,
  initialLayout,
  initialSidebarCollapsed,
}: {
  owner: string;
  repo: string;
  sha: string;
  files: HighlightedFile[];
  initialLayout: "unified" | "split";
  initialSidebarCollapsed: boolean;
}) {
  const [layout, setLayout] = useState(initialLayout);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(initialSidebarCollapsed);
  const [fileFilter, setFileFilter] = useState("");
  const [query, setQuery] = useState("");
  const [hideWhitespace, setHideWhitespace] = useState(false);
  const [compact, setCompact] = useState(false);
  const [collapsedFiles, setCollapsedFiles] = useState<Set<string>>(new Set());

  const extCounts = useMemo(() => {
    const m: Record<string, number> = {};
    for (const f of files) m[ext(f.path)] = (m[ext(f.path)] ?? 0) + 1;
    return m;
  }, [files]);
  const [enabledExts, setEnabledExts] = useState<Set<string>>(
    () => new Set(Object.keys(extCounts)),
  );

  const chooseLayout = (l: "unified" | "split") => {
    setLayout(l);
    setCookie(DIFF_LAYOUT_COOKIE, l);
  };
  const toggleSidebar = () => {
    setSidebarCollapsed((c) => {
      const next = !c;
      setCookie(COMMIT_SIDEBAR_COOKIE, next ? "1" : "0");
      return next;
    });
  };
  const toggleExt = (e: string) =>
    setEnabledExts((s) => {
      const next = new Set(s);
      if (next.has(e)) next.delete(e);
      else next.add(e);
      return next;
    });
  const toggleFile = (path: string) =>
    setCollapsedFiles((s) => {
      const next = new Set(s);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });

  const visibleFiles = files.filter((f) => {
    if (!f.path.toLowerCase().includes(fileFilter.toLowerCase())) return false;
    if (!enabledExts.has(ext(f.path))) return false;
    if (query) {
      const hit = f.hunks.some((h) =>
        h.lines.some((l) => l.content.toLowerCase().includes(query.toLowerCase())),
      );
      if (!hit) return false;
    }
    return true;
  });

  return (
    <div id="top" className="flex flex-col gap-4 lg:flex-row">
      {sidebarCollapsed ? null : (
        <aside className="w-full shrink-0 lg:w-72">
          <DiffFileSidebar
            files={files}
            fileFilter={fileFilter}
            onFileFilter={setFileFilter}
            enabledExts={enabledExts}
            onToggleExt={toggleExt}
            extCounts={extCounts}
            query={query}
          />
        </aside>
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-3">
        <DiffToolbar
          sidebarCollapsed={sidebarCollapsed}
          onToggleSidebar={toggleSidebar}
          query={query}
          onQuery={setQuery}
          layout={layout}
          onLayout={chooseLayout}
          hideWhitespace={hideWhitespace}
          onHideWhitespace={() => setHideWhitespace((v) => !v)}
          compact={compact}
          onCompact={() => setCompact((v) => !v)}
        />
        {visibleFiles.length === 0 ? (
          <p className="rounded-[var(--radius)] border border-border p-4 text-sm text-muted">
            No files match the current filters.
          </p>
        ) : (
          visibleFiles.map((f) => (
            <FileDiffCard
              key={f.path}
              file={f}
              owner={owner}
              repo={repo}
              sha={sha}
              collapsed={collapsedFiles.has(f.path)}
              onToggle={() => toggleFile(f.path)}
              layout={layout}
              query={query}
              hideWhitespace={hideWhitespace}
              compact={compact}
            />
          ))
        )}
        <CommentsPlaceholder />
      </div>
    </div>
  );
}
