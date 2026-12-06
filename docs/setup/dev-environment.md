# Development environment

All Solana and Rust work runs inside **WSL 2 (Ubuntu 26.04)**. Anchor does not support native Windows. The repository itself lives on the Windows drive at `C:\Users\ADMIN\Documents\hackathons\solana`, which WSL sees as `/mnt/c/Users/ADMIN/Documents/hackathons/solana`.

## Pinned versions

Verified working together on 4 December 2026: both programs build, and their tests pass.

| Tool | Version | Where it is pinned |
|---|---|---|
| Rust (host) | 1.89.0 | `rust-toolchain.toml` (Anchor 1.2.x minimum supported version) |
| Agave / Solana CLI | 4.1.2 | `Anchor.toml` `[toolchain]`; installed with the official Anza installer |
| Anchor CLI and `anchor-lang` | 1.2.2 | `Anchor.toml`, program `Cargo.toml` files; installed with `avm` from `github.com/otter-sec/anchor` |
| Platform tools (SBF compiler) | v1.57 (Anchor's default) | Chosen by `anchor build` |
| LiteSVM (tests) | 0.15.0 | Program `Cargo.toml` dev-dependencies; `Cargo.lock` keeps its Rust-1.89-compatible graph |
| Node / pnpm | 24 / 11 (WSL) | Used from Phase 2 for the web apps |

The reasons for these pins are in the official Solana skill's compatibility matrix: `.claude/skills/solana-dev/references/compatibility-matrix.md`.

## Build and test

From WSL, in the repository:

```bash
anchor build          # builds both programs and their IDLs
cargo test            # LiteSVM tests against the built .so files
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

`target/` is a symbolic link to `~/.cache/trayse-target` on the Linux filesystem. Building directly on `/mnt/c` is several times slower. A clean build takes about 5 minutes; incremental builds take seconds.

## Program keypairs: back these up

The program addresses are derived from two keypairs generated on 4 December 2026:

| Program | Address |
|---|---|
| `trayse_resolution` | `8tu1BiEA4LSrMxPyT8kzR1CVG1BtZanngcy51Do2ZyiC` |
| `trayse_markets` | `i9peEgj1KkjXARB9y7uZLuFpg8sgvyqrJcm1kTCupUc` |

- **Where they are.** The keypair files are in WSL at `~/.config/solana/trayse/` and never in the repository.
- **Why they matter.** They are needed only to *first deploy* a program at these addresses. After the upgrade authority moves to the Squads multisig, they have no further power.
- **What happens if they are lost before mainnet deploy.** The programs would need new addresses, which is recoverable but annoying.
- **Back them up.** Copy the folder to an encrypted location you control.

The same addresses are used on localnet, devnet and mainnet.

## Agent tooling installed in the project

- `.claude/skills/solana-dev/`: the Solana Foundation's official agent skill (`github.com/solana-foundation/solana-dev-skill`, v2.9.0, commit `a21c280`). It was copied as-is; its source is in `SOURCE.txt`.
- `.mcp.json`: project MCP servers. Claude Code asks once before enabling each one.
  - The official Solana MCP server (`https://mcp.solana.com/mcp`), for documentation search and Anchor security checks.
  - The Motion MCP server (`https://mcp.motion.dev`), for animation documentation.
  - The shadcn MCP server (`npx shadcn@latest mcp`), for browsing and installing components from shadcn and its registries, including ReUI.

### Design skills (Stage D)

Installed on 6 December 2026. Each was copied as-is from its official repository, with its licence in `LICENSE` and its source and commit in `SOURCE.txt`.

| Skill | Source | Licence | Used for |
|---|---|---|---|
| `shadcn` | `shadcn-ui/ui` | MIT | Components, registries, theming |
| `frontend-design` | `anthropics/skills` | Apache-2.0 | Visual direction; avoiding a templated look |
| `motion` | `motiondivision/ai-kit` | MIT | Animation with Motion |
| `emil-design-eng` | `emilkowalski/skills` | MIT | Interaction polish and component feel |
| `review-animations` | `emilkowalski/skills` | MIT | Reviewing animation quality |
| `baseline-ui` | `ibelick/skills` | MIT | Cleaning up spacing, hierarchy and typography |
| `fixing-accessibility` | `ibelick/skills` | MIT | Accessibility audits and fixes |

These skills are already available in the app, so they are not copied into the repository: `design:*` (accessibility review, design critique, design system, handoff, UX copy, user research, research synthesis), `web-design-guidelines`, `writing-guidelines`, `dataviz`, `vercel-react-view-transitions` and the HyperFrames skills.

**Evaluated and not installed:**
- **`skillings.vercel.app`:** an unofficial collection with no added value over the original sources.
- **ReUI's agent skill:** it needs an account and installs by piping a remote script into Node. ReUI *components* are still used, installed through the shadcn registry (D.4.5).
- **Impeccable:** it ships a bundled binary and an edit hook. That is more than we need now; it can be reconsidered later.
- **`ui-ux-pro-max`:** it overlaps with the skills above.

## Brand tooling (Stage D)

Added on 6 December 2026. These run on Windows with Python 3, outside WSL.

| Tool | Version used | Used by |
|---|---|---|
| `fonttools` | from PyPI | `brand/tools/build_logo.py`, for outlining the wordmark from Outfit at weight 900, and for converting TTF to WOFF2 |
| `uharfbuzz` | from PyPI | `build_logo.py`, for shaping the wordmark with kerning |
| `brotli` | from PyPI | WOFF2 compression |
| `pillow` | from PyPI | `build_logo.py`, for the PNG icons and `favicon.ico` |

```powershell
python -m pip install fonttools uharfbuzz brotli pillow
python -I brand/tools/build_logo.py       # rebuilds every file in brand/logo/
python -I brand/tools/check_contrast.py   # exits non-zero if any text pair fails WCAG 2.2
```

`.claude/launch.json` defines `brand-static`, a local server on `http://127.0.0.1:8765` that serves `brand/` so the logo files can be previewed in the browser pane.
