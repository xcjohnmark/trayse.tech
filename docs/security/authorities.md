# Authority inventory (devnet)

Every key that can change Trayse's state, where it lives, and what the programs let it do. Checked on 8 Dec 2026 against the devnet accounts (`ProtocolConfig`, `AppConfig`, `solana program show`) and the account constraints in `programs/`. This is the devnet set-up; before mainnet the roles held by the deployer move to a Squads multisig (phase 7.2.3, not done).

## On-chain roles

| Role | Devnet holder | Key lives | Can | Cannot (where it is enforced) |
|---|---|---|---|---|
| Upgrade authority, both programs | `375QS4KY…rkws` (deployer) | Team machine, WSL `~/.config/solana/trayse-deployer.json` | Deploy new code for the Resolution and Markets programs. | Nothing in the programs limits this key. It is the most powerful one. |
| Governance (Resolution) | `375QS4KY…rkws` | Same deployer key | `set_config` (including replacing governance, registrar, arbiter and the bond treasury, and the bond amount and windows), `add_resolver`, `remove_resolver`, `register_template`, `set_template_status`, `register_integrator` while registration is closed (it is open on devnet). | Post an outcome or rule directly: `post_outcome` needs a registered resolver account and `rule_dispute` the arbiter. It could appoint itself to either role, but only through a public `set_config` or `add_resolver` transaction. Move market funds: vaults belong to the Markets program. |
| Arbiter | `375QS4KY…rkws` | Same deployer key | `open_review`: open a case without a bond on a posted record, inside its dispute window, once per record. `rule_dispute` (confirm, correct or void) on a record with an open case. | Rule on a record with no open case, or open one after the window has closed (`require_window_open`). Move funds: `settle_bond` is permissionless and pays only the treasury (confirm) or the disputer (correct, void). |
| Registrar | `G8G3egSm…L8ZJ` | Team machine, `~/.config/solana/trayse/registrar.json`, used by the protocol API | Co-sign `register_resolution` for approval-mode templates. | Post, rule, or move funds: it is checked only in `register_resolution`. |
| Resolver | `9XaV7bKi…gQV7` | Team machine, `~/.config/solana/trayse/resolver.json`, used only by `trayse-signer` | `post_outcome`. On a Pyth price template it may post only a void, and only after the price window has closed (`OnChainVerifiedTemplate`). | Post on a record whose declared creator it is, or before the record's earliest resolution time (both in `post_outcome`). Move funds. The signing service also refuses anything but exactly one `post_outcome`. |
| Standby resolver | `4znsxLG5…1EVD` | Team machine, `~/.config/solana/trayse/standby.json` | Same as the resolver; kept for failover. | Same limits. |
| App admin (Markets) | `375QS4KY…rkws` | Same deployer key | `set_config` (fees and minimums for new markets, the app fee destination, the admin keys), `set_pause`, `register_integrator`, and claiming the app's fee share (`claim_fees`, App). | Take creators' or traders' funds: payouts go only to position owners and the market's creator. A pause blocks only `create_market`, `fund_market` and `buy`; selling, redeeming and refunds stay open. |
| Creator admin (Markets) | `375QS4KY…rkws` | Same deployer key | `grant_creator`, `revoke_creator`. | Affect a market that already exists: the creator record is checked only by `create_market` and `create_channel`. |

## Accounts that receive funds

| Account | Devnet address | Owner | Receives |
|---|---|---|---|
| Bond treasury (Resolution) | `Hdy65ma7…zg7A` | Deployer | Forfeited dispute bonds (`settle_bond` after a confirm ruling). |
| App fee destination (Markets) | `Hdy65ma7…zg7A` (the same account) | Deployer | The app's share of trading fees (`claim_fees`, App). |
| Bond vault | PDA of the Resolution program | The program | Dispute bonds until `settle_bond`. |
| Market vaults | PDAs of the Markets program | The program | Funding and trades, until redeemed, refunded, claimed or withdrawn. |

## Off-chain keys that are not on-chain authorities

| Key | Lives | Used for |
|---|---|---|
| Evidence upload key `aFEFmL68…pq3` | `~/.config/solana/trayse/evidence.json` | Paying for permanent evidence uploads (Arweave). Never the resolver key; holds no on-chain role. |
| App API key | `~/.config/solana/trayse/api-key-app.txt` | The Trayse app's key for the protocol API. |
| Signer ledger | `~/.config/solana/trayse/signer-ledger.json` | Not a key: the signing service's record of what it has signed, so it never signs two different results for one record. |

## Concentration today

On devnet one key (the deployer) holds the upgrade authority, governance, the arbiter, the app admin and the creator admin, and owns the treasury. That is deliberate for testing and is the main item for the mainnet hand-over (phase 7.2.3). The resolver, standby and registrar keys are separate, and none of them can move funds.
