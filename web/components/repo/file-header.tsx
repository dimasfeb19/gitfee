"use client";

import Link from "next/link";
import { ChevronDown, Code2, Download, Pencil } from "lucide-react";
import { CopyButton } from "@/components/ui/copy-button";

/**
 * File header: Code/Blame tabs, line/LOC/size stats, and the
 * action cluster. Raw/Copy/Download/Edit are wired; Blame is decorative
 * (no backend). The `<>` button toggles the Symbols panel.
 */
export function FileHeader({
  lines,
  loc,
  sizeLabel,
  rawHref,
  content,
  symbolsOpen,
  onToggleSymbols,
  filename,
  editHref,
}: {
  lines: number;
  loc: number;
  sizeLabel: string;
  rawHref: string;
  content: string;
  symbolsOpen: boolean;
  onToggleSymbols: () => void;
  filename: string;
  editHref: string;
}) {
  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-border px-3 py-2">
      {/* Code / Blame tabs */}
      <div className="flex items-center overflow-hidden rounded-md border border-border">
        <span className="bg-surface-secondary px-3 py-1 text-sm font-medium text-foreground">
          Code
        </span>
        <span
          aria-disabled="true"
          title="Not implemented yet"
          className="border-l border-border px-3 py-1 text-sm text-muted"
        >
          Blame
        </span>
      </div>

      {/* Stats */}
      <span className="text-sm text-muted">
        {lines} lines ({loc} loc) · {sizeLabel}
      </span>

      {/* Actions */}
      <div className="ml-auto flex items-center gap-2">
        <CopyButton value={content} label="Copy raw file" iconOnly />
        {/* Raw / Download / Edit as one segmented button group */}
        <div className="flex items-center divide-x divide-border overflow-hidden rounded-md border border-border">
          <a
            href={rawHref}
            target="_blank"
            rel="noreferrer"
            className="flex h-8 items-center px-3 text-sm text-muted hover:bg-surface-secondary hover:text-foreground"
          >
            Raw
          </a>
          <a
            href={rawHref}
            download={filename}
            title="Download raw file"
            aria-label="Download raw file"
            className="flex h-8 w-8 items-center justify-center text-muted hover:bg-surface-secondary hover:text-foreground"
          >
            <Download className="size-4" />
          </a>
          <Link
            href={editHref}
            title="Edit this file"
            aria-label="Edit this file"
            className="flex h-8 items-center gap-1 px-2 text-muted hover:bg-surface-secondary hover:text-foreground"
          >
            <Pencil className="size-4" />
            <ChevronDown className="size-3.5" />
          </Link>
        </div>
        <button
          type="button"
          onClick={onToggleSymbols}
          aria-pressed={symbolsOpen}
          title={symbolsOpen ? "Close symbols panel" : "Open symbols panel"}
          aria-label={symbolsOpen ? "Close symbols panel" : "Open symbols panel"}
          className={`flex size-8 items-center justify-center rounded-md border border-border hover:bg-surface-secondary hover:text-foreground ${
            symbolsOpen ? "bg-surface-secondary text-foreground" : "text-muted"
          }`}
        >
          <Code2 className="size-4" />
        </button>
      </div>
    </div>
  );
}
