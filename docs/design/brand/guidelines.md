# Trayse brand guidelines

Version 1, 6 December 2026. This page covers the brand identity: positioning, voice, logo, colour, type, glyphs, effects and UI principles. The boards that show it are on the private design canvas "Trayse brand identity". The files it describes are in [`brand/`](../../../brand/).

**Status.**
- **Direction and logo: decided** by the founder on 6 December 2026 (D33).
- **Colour system, glyphs, effects and these guidelines: awaiting approval** at gates B3 and B4.

## 1. Direction

The founder's brief on 6 December 2026: "a nice and clean brand", like Base, Kalshi and Polymarket, with Kalshi's green as Trayse's colour. The logo is the word TRAYSE in bold capitals, either white on green or green on white. Glyphs and techno effects add an edge. The comparison of those three products is in [`../inspiration.md`](../inspiration.md).

In practice that means:
- Mostly white space, ink text and one strong green.
- Flat colour, no gradients, no 3D and no stock photography.
- Clean interface type for everything a person reads to make a decision.
- The techno layer (pixel glyphs, Geist Pixel and a few effects) used only at brand moments.

## 2. Positioning and voice

The positioning is taken from `product-detail.md` §1–§5 and does not add to it.

- **What Trayse is.** The resolution protocol for prediction markets on Solana. The Trayse app is the first product built on it.
- **Who it is for:**
  - traders, who need to know how a market will be decided before they trade
  - creators, who run public and private markets they do not get to decide
  - builders, who add resolution to their own markets instead of writing rules, running a resolver and handling disputes
- **What it does that others don't.** Rules are fixed before trading. The creator cannot post the outcome. Every outcome comes with evidence and a dispute window.

**Voice.** Plain, exact and calm. Trayse is about trust in a result, so the copy never hypes and never hedges.

| Is | Is not | Example |
|---|---|---|
| Exact | Vague | "Final in 8 h 24 min unless disputed", not "Resolving soon" |
| Plain | Jargon-led | "You created this market, so you cannot post its outcome" |
| Calm | Hyped | No "to the moon", no exclamation marks, no countdown pressure |
| Honest about limits | Over-promising | "Illustrative template, not yet approved" |

**Words.**
- "Outcome", not "answer". "Final", not "settled", when meaning the record state.
- "Wallets you approve", not "whitelist".
- Write numbers as figures, and money with its unit: "412.50 USDC", "34¢".

## 3. Logo

The logo is the word **TRAYSE** set in **Outfit Black (900)** with tracking at −0.005 em. It is converted to outlines with its kerning, so it never depends on an installed font. There is no separate symbol: the green field and the bold capitals are the identity. The capital T stands alone only where a square icon is required.

| Version | Use | File |
|---|---|---|
| **Primary: white on Trayse Green** | Hero areas, social, covers. At least 160 px wide. | `trayse-logo-block-green.svg`, `trayse-wordmark-white.svg` |
| **Secondary: Trayse Green on white** | Site and app headers, documents, partner pages | `trayse-logo-block-white.svg`, `trayse-wordmark-green.svg` |
| Ink on green | Green fields where the logo is under 160 px wide | `trayse-logo-block-green-ink.svg` |
| Green on ink | Dark theme, dark media | `trayse-logo-block-ink.svg` |
| Ink, or white, one colour | Print, embossing, photos and video | `trayse-wordmark-ink.svg`, `trayse-wordmark-white.svg` |
| Any colour | Inline in code; takes the text colour | `trayse-wordmark-currentcolor.svg` |

**Clear space.** Let x be the height of the capital T. Keep at least 0.6x above and below the wordmark and 0.8x left and right. The block files already include it.

**Minimum sizes.**
- Wordmark: 72 px wide on screen, 18 mm in print.
- Icon: 16 px.
- White on green: 160 px wide or larger. Below that, use ink on green.

**Why the two main versions are allowed.** White on Trayse Green, and Trayse Green on white, both have a contrast of only 2.14:1, below the 4.5:1 required for text. WCAG exempts logotypes from contrast rules, and the letterforms are heavy enough to read. White on green is kept to 160 px and wider. Everywhere else, text on green is ink (9.1:1) and green text is green-700.

**Icon and favicon.**
- `trayse-icon-green.svg`: white T on green, for large app icons.
- `trayse-icon-green-ink.svg`: ink T on green, for small sizes and the favicon.
- `trayse-icon-ink.svg`: green T on ink, for dark contexts.
- Corner radius is 22% of the side.
- `favicon.svg`, `favicon.ico` (16, 32, 48 and 64 px), `apple-touch-icon.png` (180 px), `icon-192.png` and `icon-512.png` are in `brand/logo/`.

**Do not:**
- stretch, squash, rotate or slant it
- recolour it outside the versions above
- add shadows, outlines, gradients or effects to the static logo
- place it on low-contrast or busy backgrounds
- retype it in any font, including Outfit; always use the files

