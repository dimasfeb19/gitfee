import { Avatar } from "@heroui/react";

/** Inert user avatar placeholder (auth not implemented yet). */
export function AvatarMenu() {
  return (
    <div title="Account menu is not implemented yet" aria-disabled="true">
      <Avatar className="size-8">
        <Avatar.Fallback>GF</Avatar.Fallback>
      </Avatar>
    </div>
  );
}
