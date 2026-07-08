"use client";

import Link from "next/link";
import { repoHref } from "@/lib/utils";

export function EditorHeader({
  owner,
  repo,
  refName,
  dirSegments,
  filename,
  onFilename,
  cancelHref,
  onCommit,
  commitDisabled,
}: {
  owner: string;
  repo: string;
  refName: string;
  dirSegments: string[];
  filename: string;
  onFilename: (v: string) => void;
  cancelHref: string;
  onCommit: () => void;
  commitDisabled: boolean;
}) {
  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-border pb-3">
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5 text-sm">
        <Link href={repoHref(owner, repo)} className="font-semibold text-accent">
          {repo}
        </Link>
        <span className="text-muted">/</span>
        {dirSegments.map((seg, i) => (
          <span key={`${seg}-${i}`} className="flex items-center gap-1.5">
            <span className="text-accent">{seg}</span>
            <span className="text-muted">/</span>
          </span>
        ))}
        <input
          value={filename}
          onChange={(e) => onFilename(e.target.value)}
          placeholder="Name your file..."
          aria-label="File name"
          className="min-w-48 rounded-md border border-border bg-surface px-2 py-1 text-sm text-foreground outline-none focus:border-accent"
        />
        <span className="text-muted">in</span>
        <span className="rounded-md bg-surface-secondary px-1.5 py-0.5 font-mono text-xs text-accent">
          {refName}
        </span>
      </div>
      <div className="flex items-center gap-2">
        <Link
          href={cancelHref}
          className="rounded-md border border-border px-3 py-1.5 text-sm text-foreground hover:bg-surface-secondary"
        >
          Cancel changes
        </Link>
        <button
          type="button"
          onClick={onCommit}
          disabled={commitDisabled}
          className="rounded-md bg-accent px-3 py-1.5 text-sm font-semibold text-accent-foreground hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
        >
          Commit changes...
        </button>
      </div>
    </div>
  );
}
