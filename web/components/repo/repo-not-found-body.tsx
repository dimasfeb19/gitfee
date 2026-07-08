"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

// not-found.tsx gets no params, so read the path here with usePathname to build
// the message. A leaf, so the boundary itself can stay server-rendered.
export function RepoNotFoundBody() {
  const pathname = usePathname();
  const [owner, repo, kind, ref, ...rest] = pathname
    .split("/")
    .filter(Boolean)
    .map((s) => decodeURIComponent(s));
  const path = rest.join("/");

  let detail: React.ReactNode;
  if ((kind === "blob" || kind === "tree") && path) {
    detail = (
      <>
        The <RefChip>{ref}</RefChip> branch of <strong>{repo}</strong> does not contain the path{" "}
        <strong>{path}</strong>.
      </>
    );
  } else if (kind === "commit" && ref) {
    detail = (
      <>
        <strong>{repo}</strong> does not contain the commit <strong>{ref}</strong>.
      </>
    );
  } else if ((kind === "commits" || kind === "tree" || kind === "blob") && ref) {
    detail = (
      <>
        The <RefChip>{ref}</RefChip> branch of <strong>{repo}</strong> does not exist.
      </>
    );
  } else {
    detail = (
      <>
        We couldn&apos;t find that page in <strong>{owner}/{repo}</strong>.
      </>
    );
  }

  return (
    <>
      <p className="mt-2 text-muted">{detail}</p>
      <Link
        href={`/${owner}/${repo}`}
        className="mt-6 inline-block rounded-md bg-accent px-4 py-2 text-sm font-semibold text-accent-foreground hover:opacity-90"
      >
        Return to the repository overview
      </Link>
    </>
  );
}

function RefChip({ children }: { children: React.ReactNode }) {
  return (
    <span className="rounded-md bg-surface-secondary px-1.5 py-0.5 font-mono text-sm text-foreground">
      {children}
    </span>
  );
}
