// One deployment, two sites. Requests to the protocol website's hosts are
// rewritten to the routes under app/site; everything else is the application.
// The application's old /protocol pages now live on the website.
import { type NextRequest, NextResponse } from 'next/server';

import { SITE_URL } from '@/lib/config';

// In development, 127.0.0.1 serves the website and localhost the application.
const SITE_HOSTS = new Set(['trayse.tech', 'www.trayse.tech', ...(process.env.NODE_ENV === 'production' ? [] : ['127.0.0.1'])]);

export function proxy(request: NextRequest) {
  const host = (request.headers.get('host') ?? '').split(':')[0].toLowerCase();
  const { pathname, search } = request.nextUrl;

  if (SITE_HOSTS.has(host)) {
    const url = request.nextUrl.clone();
    url.pathname = pathname === '/' ? '/site' : `/site${pathname}`;
    return NextResponse.rewrite(url);
  }

  // The website's routes are not part of the application.
  if (pathname === '/site' || pathname.startsWith('/site/')) {
    return NextResponse.redirect(new URL(`${pathname.slice('/site'.length) || '/'}${search}`, SITE_URL));
  }
  if (pathname === '/protocol' || pathname.startsWith('/protocol/')) {
    const rest = pathname.slice('/protocol'.length).replace(/^\/records/, '/explorer');
    return NextResponse.redirect(new URL(`${rest || '/'}${search}`, SITE_URL));
  }
  return NextResponse.next();
}

export const config = {
  // Pages only: not Next.js internals, API routes or public files (templates, market content, fonts, WebAssembly).
  matcher: ['/((?!_next/|api/|.*\.(?:json|svg|png|jpg|ico|wasm|woff2|txt|xml|webmanifest)$).*)'],
};
