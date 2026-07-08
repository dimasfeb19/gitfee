"use client";

import { useRouter } from "next/navigation";
import { RouterProvider } from "react-aria-components";
import { ThemeProvider } from "next-themes";

// RouterProvider lets React Aria's Link do soft Next navigation instead of full
// reloads. next-themes owns the `class` on <html> that the theme variables read.
export function Providers({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  return (
    <RouterProvider navigate={router.push}>
      <ThemeProvider
        attribute="class"
        defaultTheme="system"
        enableSystem
        disableTransitionOnChange
      >
        {children}
      </ThemeProvider>
    </RouterProvider>
  );
}
