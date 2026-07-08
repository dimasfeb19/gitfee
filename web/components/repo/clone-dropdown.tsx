"use client";

import { Button, Popover } from "@heroui/react";
import { Code2, ChevronDown } from "lucide-react";
import { CloneField } from "@/components/repo/clone-field";

export function CloneDropdown({ url }: { url: string }) {
  return (
    <Popover>
      <Button size="sm">
        <Code2 className="size-4" /> Code <ChevronDown className="size-4" />
      </Button>
      <Popover.Content className="w-80">
        <Popover.Dialog>
          <Popover.Heading>Clone</Popover.Heading>
          <p className="mt-1 text-xs text-muted">HTTPS</p>
          <div className="mt-2">
            <CloneField url={url} />
          </div>
        </Popover.Dialog>
      </Popover.Content>
    </Popover>
  );
}
