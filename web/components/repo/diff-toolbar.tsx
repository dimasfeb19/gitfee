"use client";

import { ArrowUp, Check, PanelLeft, Search, Settings } from "lucide-react";
import { Popover } from "@heroui/react";

function Row({ active, label, onClick }: { active: boolean; label: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-surface-secondary">
      <span className="w-4">{active ? <Check className="size-4 text-foreground" /> : null}</span>
      <span className="text-foreground">{label}</span>
    </button>
  );
}

export function DiffToolbar({
  sidebarCollapsed,
  onToggleSidebar,
  query,
  onQuery,
  layout,
  onLayout,
  hideWhitespace,
  onHideWhitespace,
  compact,
  onCompact,
}: {
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  query: string;
  onQuery: (v: string) => void;
  layout: "unified" | "split";
  onLayout: (l: "unified" | "split") => void;
  hideWhitespace: boolean;
  onHideWhitespace: () => void;
  compact: boolean;
  onCompact: () => void;
}) {
  return (
    <div className="flex items-center gap-2">
      <button type="button" onClick={onToggleSidebar} aria-label={sidebarCollapsed ? "Show files" : "Hide files"} className="flex size-8 items-center justify-center rounded-md border border-border text-muted hover:bg-surface-secondary hover:text-foreground">
        <PanelLeft className="size-4" />
      </button>
      <a href="#top" className="flex items-center gap-1 rounded-md border border-border px-2 py-1.5 text-sm text-muted hover:bg-surface-secondary hover:text-foreground">
        <ArrowUp className="size-4" /> Top
      </a>
      <div className="flex h-8 flex-1 items-center gap-2 rounded-lg border border-border bg-surface px-3 text-sm">
        <Search className="size-4 shrink-0 text-muted" />
        <input value={query} onChange={(e) => onQuery(e.target.value)} placeholder="Search within code" className="w-full bg-transparent text-foreground outline-none placeholder:text-muted" />
      </div>
      <Popover>
        <Popover.Trigger>
          <button type="button" aria-label="Diff settings" className="flex size-8 items-center justify-center rounded-md border border-border text-muted hover:bg-surface-secondary hover:text-foreground">
            <Settings className="size-4" />
          </button>
        </Popover.Trigger>
        <Popover.Content className="w-56 p-2">
          <p className="px-2 py-1 text-xs font-semibold text-muted">Layout</p>
          <Row active={layout === "unified"} label="Unified" onClick={() => onLayout("unified")} />
          <Row active={layout === "split"} label="Split" onClick={() => onLayout("split")} />
          <div className="my-1 border-t border-border" />
          <Row active={hideWhitespace} label="Hide whitespace" onClick={onHideWhitespace} />
          <Row active={compact} label="Compact line height" onClick={onCompact} />
        </Popover.Content>
      </Popover>
    </div>
  );
}
