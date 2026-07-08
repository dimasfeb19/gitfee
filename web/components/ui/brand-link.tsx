import Image from "next/image";
import { Link } from "@heroui/react";

export function BrandLink() {
  return (
    <Link href="/" className="text-lg font-bold text-foreground no-underline">
      <Image src="/gitfee.svg" alt="Gitfee" width={32} height={32} />
    </Link>
  );
}
