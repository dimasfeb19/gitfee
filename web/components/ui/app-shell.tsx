import { Surface } from "@heroui/react";
import { GlobalHeader } from "@/components/layout/global-header";
import { PageContainer } from "@/components/ui/page-container";

export function AppShell({ children }: { children: React.ReactNode }) {
  return (
    <div className="min-h-full">
      <Surface
        variant="secondary"
        className="sticky top-0 z-10 border-b border-border"
      >
        <GlobalHeader />
      </Surface>
      <PageContainer>{children}</PageContainer>
    </div>
  );
}
