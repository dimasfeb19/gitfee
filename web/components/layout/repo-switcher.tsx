"use client";

import { useEffect, useState } from "react";
import { Button, Link, Popover } from "@heroui/react";
import { Book, Check, ChevronDown, Search } from "lucide-react";
import type { RepoRef } from "@/lib/api";
import { repoHref } from "@/lib/utils";

/** "Switch repository" dropdown on the repo name in the header. */
export function RepoSwitcher({ owner, repo }: { owner: string; repo: string }) {
  const [repos, setRepos] = useState<RepoRef[]>([]);
  const [q, setQ] = useState("");

  useEffect(() => {
    let live = true;
    fetch("/api/repos")
      .then((r) => (r.ok ? r.json() : []))
      .then((data: RepoRef[]) => {
        if (live) setRepos(Array.isArray(data) ? data : []);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);

  const filtered = repos.filter((r) =>
    `${r.owner}/${r.name}`.toLowerCase().includes(q.toLowerCase()),
  );

  return (
    <Popover>
      <Button variant="ghost" size="sm" className="gap-1 px-2 font-semibold text-foreground">
        {repo}
        <ChevronDown className="size-4 text-muted" />
      </Button>
      <Popover.Content className="w-80">
        <Popover.Dialog className="p-0">
          <div className="border-b border-border px-3 py-2 text-sm font-semibold text-foreground">
            Switch repository
          </div>
          <div className="p-2">
            <div className="flex items-center gap-2 rounded-lg border border-border bg-surface px-2.5 py-1.5">
              <Search className="size-4 text-muted" />
              <input
                value={q}
                onChange={(e) => setQ(e.target.value)}
                placeholder="Search repositories"
                aria-label="Search repositories"
                className="w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted"
              />
            </div>
          </div>
          <ul className="max-h-72 overflow-y-auto pb-2">
            {filtered.length === 0 ? (
              <li className="px-3 py-2 text-sm text-muted">No repositories found.</li>
            ) : (
              filtered.map((r) => {
                const active = r.owner === owner && r.name === repo;
                return (
                  <li key={`${r.owner}/${r.name}`}>
                    <Link
                      href={repoHref(r.owner, r.name)}
                      className="flex items-center gap-2 px-3 py-1.5 text-sm text-foreground no-underline hover:bg-surface-secondary"
                    >
                      <Check className={`size-4 text-accent ${active ? "opacity-100" : "opacity-0"}`} />
                      <Book className="size-4 text-muted" />
                      <span className="truncate">
                        {r.owner}/{r.name}
                      </span>
                    </Link>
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
