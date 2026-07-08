"use client";

import { useEffect, useState } from "react";
import { relativeTime } from "@/lib/utils";

export function RelativeTime({ iso }: { iso: string }) {
  const isoDate = iso.slice(0, 10);
  const [text, setText] = useState(isoDate);
  useEffect(() => setText(relativeTime(iso)), [iso]);
  return (
    <time dateTime={iso} title={isoDate} className="text-muted">
      {text}
    </time>
  );
}
