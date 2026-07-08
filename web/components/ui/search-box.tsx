"use client";

import { Search } from "lucide-react";

/** Inert search affordance (not implemented yet). */
export function SearchBox() {
  return (
    <div
      className="flex h-8 w-full max-w-sm items-center gap-2 rounded-lg border border-border bg-surface px-3 text-sm text-muted"
      aria-disabled="true"
      title="Search is not implemented yet"
    >
      <Search className="size-4 shrink-0" />
      <span className="flex-1 truncate">Type / to search</span>
      <kbd className="rounded border border-border px-1 text-xs">/</kbd>
    </div>
  );
}
