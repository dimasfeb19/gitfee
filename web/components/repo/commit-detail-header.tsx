import NextLink from "next/link";
import { FileCode2 } from "lucide-react";

export function CommitDetailHeader({
  shortSha,
  browseHref,
}: {
  shortSha: string;
  browseHref: string;
}) {
  return (
    <div className="flex items-center justify-between gap-3">
      <h1 className="text-xl font-semibold text-foreground">
        Commit <span className="font-mono">{shortSha}</span>
      </h1>
      <NextLink
        href={browseHref}
        className="flex items-center gap-2 rounded-md border border-border px-3 py-1.5 text-sm text-muted hover:bg-surface-secondary hover:text-foreground"
      >
        <FileCode2 className="size-4" /> Browse files
      </NextLink>
    </div>
  );
}
