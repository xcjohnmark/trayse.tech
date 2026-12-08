# Example integrator

A minimal outside program and client that use the Trayse resolution protocol
through its public interfaces only (product-detail.md §23.4–23.6, Flows 20
and 21). It is built as a separate workspace, as another team would build it:

| It uses | Not |
|---|---|
| The Resolution program's published IDL (`idls/trayse_resolution.json`, a copy of `/idls`), through `declare_program!` | The Resolution program's source crate |
| `trayse-resolution-reader` (crates/), to check the record before settling | Any Trayse-internal crate |
| `@trayse/sdk` (packages/sdk) in the client | The Trayse app's code |

## The program (`programs/example-integrator`)

Program id (devnet): `4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE`.

| Instruction | What it does |
|---|---|
| `initialize` | Registers the program's integrator identity: a PDA of this program (`["authority"]`) is the integrator authority, so only this program can register or cancel its markets' records. CPI `register_integrator`; governance co-signs only while integrator registration is closed. |
| `create_market(market_id, args)` | Creates the market account and, in the same instruction, registers its resolution record (CPI `register_resolution`, signed by the authority PDA). The market's address is the market reference and the caller is the declared creator, both fixed by the program. A market therefore never exists unregistered. For approval-mode templates the registrar's co-signature (from `POST /registrations/approve`) passes through the CPI. |
| `settle` | Reads the record with `trayse_resolution_reader::read_final`: owned by the Resolution program, at the address derived from this program's integrator and this market, a resolution record, state Final. Stores the winning outcome or void. Anyone may call it. |

Trading, pricing, custody and the refund policy on a void are the integrator's
own (§23.6) and are left out.

## The client (`app/demo.ts`)

Runs in WSL (keypairs live there), on devnet:

```bash
cd examples/integrator/app && npm install
npx tsx demo.ts init                 # once
npx tsx demo.ts create 5             # BTC/USD >= strike, expiring in 5 minutes
npx tsx demo.ts watch <market>       # state changes over the websocket
# Trayse posts the outcome after expiry (price templates: resolve_with_pyth)
npx tsx demo.ts finalize <market>    # after the template's dispute window
npx tsx demo.ts settle <market>
npx tsx demo.ts status <market>      # the §23.5 checks, printed
```

`create` builds the parameter document, commits to it with a fresh salt
(`commitParameters`) and keeps both in `deployments/<market>.json`, so
`status` can re-derive the commitment (`verifyParameters`) and check the
template specification against the template account (`verifyTemplateSpec`).

## Build

```bash
anchor build   # in WSL; target/deploy/example_integrator-keypair.json is the program key
```