**Rebuild.** Run `python -I brand/tools/build_logo.py` from the repository root. It needs `fonttools`, `uharfbuzz`, `brotli` and `pillow`.

## 4. Colour

The tokens are in [`brand/tokens/trayse.css`](../../../brand/tokens/trayse.css). Primitives come first, then semantic tokens with shadcn names, for light and `.dark`.

**Core colours.**

| Name | Hex | Role |
|---|---|---|
| Trayse Green (green-500) | `#25C98F` | The brand. Large fields, primary buttons, the logo, Yes. |
| Ink (neutral-950) | `#0A0D0C` | Text, dark backgrounds, text on green |
| White | `#FFFFFF` | Main background |
| Green 700 | `#0A7D57` | Green text and links on light backgrounds (5.14:1 on white) |

Trayse Green sits in Kalshi's family (Kalshi uses `#28CC95`) but is its own value.

**Proportion.** About 70% white, 20% ink and neutrals, and 10% green in the product. Brand moments (cover, hero, social) flip this and lead with a green field.

**Scales.**
- Green: 11 steps, 50–950.
- Neutral: 12 steps, 0–950, slightly green-tinted.
- Red (No, danger), amber (warning) and blue (info) at the steps the interface needs.

**Meaning.**
- **Yes** is green: green-500 fill, green-700 text, green-50 tint.
- **No** is red: `#E5373F` fill, `#C42B32` text, `#FFF0F0` tint.
- Warning is amber, info is blue.
- Colour is never the only signal: every outcome, state and alert also has a label or symbol.

**Outcomes.** Markets with more than two outcomes use eight colours, always in this order, never cycled. Colour follows the outcome: filtering a chart never repaints the outcomes that remain.

| Slot | Hue | Light | Dark |
|---|---|---|---|
| 1 | green | `#25C98F` | `#12A673` (green-600) |
| 2 | blue | `#54A0FE` | `#4699FE` |
| 3 | magenta | `#BD46A9` | `#BD46A9` |
| 4 | amber | `#C5820F` | `#C27F05` |
| 5 | violet | `#8054D6` | `#885EE0` |
| 6 | cyan | `#0CB0D4` | `#029FC1` |
| 7 | lime | `#87C010` | `#70A100` |
| 8 | indigo | `#768EFE` | `#768EFE` |

- **Checked** on 6 December 2026 with the `dataviz` palette validator, on white and on `#0A0D0C`. Every check passes in both themes.
  - Light: neighbouring slots differ by at least 13.4 for colour-blind readers and 22.8 for everyone else. The validator's target is 8 and its floor 15.
  - Dark: at least 11.6 and 20.4.
  - The first three slots pass when every pair is compared, not just neighbours: 13.4 and 22.8 light, 11.3 and 22.7 dark. That covers three-outcome markets such as a football match result, wherever their lines cross.
  - All figures are OKLab distances ×100, with protanopia and deuteranopia simulated.
  - Tritanopia (rare) is reported but not gated by the validator. Its worst neighbouring pair is 6.1 light and 5.9 dark, under the target of 8. That is one more reason the labels below are required.
- **Dark slot 1 is green-600.** Trayse Green is too light for the dark-mode band the validator allows.
- **Labels are required.** In light mode, green, blue, cyan, lime and indigo are below 3:1 against white. Every outcome colour therefore appears with the outcome's name, through direct labels, a legend or a table view. Dark mode clears 3:1 for all eight.
- **More than three outcomes.** For charts where every outcome is compared with every other (scatter plots, small multiples), use at most three colours, and fold the rest into "Other" or split the chart. Line and bar charts can use all eight.
- **What was left out.**
  - Orange: it sits between No red and warning amber. It only stayed distinct from both as a brown.
  - Grey: it has too little colour to read as an outcome.
  - Red and pink: they read as No.
  - Every slot is kept clearly apart from the reserved colours: No red, warning amber and info blue.

**Contrast.**
- Rules:
  - Text on green is always ink, never white.
  - Green text on light backgrounds is green-700, never green-500.
- Check: `python -I brand/tools/check_contrast.py`. It tests every text and background pair in both themes against WCAG 2.2 and exits with an error if any pair fails. All pairs pass today. The only exceptions are the two logo uses noted in §3.

**Dark theme.**
- Background `#0A0D0C`, cards `#121615`, borders `#232826`, text `#F2F5F4`.
- Green stays `#25C98F`, with ink text on it.

## 5. Typography

All four families are under the SIL Open Font License. Their files are in [`brand/fonts/`](../../../brand/fonts/), each folder with its `OFL.txt`. All four are also on Google Fonts.

| Role | Family | Use |
|---|---|---|
| Display | **Outfit** (100–900) | The logo (900), headlines (700–800), large numbers in marketing |
| Interface | **Geist** (100–900, with italic) | Everything a person reads in the product: body, labels, buttons, forms |
| Numbers and code | **Geist Mono** | Prices, amounts, hashes, addresses, template IDs, code. Tabular figures. |
| Techno accent | **Geist Pixel** (Square; Grid, Circle, Line and Triangle also included) | Short labels at brand moments: step labels, status lines, the ticker |

