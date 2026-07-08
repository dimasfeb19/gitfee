"use client";

import { Button, Dropdown, Label } from "@heroui/react";
import { ChevronDown, Plus, Upload } from "lucide-react";

/** "Add file" dropdown. "Create new file" opens the editor; "Upload files"
 *  is still a placeholder. */
export function AddFileMenu({
  owner,
  repo,
  refName,
  dirPath,
}: {
  owner: string;
  repo: string;
  refName: string;
  dirPath: string;
}) {
  const newHref =
    `/${owner}/${repo}/new/${encodeURIComponent(refName)}` +
    (dirPath ? `/${dirPath.split("/").map(encodeURIComponent).join("/")}` : "");
  return (
    <Dropdown>
      <Button variant="outline" size="sm">
        Add file <ChevronDown className="size-4" />
      </Button>
      <Dropdown.Popover>
        <Dropdown.Menu aria-label="Add file">
          <Dropdown.Item id="create" textValue="Create new file" href={newHref}>
            <Plus className="size-4" />
            <Label>Create new file</Label>
          </Dropdown.Item>
          <Dropdown.Item id="upload" textValue="Upload files">
            <Upload className="size-4" />
            <Label>Upload files</Label>
          </Dropdown.Item>
        </Dropdown.Menu>
      </Dropdown.Popover>
    </Dropdown>
  );
}
