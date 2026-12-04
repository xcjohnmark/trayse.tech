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
- `.mcp.json`: the official Solana MCP server (`https://mcp.solana.com/mcp`), for documentation search and Anchor security checks. Claude Code asks once before enabling a project MCP server.
