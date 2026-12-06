# Design inspiration and references

Output of phase D.1 in [`phaseplan.md`](../../phaseplan.md). It records what we take from each reference and why. Trayse borrows **qualities**, not identities: no reference's logo, wordmark, exact palette or illustrations are copied.

## Primary reference: anystock.xyz

Chosen by the founder on 6 December 2026: "our site should look like that". Studied in the browser the same day. The measurements below were read from the live site's computed styles and CSS variables.

### What makes it work

| Quality | How anystock does it | What Trayse takes |
|---|---|---|
| Calm, premium neutrals | Warm "paper" background `#f1f0ee` / `#f2f1ec` and "ink" `#0e0d0c`, not pure white and black. Cards a half-step darker (`#ecebe8`). Borders are ink at 10% alpha (`#0e0d0c1a`). | A warm ink-and-paper neutral scale, with borders and inputs as alpha of ink. |
| One accent, used sparingly | A single orange (around `#e2621b` / `#ea580c`) appears only in the logo asterisk, the halftone texture and small markers. | One brand accent of our own colour, reserved for brand moments and the main data highlight, never for body UI. |
| Real dark mode | A full dark token set (`#0e0d0c` background, `#171614` cards, `#f1f0ee` text), plus a separate "app" token set with glass surfaces. | Light and dark designed together from day one; marketing and app token sets share one base. |
| Distinctive type pairing | Display: **Outfit**. UI text: **Figtree**. Labels and data: **Geist Mono**, small, uppercase, wide tracking (11px, +1.98px). Editorial accent: **Instrument Serif** italic ("*into one place.*", "*anystock.*"). Headings use tight negative tracking. | Four roles: geometric display, humanist text, mono for numbers, hashes and labels, and an italic serif for the occasional editorial phrase. Specific families are chosen in D.3. |
| Pill geometry | Radius `.75rem` on cards; nav, buttons and chips are full pills (`999px`); a floating, glassy pill navigation bar. | Rounded, soft geometry; a floating nav; pill buttons and chips. |
| Tactile depth without noise | Soft long shadows on primary buttons (`0 6px 18px -8px`), "glass" surfaces with a 1px light rim in the app. Floating 3D "coin" tokens around the hero. | Restrained elevation and glass for overlays (trade panel, wallet dialogs); one signature 3D or tactile hero element. |
| A signature texture | Animated halftone dot fields (canvas) in the accent colour, forming a horizon and drifting clouds. | A generative motif of our own that expresses Trayse's idea (rules fixed in advance, a traceable path to the outcome), in place of decorative noise. |
| The product is the hero | The landing page embeds the real app UI (search, swap, portfolio) inside a device frame, with step captions beneath ("Search once. / Know what you get. / Pick your route. / Keep the keys."). | Show the real market page, rules and verify flow on the landing page, not abstract illustrations. Four-step "how it works" captions. |
| Data clarity | Price tables in mono with right-aligned numbers; issuer and chain logos as small round badges; sparklines; positive and negative changes in muted green and red. | Tabular mono numerals; outcome probabilities as the dominant visual; muted semantic colours. |
| Micro-interactions | Logo mark rotates 180° on hover (`cubic-bezier(0.16,1,0.3,1)`, 500ms); token cards flip to show what backs them; a light/dark toggle in the nav. | A consistent ease-out curve and duration scale; playful but purposeful reveals, such as flipping a market card to show its rules and tier. |

### Observed tokens (for comparison, not reuse)

```
light: background #f1f0ee  foreground #0e0d0c  card #ecebe8  muted #dfdeda  muted-fg #565553
       border #0e0d0c1a  input #0e0d0c1f  ring #72716f  destructive #e40014  radius .75rem
dark:  background #0e0d0c  foreground #f1f0ee  card #171614  muted #252421  muted-fg #a5a4a2
app:   success #5db56a  loss #e5484d  warning #d6a44b  glass #16161485  glass-rim #ffffff17
```

The variable names follow the shadcn/ui token convention (`--background`, `--card`, `--muted-foreground`, `--ring`, ...). That confirms the stack it was built on: Tailwind plus shadcn/ui, the same stack Trayse uses.

## Inspiration galleries

| Source | Result on 6 Dec 2026 |
|---|---|
| Dribbble | Searchable without an account. Results for "fintech brand identity" and "geometric logo mark" were mostly generic agency work. Useful only as broad orientation. |
| Framer Marketplace | Fintech template category reachable. Useful for landing-page section patterns. |
| Behance | Blocked by a CAPTCHA, which agents do not solve. |
| Pinterest | Requires login. |

**Founder action (optional):** boards you save on Pinterest or Behance can be shared as links or screenshots in `docs/design/boards/`, and D.1 will include them.

## References still to study in D.1

Each will be studied for one specific quality, not as a whole style:

- **Polymarket and Kalshi:** how probability and price are shown, and the market-card density. This is the category baseline traders expect.
- **Phantom and Solflare:** wallet connection and transaction-signing patterns Solana users already know.
- **Linear:** keyboard-first, fast, quiet enterprise UI.
- **Stripe docs:** developer documentation layout for the protocol site.
- **Mercury:** trust and calm in a money product.
