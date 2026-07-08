import { GitBranch, Tag } from "lucide-react";
import { BranchSelect } from "@/components/repo/branch-select";
import { CloneDropdown } from "@/components/repo/clone-dropdown";
import { AddFileMenu } from "@/components/repo/add-file-menu";
import { GoToFile } from "@/components/repo/go-to-file";

export function CodeToolbar({
  owner,
  repo,
  branches,
  tags,
  current,
  cloneUrl,
}: {
  owner: string;
  repo: string;
  branches: string[];
  tags: string[];
  current: string;
  cloneUrl: string;
}) {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <BranchSelect owner={owner} repo={repo} branches={branches} tags={tags} current={current} />
      <span className="flex items-center gap-1 text-sm text-muted">
        <GitBranch className="size-4" /> <b className="text-foreground">{branches.length}</b> Branches
      </span>
      <span className="flex items-center gap-1 text-sm text-muted">
        <Tag className="size-4" /> <b className="text-foreground">{tags.length}</b> Tags
      </span>
      <div className="ml-auto flex items-center gap-2">
        <GoToFile owner={owner} repo={repo} refName={current} />
        <AddFileMenu owner={owner} repo={repo} refName={current} dirPath="" />
        <CloneDropdown url={cloneUrl} />
      </div>
    </div>
  );
}
