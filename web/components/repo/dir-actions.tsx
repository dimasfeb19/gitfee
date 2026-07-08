"use client";

import { Button, Dropdown, Label } from "@heroui/react";
import { MoreHorizontal } from "lucide-react";
import { AddFileMenu } from "@/components/repo/add-file-menu";

/** "Add file" + "..." directory actions on the tree page (mostly placeholder;
 *  Copy path / Copy permalink actually work). */
export function DirActions({
  owner,
  repo,
  refName,
  path,
}: {
  owner: string;
  repo: string;
  refName: string;
  path: string;
}) {
  const onAction = (key: string) => {
    if (key === "copy-path") {
      navigator.clipboard?.writeText(path).catch(() => {});
    } else if (key === "copy-permalink") {
      navigator.clipboard?.writeText(window.location.href).catch(() => {});
    }
    // add-file / delete / center-content: not implemented yet
  };

  return (
    <div className="flex items-center gap-2">
      <AddFileMenu owner={owner} repo={repo} refName={refName} dirPath={path} />
      <Dropdown>
        <Button variant="outline" size="sm" aria-label="More options">
          <MoreHorizontal className="size-4" />
        </Button>
        <Dropdown.Popover>
          <Dropdown.Menu onAction={(key) => onAction(String(key))}>
            <Dropdown.Item id="copy-path" textValue="Copy path">
              <Label>Copy path</Label>
            </Dropdown.Item>
            <Dropdown.Item id="copy-permalink" textValue="Copy permalink">
              <Label>Copy permalink</Label>
            </Dropdown.Item>
            <Dropdown.Item id="delete" textValue="Delete directory" variant="danger">
              <Label>Delete directory</Label>
            </Dropdown.Item>
          </Dropdown.Menu>
        </Dropdown.Popover>
      </Dropdown>
    </div>
  );
}
