# Trayse — Claude Project Instructions

## Start here

Before doing any project work:
1. Read this file.
2. Read `product-detail.md` in full. It is the authoritative source for Trayse's product requirements, agreed decisions, user flows, and technical direction.
3. Read `phaseplan.md`. It is the build order: stages, phases and tasks, each with the check that proves it done. Work on the next unfinished phase, never mark a task `[x]` without running its check, and update the plan's status markers and progress log with the work.
4. Inspect the actual project folder and repository state before making assumptions about existing code, files, frameworks, or setup.

At project start, `product-detail.md` is the only project document expected to be present. Do not look for or assume the existence of research folders, reports, architecture documents, source code, or other files unless you first confirm they exist.

## Project orientation

Trayse is being built for the Solana Perps and Prediction Markets Hackathon. The product direction, requirements, architecture, market mechanics, and unresolved decisions are documented in `product-detail.md`.

Do not rewrite or duplicate the product specification here. Use `product-detail.md` whenever you need to understand what to build or how a feature is intended to behave.

## How to work

- Treat `product-detail.md` as the source of truth. If it does not settle a detail, do not present your assumption as an agreed decision.
- Distinguish clearly between **agreed requirements**, **proposed solutions**, and **unresolved questions**.
- If new instructions conflict with the specification, point out the conflict and follow the latest explicit direction.
- Do not invent existing files, completed work, integrations, users, or capabilities. Verify the repository before describing its state.
- Do not start coding, scaffold the application, or modify project files until explicitly asked to implement. Discussion, planning, and research are not permission to begin implementation.
- For substantial work, first state the approach and relevant assumptions. Keep plans practical and focused; avoid unnecessary frameworks, abstractions, or scope expansion.
- When implementation is requested, make changes directly, explain what changed, and report tests run and any outstanding issues.
- Do not silently remove, replace, or rewrite existing work. Inspect it first and explain consequential changes.

## Engineering standards

- Prioritise correctness, security, maintainability, and a coherent end-to-end product.
- Follow the architecture and constraints in `product-detail.md`; do not select a different stack or protocol design without explaining why and obtaining approval where the change affects an agreed decision.
- For Solana and Anchor work, verify current APIs and recommended practices against official documentation. Do not rely on guessed instruction names, account layouts, SDK methods, or outdated examples.
- Treat smart contracts, market funds, access control, and resolution authority as security-critical. Validate permissions on-chain; frontend checks alone are not security controls.
- Never introduce a backend or resolver capability to move or withdraw market funds unless the product specification explicitly allows it.
- Add or update tests for important behaviour, especially authorisation, market state transitions, trading, resolution, settlement, and failure cases.
- Never claim code is tested, deployed, audited, or working unless that has actually been verified.

## Research and decisions

- Prefer official documentation, source code, and primary sources for technical research.
- Verify time-sensitive dependencies and explain version or network assumptions.
- Before adopting a new service, SDK, oracle, data provider, or protocol integration, check its current availability, compatibility, licensing, and limitations.
- Record material new decisions and changes in the appropriate project documentation when asked. Keep `CLAUDE.md` focused on working instructions; keep product requirements in `product-detail.md`.

## Communication

Be direct and specific. Explain trade-offs and risks plainly. Ask only for information that is genuinely necessary; otherwise make a clearly labelled, reasonable recommendation and continue with the requested task. Do not broaden the scope without a good reason.
