import { TriangleAlert } from "lucide-react";
import { RepoNotFoundBody } from "@/components/repo/repo-not-found-body";

// Shown when a page under [owner]/[repo] calls notFound(): a missing blob/tree
// path or ref. A missing repo is caught higher up by the root not-found.
// Server component so it renders on the server; the path-aware text and link
// live in RepoNotFoundBody.
export default function RepoNotFound() {
  return (
    <div className="-mx-4 border-y border-border px-4 py-16 text-center sm:-mx-6 sm:px-6 lg:-mx-8 lg:px-8">
      <TriangleAlert className="mx-auto size-8 text-muted" strokeWidth={1.5} />
      <h1 className="mt-4 text-2xl font-bold text-foreground">
        404 - page not found
      </h1>
      <RepoNotFoundBody />
    </div>
  );
}
