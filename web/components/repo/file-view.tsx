"use client";

import { useState } from "react";
import { SYMBOLS_COLLAPSED_COOKIE } from "@/lib/utils";
import { FileHeader } from "@/components/repo/file-header";
import { SymbolsPanel } from "@/components/repo/symbols-panel";

/**
 * File-content shell: commit bar on top, then a code card beside a separate
 * Symbols card. Server-rendered `commitBar` and `code` nodes are passed in so
 * shiki stays on the server. The Symbols panel's open state persists in a
 * cookie (seeded server-side via `initialSymbolsOpen` to avoid a reload flash).
 */
export function FileView({
  commitBar,
  code,
  filename,
  lines,
  loc,
  sizeLabel,
  rawHref,
  content,
  editHref,
  initialSymbolsOpen = true,
}: {
  commitBar: React.ReactNode;
  code: React.ReactNode;
  filename: string;
  lines: number;
  loc: number;
  sizeLabel: string;
  rawHref: string;
  content: string;
  editHref: string;
  /** Server-read cookie value so SSR and the first client render agree. */
  initialSymbolsOpen?: boolean;
}) {
  const [symbolsOpen, setSymbolsOpen] = useState(initialSymbolsOpen);

  // Persist the panel state (value "1" = collapsed), mirroring the Files tree.
  const setSymbols = (next: boolean) => {
    setSymbolsOpen(next);
    document.cookie = `${SYMBOLS_COLLAPSED_COOKIE}=${next ? "0" : "1"}; path=/; max-age=31536000; samesite=lax`;
  };

  return (
    <div className="flex flex-col gap-3">
      {commitBar}
      <div className="flex flex-col gap-4 lg:flex-row">
        {/* Code card: header + highlighted source */}
        <div className="min-w-0 flex-1 overflow-hidden rounded-[var(--radius)] border border-border">
          <FileHeader
            lines={lines}
            loc={loc}
            sizeLabel={sizeLabel}
            rawHref={rawHref}
            content={content}
            editHref={editHref}
            filename={filename}
            symbolsOpen={symbolsOpen}
            onToggleSymbols={() => setSymbols(!symbolsOpen)}
          />
          {code}
        </div>
        {/* Symbols: a separate card beside the code, with a gap between them */}
        {symbolsOpen ? (
          <div className="shrink-0 overflow-hidden rounded-[var(--radius)] border border-border lg:w-72">
            <SymbolsPanel onClose={() => setSymbols(false)} />
          </div>
        ) : null}
      </div>
    </div>
  );
}
