// Latest Pyth price for an allowlisted feed, for the creator form's
// "now about" hint. Hermes needs an API key (PYTH_API_KEY, server-side only),
// so the browser asks this route instead of Hermes.
import { FEEDS } from '@/lib/chain';

export async function GET(request: Request) {
  const feed = new URL(request.url).searchParams.get('feed') ?? '';
  if (!FEEDS.some((f) => f.id === feed)) return Response.json({ error: 'feed not allowed' }, { status: 400 });
  const key = process.env.PYTH_API_KEY;
  if (!key) return Response.json({ error: 'price unavailable' }, { status: 503 });
  const r = await fetch(`https://hermes.pyth.network/v2/updates/price/latest?ids[]=${feed}&parsed=true`, {
    headers: { Authorization: `Bearer ${key}`, 'User-Agent': 'trayse-web/0.1' },
    cache: 'no-store',
  });
  if (!r.ok) return Response.json({ error: 'price unavailable' }, { status: 502 });
  const j = (await r.json()) as { parsed: { price: { price: string; expo: number; publish_time: number } }[] };
  const p = j.parsed[0].price;
  return Response.json({ price: Number(p.price) * 10 ** p.expo, publishTime: p.publish_time });
}
