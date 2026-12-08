import { notFound } from 'next/navigation';

// Unknown paths on trayse.tech: render app/site/not-found.tsx inside the
// website's layout (an unmatched URL would otherwise use the root 404).
export default function Missing() {
  notFound();
}
