"use client";

import { useState } from "react";
import { Button, Tooltip } from "@heroui/react";
import { Check, Copy } from "lucide-react";

export function CopyButton({
  value,
  label = "Copy",
  iconOnly = false,
}: {
  value: string;
  label?: string;
  iconOnly?: boolean;
}) {
  const [copied, setCopied] = useState(false);
  const onCopy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // clipboard unavailable (insecure context), no-op
    }
  };
  return (
    <Tooltip>
      <Tooltip.Trigger>
        <Button variant={iconOnly ? "ghost" : "outline"} size="sm" onPress={onCopy} aria-label={label}>
          {copied ? <Check className="size-4" /> : <Copy className="size-4" />}
          {iconOnly ? null : copied ? "Copied" : label}
        </Button>
      </Tooltip.Trigger>
      <Tooltip.Content>{copied ? "Copied!" : label}</Tooltip.Content>
    </Tooltip>
  );
}
