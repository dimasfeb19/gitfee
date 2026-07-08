"use client";

import { Icon } from "@iconify-icon/react";

/**
 * Colored file-type icon from Iconify (vscode-icons set), rendered via the
 * `iconify-icon` web component. Used for file/folder rows; general UI icons use
 * lucide-react. Pass an Iconify name from `fileIconName()`.
 */
export function FileIcon({ icon, className }: { icon: string; className?: string }) {
  return <Icon icon={icon} width={16} height={16} className={className} />;
}