**Why this pairing.**
- Outfit is geometric and wide, so it gives the bold capitals the brief asked for.
- Geist is a neutral grotesque that reads well at small sizes and stays out of Outfit's way.
- Geist Mono and Geist Pixel come from the same family as Geist, so they match its metrics.
- Geist Pixel plays the role Doto plays for Base: a pixel face for the techno layer.

**Not used.**
- **Satoshi** (Indian Type Foundry). Its Free Font License forbids putting the files in a repository or redistributing them, and forbids subsetting or converting them. Trayse's repository will be public, and the web build needs subset WOFF2 files.
- **New Black** (FoxType). A paid family, outside the zero budget (D32).

**Scale.** Display sizes are 72, 56, 44 and 36 px. Headings are 28, 22 and 18 px. Body is 16 px, small text 14 px, captions 12 px.
- Display text uses tight tracking (−0.02 to −0.03 em).
- Body text uses normal tracking and a line height of about 1.5.
- Every price and amount uses Geist Mono or tabular figures, so digits line up.

**Glyph coverage** (checked 6 December 2026 with fontTools).
- Geist, Geist Mono and Geist Pixel contain `≥ ≤ ¢ $ → ±`.
- Outfit lacks `≥`, `≤` and `→`. Display text that needs them falls back to Geist, so the font stack is always `Outfit, Geist, sans-serif`.
- Geist and Outfit have tabular figures (`font-variant-numeric: tabular-nums`). Geist Mono is fixed-width already.

## 6. Glyphs and effects: the techno layer

**Pixel glyphs.**
- Ten glyphs are drawn on a 12 × 12 grid: Rule, Resolved, Hash, Private, Oracle, Dispute, Market, Time, Wallet and Protocol.
- Render them with crisp edges and at whole multiples of 12 px (12, 24, 36 and up), or at 16 and 20 px only where an interface slot requires it.
- They are one colour: ink, green-700, or white on dark.
- For everyday interface icons, use Lucide (D.3.6). The pixel glyphs mark Trayse's own concepts and brand moments.

**Effects.**

| Effect | What it is | Use |
|---|---|---|
| Pixel dissolve | A green or ink field breaking into squares | Section edges, the cover, loading |
| Scanlines | Ink lines at 10% opacity, 1 px every 4 px, over green | Hero blocks, social |
| Dot grid and pixel numerals | A 16 px dot grid behind large Geist Pixel figures | Marketing numbers |
| Slice shift | Horizontal slices of the wordmark offset for a moment | One-off motion: page load, video. Never the static logo. |
| Ticker | A moving strip of real record data in Geist Mono and Geist Pixel | Site hero, explorer. Real data only. |
| Pixel progress | Square cells filling across a time window | Trading cut-off, dispute window |

**Rules.**
- Effects never appear on live prices, amounts, buttons, form fields, or anything a person reads to decide a trade. Those stay clean: Geist and Geist Mono.
- Every animated effect has a still version, used when the user asks for reduced motion.

## 7. Interface principles

- **Clean first.** White background, ink text, one primary action per view in green with ink text.
- **Shape.**
  - Radii: 6 px (small controls), 10 px (buttons and inputs), 14 px (cards), and fully round for chips.
  - Borders: 1 px in neutral-200.
  - Shadows only for overlays.
- **Density.** Market lists are compact, like Kalshi and Polymarket. Forms and money steps get more space.
- **Show the rules.** Wherever a market appears, its template, sources, cut-off, dispute window and resolver are one glance away, as in the private-market sample.
- **States are explicit.** Resolution states use the record's own names: Registered, OutcomePosted, Disputed, Final, Expired and Cancelled.
- **Accessibility.**
  - WCAG 2.2 AA.
  - Visible focus rings in green-700.
  - Targets at least 24 px.
  - Nothing conveyed by colour alone.

**Samples on the canvas.**
- "Create a private market", the visibility step.
- "Add Trayse resolution to your market", a `trayse.tech` developer page.

Both use fictional fixtures. Their SDK names and template are illustrative, as the specification marks them.

## 8. Imagery

- The real product interface is the hero image. No stock photography and no generic 3D shapes.
- Charts follow the `dataviz` skill, using the outcome palette.
- Social and OG images use a green field, the white wordmark and one fact or number. Effects are allowed there.

## 9. Files and licences

| What | Where | Licence |
|---|---|---|
| Logo, icons, favicons | `brand/logo/` | Trayse's own |
| Tokens | `brand/tokens/trayse.css` | Trayse's own |
| Build and check scripts | `brand/tools/` | Trayse's own |
| Outfit | `brand/fonts/outfit/` (from `google/fonts`, `ofl/outfit`) | SIL OFL 1.1 |
| Geist, Geist Mono, Geist Pixel | `brand/fonts/geist/` (from `vercel/geist-font` release 1.9.2) | SIL OFL 1.1 |
