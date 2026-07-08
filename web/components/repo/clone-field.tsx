"use client";

import { InputGroup, TextField } from "@heroui/react";
import { CopyButton } from "@/components/ui/copy-button";

export function CloneField({ url }: { url: string }) {
  return (
    <TextField className="w-full" aria-label="Clone URL" value={url} isReadOnly>
      <InputGroup>
        <InputGroup.Input
          className="w-full font-mono text-xs"
          onFocus={(e) => e.currentTarget.select()}
        />
        <InputGroup.Suffix>
          <CopyButton value={url} label="Copy" />
        </InputGroup.Suffix>
      </InputGroup>
    </TextField>
  );
}
