import { notFound } from 'next/navigation';

import { DesignGallery } from './gallery';

// D.4.7: the gallery is for development and preview builds only.
export default function DesignPage() {
  if (process.env.VERCEL_ENV === 'production') notFound();
  return <DesignGallery />;
}
