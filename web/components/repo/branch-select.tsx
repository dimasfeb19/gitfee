"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import { Button, Popover } from "@heroui/react";
import { Check, ChevronDown, GitBranch, Search } from "lucide-react";
import { refHref } from "@/lib/utils";

export function BranchSelect({
  owner,
  repo,
  branches,
  tags,
  current,
  block = false,
}: {
  owner: string;
  repo: string;
  branches: string[];
  tags: string[];
  current: string;
  /** Fill the container width with the chevron pushed to the right (sidebar). */
  block?: boolean;
}) {
  const router = useRouter();
  const [tab, setTab] = useState<"branches" | "tags">("branches");
  const [q, setQ] = useState("");

  const source = tab === "branches" ? branches : tags;
  const list = source.filter((x) => x.toLowerCase().includes(q.toLowerCase()));
  const go = (ref: string) => router.push(refHref("tree", owner, repo, ref, ""));

  const tabBtn = (id: "branches" | "tags", label: string) => (
    <button
      type="button"
      onClick={() => {
        setTab(id);
        setQ("");
      }}
      className={`-mb-px border-b-2 px-3 py-2 text-sm ${
        tab === id
          ? "border-accent font-semibold text-foreground"
          : "border-transparent text-muted hover:text-foreground"
      }`}
    >
      {label}
    </button>
  );

  return (
    <Popover>
      <Button
        variant="outline"
        size="sm"
        aria-label="Switch branches or tags"
        className={block ? "w-full" : undefined}
      >
        <GitBranch className="size-4 shrink-0" />
        <span className={`truncate font-semibold ${block ? "flex-1 text-left" : ""}`}>
          {current}
        </span>
        <ChevronDown className="size-4 shrink-0 text-muted" />
      </Button>
      <Popover.Content className="w-72">
        <Popover.Dialog className="p-0">
          <div className="border-b border-border px-3 py-2 text-sm font-semibold text-foreground">
            Switch branches/tags
          </div>
          <div className="p-2">
            <div className="flex items-center gap-2 rounded-lg border border-border bg-surface px-2.5 py-1.5">
              <Search className="size-4 text-muted" />
              <input
                value={q}
                onChange={(e) => setQ(e.target.value)}
                placeholder={`Find a ${tab === "branches" ? "branch" : "tag"}...`}
                aria-label="Find a branch or tag"
                className="w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted"
              />
            </div>
          </div>
          <div className="flex border-b border-border px-2">
            {tabBtn("branches", "Branches")}
            {tabBtn("tags", "Tags")}
          </div>
          <ul className="max-h-64 overflow-y-auto py-1">
            {list.length === 0 ? (
              <li className="px-3 py-2 text-sm text-muted">
                Nothing to show{q ? ` for "${q}"` : ""}.
              </li>
            ) : (
              list.map((x) => {
                const active = x === current;
                return (
                  <li key={x}>
                    <button
                      type="button"
                      onClick={() => go(x)}
                      className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-sm text-foreground hover:bg-surface-secondary"
                    >
                      <Check className={`size-4 text-accent ${active ? "opacity-100" : "opacity-0"}`} />
                      <span className="truncate">{x}</span>
                      {active && tab === "branches" ? (
                        <span className="ml-auto rounded-full border border-border px-2 text-xs text-muted">
                          default
                        </span>
                      ) : null}
                    </button>
                  </li>
                );
              })
            )}
          </ul>
        </Popover.Dialog>
      </Popover.Content>
    </Popover>
  );
}
