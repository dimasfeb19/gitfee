import { Card, Link } from "@heroui/react";
import type { RepoRef } from "@/lib/api";
import { repoHref } from "@/lib/utils";
import { EmptyState } from "@/components/ui/empty-state";

export function RepoList({ repos }: { repos: RepoRef[] }) {
  if (repos.length === 0) {
    return <EmptyState title="No repositories yet." />;
  }
  return (
    <div className="flex flex-col gap-3">
      {repos.map((r) => (
        <Card key={`${r.owner}/${r.name}`}>
          <Card.Header>
            <Card.Title>
              <Link href={repoHref(r.owner, r.name)}>
                {r.owner}/{r.name}
              </Link>
            </Card.Title>
          </Card.Header>
        </Card>
      ))}
    </div>
  );
}
