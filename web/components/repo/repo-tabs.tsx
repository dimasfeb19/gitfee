"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import {
  Code2, CircleDot, GitPullRequest, Play, Table2, BookOpen, ShieldCheck, LineChart, Settings,
} from "lucide-react";
import { repoHref } from "@/lib/utils";

const PLACEHOLDER = [
  { key: "issues", label: "Issues", Icon: CircleDot },
  { key: "pulls", label: "Pull requests", Icon: GitPullRequest },
  { key: "actions", label: "Actions", Icon: Play },
  { key: "projects", label: "Projects", Icon: Table2 },
  { key: "wiki", label: "Wiki", Icon: BookOpen },
  { key: "security", label: "Security", Icon: ShieldCheck },
  { key: "insights", label: "Insights", Icon: LineChart },
];

const TAB = "-mb-px flex items-center gap-2 whitespace-nowrap border-b-2 px-3 pb-2.5 pt-1 text-sm transition-colors";

export function RepoTabs({
  owner,
  repo,
  canAdmin = false,
}: {
  owner: string;
  repo: string;
  canAdmin?: boolean;
}) {
  const pathname = usePathname();
  const codeActive =
    pathname === `/${owner}/${repo}` ||
    pathname.includes("/tree/") ||
    pathname.includes("/blob/") ||
    pathname.includes("/commits/");
  return (
    <nav className="flex gap-2 overflow-x-auto border-b border-border px-4 sm:px-6 lg:px-8">
      <Link
        href={repoHref(owner, repo)}
        className={`${TAB} ${
          codeActive
            ? "border-accent font-semibold text-foreground"
            : "border-transparent text-muted hover:border-border hover:text-foreground"
        }`}
      >
        <Code2 className="size-4" /> Code
      </Link>
      {PLACEHOLDER.map(({ key, label, Icon }) => (
        <span
          key={key}
          aria-disabled="true"
          title="Not implemented yet"
          className={`${TAB} cursor-default border-transparent text-muted hover:border-border`}
        >
          <Icon className="size-4" /> {label}
        </span>
      ))}
      {canAdmin ? (
        <Link
          href={`/${owner}/${repo}/settings/collaborators`}
          className={`${TAB} ${
            pathname.includes("/settings/")
              ? "border-accent font-semibold text-foreground"
              : "border-transparent text-muted hover:border-border hover:text-foreground"
          }`}
        >
          <Settings className="size-4" /> Settings
        </Link>
      ) : (
        <span
          aria-disabled="true"
          title="Not implemented yet"
          className={`${TAB} cursor-default border-transparent text-muted hover:border-border`}
        >
          <Settings className="size-4" /> Settings
        </span>
      )}
    </nav>
  );
}
