import type { Metadata } from 'next';
import localFont from 'next/font/local';

import { Toaster } from '@/components/ui/sonner';
import { TooltipProvider } from '@/components/ui/tooltip';
import { Providers } from '@/lib/client';

import './globals.css';

// Brand fonts (SIL OFL 1.1; licences in src/fonts).
const geist = localFont({ src: '../fonts/Geist-Variable.woff2', variable: '--font-geist', weight: '100 900' });
const geistMono = localFont({ src: '../fonts/GeistMono-Variable.woff2', variable: '--font-geist-mono', weight: '100 900' });
const geistPixel = localFont({ src: '../fonts/GeistPixel-Square.woff2', variable: '--font-geist-pixel' });
const outfit = localFont({ src: '../fonts/Outfit-Variable.woff2', variable: '--font-outfit', weight: '100 900' });

export const metadata: Metadata = {
  title: { default: 'Trayse: prediction markets with verifiable rules', template: '%s · Trayse' },
  description:
    'Create and trade prediction markets on Solana. Every outcome traces back to its rule and its evidence.',
  icons: { icon: [{ url: '/brand/favicon.svg', type: 'image/svg+xml' }, { url: '/favicon.ico' }] },
};

export default function RootLayout({ children }: LayoutProps<'/'>) {
  return (
    <html lang="en" className={`${geist.variable} ${geistMono.variable} ${geistPixel.variable} ${outfit.variable} h-full antialiased`}>
      <body className="flex min-h-full flex-col">
        <Providers>
          <TooltipProvider>
            {/* The application (app/(app)) and the protocol website (app/site) each add their own header and footer. */}
            {children}
            <Toaster />
          </TooltipProvider>
        </Providers>
      </body>
    </html>
  );
}
