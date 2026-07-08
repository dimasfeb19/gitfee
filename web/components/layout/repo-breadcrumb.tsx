"use client";

import { usePathname } from "next/navigation";
import { RepoSwitcher } from "@/components/layout/repo-switcher";

/** Shows `owner / repo` in the global header when on a repo route (repo is a switcher). */
export function RepoBreadcrumb() {
  const pathname = usePathname();
  const segs = pathname.split("/").filter(Boolean);
  if (segs.length < 2) return null;
  const [owner, repo] = segs;
  return (
    <div className="flex items-center gap-1.5 text-sm">
      {/* owner pages don't exist yet, so plain text, not a broken link */}
      <span className="text-muted">{owner}</span>
      <span className="text-muted">/</span>
      <RepoSwitcher owner={owner} repo={repo} />
    </div>
  );
}
