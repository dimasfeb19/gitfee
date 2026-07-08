import { Menu } from "lucide-react";
import { BrandLink } from "@/components/ui/brand-link";
import { RepoBreadcrumb } from "@/components/layout/repo-breadcrumb";
import { SearchBox } from "@/components/ui/search-box";
import { AvatarMenu } from "@/components/ui/avatar-menu";
import { ThemeSwitcher } from "@/components/ui/theme-switcher";

export function GlobalHeader() {
  return (
    <div className="flex w-full items-center gap-3 px-4 py-3 sm:px-6 lg:px-8">
      <Menu className="size-5 shrink-0 text-muted" aria-hidden="true" />
      <BrandLink />
      <RepoBreadcrumb />
      <div className="ml-auto flex items-center gap-3">
        <div className="hidden sm:block">
          <SearchBox />
        </div>
        <ThemeSwitcher />
        <AvatarMenu />
      </div>
    </div>
  );
}
