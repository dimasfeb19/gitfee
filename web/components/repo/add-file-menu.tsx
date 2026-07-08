"use client";

import { Button, Dropdown, Label } from "@heroui/react";
import { ChevronDown, Plus, Upload } from "lucide-react";

/** "Add file" dropdown (Create new file / Upload files). Both actions are
 *  placeholders: the menu opens but they aren't wired yet. */
export function AddFileMenu() {
  return (
    <Dropdown>
      <Button variant="outline" size="sm">
        Add file <ChevronDown className="size-4" />
      </Button>
      <Dropdown.Popover>
        <Dropdown.Menu aria-label="Add file">
          <Dropdown.Item id="create" textValue="Create new file">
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
