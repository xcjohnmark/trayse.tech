'use client';

import { Check, Copy } from 'lucide-react';
import { useState } from 'react';

/** A code sample with a copy button. Plain text: no syntax colouring. */
export function CodeBlock({ code, label }: { code: string; label?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <figure className="overflow-hidden rounded-[14px] border bg-foreground text-background">
      <div className="flex items-center justify-between border-b border-background/15 px-4 py-2">
        <figcaption className="font-mono text-xs text-background/60">{label}</figcaption>
        <button
          type="button"
          aria-label={copied ? 'Copied' : 'Copy code'}
          className="rounded-md p-1.5 text-background/60 hover:bg-background/10 hover:text-background"
          onClick={() => {
            void navigator.clipboard.writeText(code).then(() => {
              setCopied(true);
              setTimeout(() => setCopied(false), 1200);
            });
          }}
        >
          {copied ? <Check className="size-4" aria-hidden /> : <Copy className="size-4" aria-hidden />}
        </button>
      </div>
      <pre className="overflow-x-auto p-4 font-mono text-[13px] leading-relaxed">
        <code>{code}</code>
      </pre>
    </figure>
  );
}
