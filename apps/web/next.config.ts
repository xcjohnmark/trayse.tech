import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

import type { NextConfig } from 'next';

const root = path.join(__dirname, '..', '..');

// Local development keeps service keys in the repository's .env.local. Only
// PYTH_API_KEY is taken from it, for the server-side /api/spot route; nothing
// there is NEXT_PUBLIC_, so none of it reaches the browser. On Vercel the key
// is a project environment variable instead.
if (!process.env.PYTH_API_KEY && existsSync(path.join(root, '.env.local'))) {
  const line = readFileSync(path.join(root, '.env.local'), 'utf8')
    .split(/\r?\n/)
    .find((l) => l.startsWith('PYTH_API_KEY='));
  if (line) process.env.PYTH_API_KEY = line.slice('PYTH_API_KEY='.length).trim().replace(/^["']|["']$/g, '');
}

const nextConfig: NextConfig = {
  cacheComponents: true,
  // The protocol website in development (src/proxy.ts).
  allowedDevOrigins: ['127.0.0.1'],
  partialPrefetching: true,
  // The generated clients are TypeScript source in packages/clients.
  transpilePackages: ['@trayse/clients'],
  turbopack: {
    // The repository root, so packages/ resolves.
    root,
    rules: {
      '*.css': {
        loaders: ['@tailwindcss/turbopack'],
        as: '*.css',
      },
    },
  },
};

export default nextConfig;
