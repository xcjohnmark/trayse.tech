import Link from 'next/link';

import { Button } from '@/components/ui/button';

// 7. Unknown paths on trayse.tech keep the website's header and footer.
export default function SiteNotFound() {
  return (
    <div className="mx-auto max-w-[1200px] space-y-4 px-4 py-24">
      <p className="font-pixel text-xs uppercase tracking-widest text-brand-text">404</p>
      <h1 className="text-balance font-heading text-4xl font-extrabold tracking-tight">This page does not exist.</h1>
      <Button nativeButton={false} render={<Link href="/" />}>
        Back to the protocol
      </Button>
    </div>
  );
}
