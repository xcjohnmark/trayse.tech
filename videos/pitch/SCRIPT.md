# Narration script: Trayse pitch

One file per scene is voiced separately so each scene can be retimed. Every fact is from `README.md`, `deployments/devnet-path-FdmmzLF3….json` or the live market page.

| # | Scene | Narration | On screen |
|---|---|---|---|
| 1 | hook | Forty-seven thousand, seven hundred and one dollars, forty-four cents. The price of Bitcoin at eight-eighteen and twenty-five seconds, on December eighth, signed by Pyth. | 47,701.44 fills the frame; pull back to "at or above $47,580 → Yes" |
| 2 | proof-chain | That one number settled a prediction market. Nobody had to say what the price was: not us, and not the person who made the market. A Solana program read the signed price and applied the rule itself. | Pyth price update account (BTC/USD, publish 08:18:25 UTC, verified) → resolve transaction 5nAaPC4A…5LzVE9N2 → "Checked in your browser … so the rule gives Yes." |
| 3 | tension | Most prediction markets can't say that. Rules get clarified after the money is in. On open platforms, the person who made a market, and may hold a position in it, often declares the result. And every new app rebuilds resolution on its own. | One sentence at a time on white: "The rules change after money is in" / "The creator calls the result" / "Every app rebuilds resolution" |
| 4 | reveal | Trayse is a resolution protocol for prediction markets on Solana, and the app built on it. | TRAYSE (type) + "Rules fixed before trading. An outcome the creator can't touch." |
| 5 | rules | Here is the market that price settled. Its question was never typed. It was generated from a versioned template, an asset, a level and a time. Before any trading, the template and a hash of the parameters were locked on chain. Press Verify, and your browser re-hashes the rules and checks them against the chain. | Create form fields fill → Preview question → hash → Verify dialog: Match, both hashes |
| 6 | creator | If the market's creator tries to post the outcome, the program rejects it. Every outcome opens a dispute window, with a bonded challenge and an arbiter. And if nobody acts, anyone can void the market, so funds are never stuck. | Rejected tx: 6010 CreatorCannotResolve; resolution timeline: Registered → Outcome posted → (Disputed) → Final; "Deadline passed → anyone can expire → void, refunds" |
| 7 | maths | Trading runs on an LMSR market maker in fixed-point maths that rounds every result in the vault's favour, checked against more than half a million reference points. | Yes 49.9% / No 50.1% bars; "521,664 reference points · 0 wrong-side results" |
| 8 | solana | It belongs on Solana: Pyth publishes signed prices natively, and the rules live in programs, not on a website. | Two lines over the market page |
| 9 | built | Built during this hackathon, and running on devnet: two Anchor programs, full market lifecycles with real Pyth prices, disputes included, a live app, and two hundred and fifty-nine passing tests. | Markets list (real); facts land one by one |
| 10 | end | Rules you can check. An outcome the creator can't touch. Try it at trayse-app dot vercel dot app. | Wordmark on the green block; trayse-app.vercel.app; github.com/xcjohnmark/trayse.tech |

Word count ≈ 330, about 2:10–2:20 of speech.
