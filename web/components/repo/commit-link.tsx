"use client";

import { useState } from "react";
import NextLink from "next/link";
import { Avatar, Tooltip } from "@heroui/react";
import { GitCommitHorizontal } from "lucide-react";
import type { CommitDetail } from "@/lib/api";
import { commitShaHref, initials } from "@/lib/utils";
import { RelativeTime } from "@/components/ui/relative-time";
import { DiffStatBar } from "@/components/repo/diff-stat-bar";

/** Parse "Co-authored-by: Name <email>" trailers into display names. */
function coAuthors(message: string): string[] {
  return message
    .split("\n")
    .map((l) => l.match(/^co-authored-by:\s*(.+?)\s*</i)?.[1])
    .filter((n): n is string => Boolean(n));
}

/** Short-SHA link that lazily loads a commit hovercard. */
export function CommitLink({ owner, repo, sha }: { owner: string; repo: string; sha: string }) {
  const [detail, setDetail] = useState<CommitDetail | null>(null);
  const [error, setError] = useState(false);
  const short = sha.slice(0, 7);

  const load = () => {
    if (detail || error) return;
    const q = `owner=${encodeURIComponent(owner)}&repo=${encodeURIComponent(repo)}&sha=${encodeURIComponent(sha)}`;
    fetch(`/api/commit?${q}`)
      .then((r) => (r.ok ? (r.json() as Promise<CommitDetail>) : Promise.reject(new Error("load failed"))))
      .then(setDetail)
      .catch(() => setError(true));
  };

  const subject = detail?.message.split("\n")[0] ?? "";
  const body = detail ? detail.message.split("\n").slice(1).join("\n").trim() : "";
  const cos = detail ? coAuthors(detail.message) : [];

  return (
    <Tooltip delay={300}>
      <Tooltip.Trigger onMouseEnter={load} onFocus={load}>
        <NextLink
          href={commitShaHref(owner, repo, sha)}
          className="font-mono text-sm text-accent hover:underline"
        >
          {short}
        </NextLink>
      </Tooltip.Trigger>
      <Tooltip.Content className="w-96 max-w-[90vw] p-0">
        {!detail && !error ? (
          <div className="p-4 text-sm text-muted">Loading commit...</div>
        ) : error ? (
          <div className="p-4 text-sm text-muted">Could not load commit.</div>
        ) : detail ? (
          <div>
            <div className="flex gap-3 p-4">
              <GitCommitHorizontal className="mt-0.5 size-5 shrink-0 text-muted" />
              <div className="min-w-0 flex-1">
                <p className="font-semibold text-foreground">{subject}</p>
                {body ? (
                  <pre className="mt-1 whitespace-pre-wrap font-mono text-xs text-muted">{body}</pre>
                ) : null}
                <div className="mt-3">
                  <DiffStatBar additions={detail.additions} deletions={detail.deletions} />
                </div>
              </div>
            </div>
            <div className="flex items-center gap-2 border-t border-border px-4 py-3 text-sm">
              <Avatar className="size-5">
                <Avatar.Fallback>{initials(detail.author_name)}</Avatar.Fallback>
              </Avatar>
              <span className="font-semibold text-foreground">{detail.author_name}</span>
              {cos.length ? (
                <span className="text-muted">
                  and <span className="font-semibold text-foreground">{cos.join(", ")}</span>
                </span>
              ) : null}
              <span className="text-muted">committed</span>
              <RelativeTime iso={detail.date} />
            </div>
          </div>
        ) : null}
      </Tooltip.Content>
    </Tooltip>
  );
}
