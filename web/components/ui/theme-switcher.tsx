"use client";

import { useEffect, useState } from "react";
import { Switch, Skeleton } from "@heroui/react";
import { Moon, Sun } from "lucide-react";
import { useTheme } from "next-themes";

export function ThemeSwitcher() {
  const [mounted, setMounted] = useState(false);
  const { resolvedTheme, setTheme } = useTheme();
  useEffect(() => setMounted(true), []);

  if (!mounted) {
    return <Skeleton className="h-6 w-11 rounded-full" />;
  }

  const isDark = resolvedTheme === "dark";
  return (
    <Switch
      isSelected={isDark}
      onChange={(selected) => setTheme(selected ? "dark" : "light")}
      aria-label="Toggle dark mode"
    >
      <Switch.Content>
        <Switch.Control>
          <Switch.Thumb>
            <Switch.Icon>
              {isDark ? <Moon className="size-3" /> : <Sun className="size-3" />}
            </Switch.Icon>
          </Switch.Thumb>
        </Switch.Control>
      </Switch.Content>
    </Switch>
  );
}
