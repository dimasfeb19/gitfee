"use client";

import NextLink from "next/link";
import { ChevronDown, ChevronRight, Code2, FileText, MoreHorizontal } from "lucide-react";
import type { HighlightedFile } from "@/lib/highlight-diff";
import { refHref } from "@/lib/utils";
import { CopyButton } from "@/components/ui/copy-button";
import { DiffStatBar } from "@/components/repo/diff-stat-bar";
import { DiffStatusIcon } from "@/components/repo/diff-status-icon";
import { UnifiedDiff } from "@/components/repo/unified-diff";
import { SplitDiff } from "@/components/repo/split-diff";

export function FileDiffCard({
  file,
  owner,
  repo,
  sha,
  collapsed,
  onToggle,
  layout,
  query,
  hideWhitespace,
  compact,
}: {
  file: HighlightedFile;
  owner: string;
  repo: string;
  sha: string;
  collapsed: boolean;
  onToggle: () => void;
  layout: "unified" | "split";
  query: string;
  hideWhitespace: boolean;
  compact: boolean;
}) {
  const blobHref = refHref("blob", owner, repo, sha, file.path);
  return (
    <div id={`file-${file.path}`} className="overflow-hidden rounded-[var(--radius)] border border-border">
      <div className="flex flex-wrap items-center gap-2 border-b border-border bg-surface-secondary px-3 py-2">
        <button type="button" onClick={onToggle} aria-label={collapsed ? "Expand file" : "Collapse file"} className="text-muted hover:text-foreground">
          {collapsed ? <ChevronRight className="size-4" /> : <ChevronDown className="size-4" />}
        </button>
        <DiffStatusIcon status={file.status} />
        <span className="font-mono text-sm text-foreground">{file.path}</span>
        <CopyButton value={file.path} label="Copy path" iconOnly />
        <span className="ml-auto flex items-center gap-3">
          <DiffStatBar additions={file.additions} deletions={file.deletions} />
          <NextLink href={blobHref} title="View file" aria-label="View file" className="text-muted hover:text-foreground">
            <Code2 className="size-4" />
          </NextLink>
          <NextLink href={blobHref} title="View file content" aria-label="View file content" className="text-muted hover:text-foreground">
            <FileText className="size-4" />
          </NextLink>
          <span aria-disabled="true" title="Not implemented yet" className="text-muted">
            <MoreHorizontal className="size-4" />
          </span>
        </span>
      </div>
      {collapsed ? null : file.is_binary ? (
        <p className="px-3 py-4 text-sm text-muted">Binary file not shown.</p>
      ) : file.hunks.length === 0 ? (
        <p className="px-3 py-4 text-sm text-muted">No changes to display.</p>
      ) : layout === "split" ? (
        <SplitDiff hunks={file.hunks} query={query} hideWhitespace={hideWhitespace} compact={compact} />
      ) : (
        <UnifiedDiff hunks={file.hunks} query={query} hideWhitespace={hideWhitespace} compact={compact} />
      )}
    </div>
  );
}
