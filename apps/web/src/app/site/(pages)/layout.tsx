// Inner pages of the protocol website share one container.
export default function PagesLayout({ children }: { children: React.ReactNode }) {
  return <div className="mx-auto w-full max-w-[1200px] px-4 py-10">{children}</div>;
}
