import { Breadcrumbs } from "@heroui/react";
import { refHref, repoHref } from "@/lib/utils";
import { CopyButton } from "@/components/ui/copy-button";

export function PathBreadcrumbs({
  owner,
  repo,
  refName,
  path,
}: {
  owner: string;
  repo: string;
  refName: string;
  path: string; // "" for repo root
}) {
  const segments = path ? path.split("/") : [];
  return (
    <div className="flex min-w-0 items-center gap-1">
      <Breadcrumbs>
        <Breadcrumbs.Item href={repoHref(owner, repo)}>
          {owner}/{repo}
        </Breadcrumbs.Item>
        {segments.map((seg, i) => {
          const sub = segments.slice(0, i + 1).join("/");
          const isLast = i === segments.length - 1;
          return (
            <Breadcrumbs.Item
              key={sub}
              href={isLast ? undefined : refHref("tree", owner, repo, refName, sub)}
            >
              {seg}
            </Breadcrumbs.Item>
          );
        })}
      </Breadcrumbs>
      {path ? <CopyButton value={path} label="Copy path" iconOnly /> : null}
    </div>
  );
}
