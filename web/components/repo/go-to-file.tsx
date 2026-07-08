"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { Loader2, Search, X } from "lucide-react";
import type { EntryKind } from "@/lib/api";
import { fileIconName, refHref } from "@/lib/utils";
import { FileIcon } from "@/components/ui/file-icon";

type Entry = { path: string; kind: EntryKind };

/** "Go to file" finder: a text field that lazily loads the repo's flat file
 *  list on the first keystroke, then filters as you type. */
export function GoToFile({
  owner,
  repo,
  refName,
  block = false,
}: {
  owner: string;
  repo: string;
  refName: string;
  block?: boolean;
}) {
  const router = useRouter();
  const [q, setQ] = useState("");
  const [items, setItems] = useState<Entry[] | null>(null);
  const [loading, setLoading] = useState(false);

  const query = q.trim().toLowerCase();

  // Load the flat tree once, only after the user starts typing.
  useEffect(() => {
    if (!query || items !== null || loading) return;
    setLoading(true);
    fetch(
      `/api/tree/flat?owner=${encodeURIComponent(owner)}&repo=${encodeURIComponent(repo)}&ref=${encodeURIComponent(refName)}`,
    )
      .then((r) => (r.ok ? r.json() : []))
      .then((d: Entry[]) => setItems(Array.isArray(d) ? d : []))
      .catch(() => setItems([]))
      .finally(() => setLoading(false));
  }, [query, items, loading, owner, repo, refName]);

  const results = (items ?? [])
    .filter((e) => e.path.toLowerCase().includes(query))
    .slice(0, 100);

  const open = query.length > 0;

  const go = (e: Entry) => {
    setQ("");
    router.push(refHref(e.kind, owner, repo, refName, e.path));
  };

  const iconFor = (e: Entry) =>
    e.kind === "tree" ? "vscode-icons:default-folder" : fileIconName({ name: e.path, kind: e.kind });

  return (
    <div className={`relative ${block ? "w-full" : "w-64"}`}>
      <div className="flex items-center gap-2 rounded-md border border-border bg-surface px-2.5 py-1.5">
        <Search className="size-4 shrink-0 text-muted" />
        <input
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setQ("")}
          placeholder="Go to file"
          aria-label="Go to file"
          className="w-full bg-transparent text-sm text-foreground outline-none placeholder:text-muted"
        />
        {q ? (
          <button
            type="button"
            onClick={() => setQ("")}
            aria-label="Clear"
            className="shrink-0 text-muted hover:text-foreground"
          >
            <X className="size-4" />
          </button>
        ) : (
          <kbd className="shrink-0 rounded border border-border px-1 text-xs text-muted">T</kbd>
        )}
      </div>

      {open ? (
        <div className="absolute left-0 z-30 mt-1 w-full min-w-[18rem] overflow-hidden rounded-md border border-border bg-overlay shadow-lg">
          <ul className="max-h-80 overflow-y-auto py-1">
            {loading && items === null ? (
              <li className="flex items-center gap-2 px-3 py-2 text-sm text-muted">
                <Loader2 className="size-4 animate-spin" /> Loading files...
              </li>
            ) : results.length === 0 ? (
              <li className="px-3 py-2 text-sm text-muted">No files found.</li>
            ) : (
              results.map((e) => (
                <li key={e.path}>
                  <button
                    type="button"
                    onMouseDown={(ev) => ev.preventDefault()}
                    onClick={() => go(e)}
                    className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-sm text-foreground hover:bg-surface-secondary"
                  >
                    <FileIcon icon={iconFor(e)} className="shrink-0 text-base" />
                    <span className="truncate">{e.path}</span>
                  </button>
                </li>
              ))
            )}
          </ul>
        </div>
      ) : null}
    </div>
  );
}
