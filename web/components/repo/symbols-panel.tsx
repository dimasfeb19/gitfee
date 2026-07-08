"use client";

import { Search, X } from "lucide-react";
import { EmptyState } from "@/components/ui/empty-state";

/**
 * Right-hand "Symbols" panel for the file view. Chrome only; symbol indexing
 * has no backend yet, so the body is an empty state.
 */
export function SymbolsPanel({ onClose }: { onClose: () => void }) {
  return (
    <aside className="w-full">
      <div className="flex items-center justify-between px-4 py-3">
        <h2 className="text-sm font-semibold text-foreground">Symbols</h2>
        <button
          type="button"
          onClick={onClose}
          title="Close symbols panel"
          aria-label="Close symbols panel"
          className="flex size-7 items-center justify-center rounded-md text-muted hover:bg-surface-secondary hover:text-foreground"
        >
          <X className="size-4" />
        </button>
      </div>
      <p className="px-4 pb-3 text-sm text-muted">
        Find definitions and references for functions and other symbols in this file.
      </p>
      <div className="px-4 pb-3">
        <div
          className="flex h-8 w-full items-center gap-2 rounded-lg border border-border bg-surface px-3 text-sm text-muted"
          aria-disabled="true"
          title="Symbol filtering is not implemented yet"
        >
          <Search className="size-4 shrink-0" />
          <span className="flex-1 truncate">Filter symbols</span>
        </div>
      </div>
      <div className="px-4 pb-4">
        <EmptyState
          title="Symbols aren't available yet"
          detail="Symbol indexing for this file hasn't been implemented."
        />
      </div>
    </aside>
  );
}
