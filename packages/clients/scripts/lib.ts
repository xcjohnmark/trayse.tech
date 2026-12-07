// Shared helpers for the operations scripts (local Surfpool and devnet):
// connection, transaction sending, test-token setup, and the idempotent
// protocol and application setup steps. Every step reads the chain first and
// skips work that is already done, so a script can be re-run safely.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  type Address,
  type Instruction,
  type KeyPairSigner,
  type TransactionSigner,
  airdropFactory,
  appendTransactionMessageInstructions,
  assertIsTransactionWithBlockhashLifetime,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  fetchEncodedAccount,
  generateKeyPairSigner,
  getSignatureFromTransaction,
  lamports,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
} from '@solana/kit';
import { getCreateAccountInstruction } from '@solana-program/system';
import {
  TOKEN_PROGRAM_ADDRESS,
  findAssociatedTokenPda,
  getCreateAssociatedTokenIdempotentInstructionAsync,
  getInitializeMintInstruction,
  getMintSize,
  getMintToInstruction,
} from '@solana-program/token';

import * as mkt from '../src/generated/markets';
import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';

const here = dirname(fileURLToPath(import.meta.url));
export const REPO = join(here, '..', '..', '..');
export const USDC = 1_000_000n;

// ---------------------------------------------------------------------------
// Connection and sending
// ---------------------------------------------------------------------------

export type Net = {
  rpc: ReturnType<typeof createSolanaRpc>;
  send: ReturnType<typeof sendAndConfirmTransactionFactory>;
  airdrop: ReturnType<typeof airdropFactory>;
};

export function connect(rpcUrl: string, wsUrl: string): Net {
  const rpc = createSolanaRpc(rpcUrl);
  const rpcSubscriptions = createSolanaRpcSubscriptions(wsUrl);
  return {
    rpc,
    send: sendAndConfirmTransactionFactory({ rpc, rpcSubscriptions }),
    airdrop: airdropFactory({ rpc, rpcSubscriptions }),
  };
}

export async function loadKeypair(path: string): Promise<KeyPairSigner> {
  const bytes = new Uint8Array(JSON.parse(readFileSync(path, 'utf8')));
  return createKeyPairSignerFromBytes(bytes);
}

/** Sends one transaction and returns its signature. */
export async function sendIxs(
  net: Net,
  feePayer: TransactionSigner,
  ixs: Instruction[],
  label: string,
): Promise<string> {
  const { value: blockhash } = await net.rpc.getLatestBlockhash().send();
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayerSigner(feePayer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstructions(ixs, m),
  );
  const tx = await signTransactionMessageWithSigners(message);
  assertIsTransactionWithBlockhashLifetime(tx);
  const signature = getSignatureFromTransaction(tx);
  try {
    await net.send(tx, { commitment: 'confirmed' });
  } catch (e) {
    const logs = await net.rpc
      .getTransaction(signature, { maxSupportedTransactionVersion: 0, commitment: 'confirmed', encoding: 'json' })
      .send()
      .catch(() => null);
    console.error(`${label} failed`, logs?.meta?.logMessages ?? e);
    throw e;
  }
  console.log(`${label}: ${signature}`);
  return signature;
}

export async function exists(net: Net, address: Address): Promise<boolean> {
  return (await fetchEncodedAccount(net.rpc, address)).exists;
}

export async function fundSol(net: Net, to: Address, sol: number) {
  await net.airdrop({
    recipientAddress: to,
    lamports: lamports(BigInt(sol) * 1_000_000_000n),
    commitment: 'confirmed',
  });
}

// ---------------------------------------------------------------------------
// Test collateral (a classic SPL mint with 6 decimals standing in for USDC)
// ---------------------------------------------------------------------------

export async function createMint(net: Net, payer: KeyPairSigner, decimals = 6): Promise<Address> {
  const mint = await generateKeyPairSigner();
  const space = BigInt(getMintSize());
  const rent = await net.rpc.getMinimumBalanceForRentExemption(space).send();
  await sendIxs(
    net,
    payer,
    [
      getCreateAccountInstruction({
        payer,
        newAccount: mint,
        lamports: rent,
        space,
        programAddress: TOKEN_PROGRAM_ADDRESS,
      }),
      getInitializeMintInstruction({ mint: mint.address, decimals, mintAuthority: payer.address }),
    ],
    'create test collateral mint',
  );
  return mint.address;
}

/** The owner's associated token account, created if needed, topped up by `amount`. */
export async function tokenAccount(
  net: Net,
  payer: KeyPairSigner,
  mint: Address,
  owner: Address,
  amount = 0n,
): Promise<Address> {
  const [ata] = await findAssociatedTokenPda({ owner, mint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
  const ixs: Instruction[] = [
    await getCreateAssociatedTokenIdempotentInstructionAsync({ payer, owner, mint }),
  ];
  if (amount > 0n) {
    ixs.push(getMintToInstruction({ mint, token: ata, mintAuthority: payer, amount }));
  }
  await sendIxs(net, payer, ixs, `token account for ${owner.slice(0, 8)}…`);
  return ata;
}

// ---------------------------------------------------------------------------
// Templates (from templates/<id>/<version>.json and templates/hashes.json)
// ---------------------------------------------------------------------------

export type TemplateSpec = {
  key: string;
  id: Uint8Array;
  version: number;
  args: Omit<
    Parameters<typeof res.getRegisterTemplateInstructionAsync>[0],
    'governance' | 'payer' | 'template' | 'eventAuthority' | 'program' | 'config' | 'systemProgram'
  >;
  feeds: Uint8Array[];
};

const hex = (s: string) => Uint8Array.from(s.match(/../g)!.map((b) => parseInt(b, 16)));

/** Builds `register_template` arguments the same way the Rust test fixtures do. */
export function templateSpec(id: string, version: number): TemplateSpec {
  const v = JSON.parse(readFileSync(join(REPO, 'templates', id, `${version}.json`), 'utf8'));
  const hashes = JSON.parse(readFileSync(join(REPO, 'templates', 'hashes.json'), 'utf8'));
  const key = `${id}@${version}`;
  const specHash = hashes.templates[key];
  if (!specHash) throw new Error(`${key} not in templates/hashes.json`);
  const outcomes = v.outcomes.length;
  const mode = v.resolver_behaviour.mode as string;
  const resolverMode = {
    on_chain_verified: res.ResolverMode.OnChainVerified,
    automatic_with_escalation: res.ResolverMode.AutomaticWithEscalation,
    manual: res.ResolverMode.Manual,
  }[mode];
  if (resolverMode === undefined) throw new Error(`unknown resolver mode ${mode}`);
  const registrationMode =
    v.resolver_behaviour.registration === 'permissionless'
      ? res.RegistrationMode.Permissionless
      : res.RegistrationMode.Approval;
  const tier = [
    res.Tier.OnChainVerifiable,
    res.Tier.OfficialSource,
    res.Tier.DocumentaryEvidence,
    res.Tier.NamedJudge,
  ][v.tier];
  if (tier === undefined) throw new Error(`unknown tier ${v.tier}`);
  const comparison = v.resolution_criteria?.evaluation?.comparison;
  const priceRule =
    comparison === 'gte' ? res.PriceRule.AtOrAbove : comparison === 'lt' ? res.PriceRule.Below : res.PriceRule.None;
  const feeds: Uint8Array[] = (v.data_sources?.primary?.feed_allowlist ?? []).map((f: { feed_id: string }) =>
    hex(f.feed_id),
  );
  const tid = pda.padded(id, 48);
  return {
    key,
    id: tid,
    version,
    feeds,
    args: {
      templateId: tid,
      templateVersion: version,
      category: pda.padded(v.category, 32),
      marketType: pda.padded(v.market_type, 32),
      minOutcomes: outcomes,
      maxOutcomes: outcomes,
      specHash: hex(specHash),
      specUri: pda.padded(`templates/${id}/${version}.json`, 128),
      resolverMode,
      registrationMode,
      tier,
      disputeWindow: BigInt(v.disputes.window_hours) * 3600n,
      voidReasonCount: v.invalidation.reasons.length,
      priceRule,
      feedAllowlist: feeds,
    },
  };
}

// ---------------------------------------------------------------------------
// Protocol and application setup (idempotent)
// ---------------------------------------------------------------------------

export type Roles = {
  /** Upgrade authority of both programs; pays for setup. */
  authority: KeyPairSigner;
  governance: KeyPairSigner;
  registrar: Address;
  arbiter: Address;
  admin: KeyPairSigner;
  creatorAdmin: KeyPairSigner;
};

/** Resolution `initialize` (upgrade authority), if the config does not exist. */
export async function initProtocol(net: Net, r: Roles, bondMint: Address, treasury: Address) {
  const config = await pda.resolutionConfig();
  if (await exists(net, config)) return console.log('resolution config exists: skip initialize');
  const ix = await res.getInitializeInstructionAsync({
    authority: r.authority,
    programData: await pda.programData(pda.RESOLUTION_ID),
    bondMint,
    treasury,
    eventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
    program: pda.RESOLUTION_ID,
    params: {
      governance: r.governance.address,
      registrar: r.registrar,
      arbiter: r.arbiter,
      defaultDisputeWindow: 24n * 3600n,
      maxRulingPeriod: 7n * 24n * 3600n,
      disputeBondAmount: 50n * USDC,
      integratorRegistrationOpen: true,
    },
  });
  await sendIxs(net, r.authority, [ix], 'resolution initialize');
}

export async function registerTemplate(net: Net, r: Roles, t: TemplateSpec) {
  const template = await pda.template(t.id, t.version);
  if (await exists(net, template)) return console.log(`template ${t.key} exists: skip`);
  const ix = await res.getRegisterTemplateInstructionAsync({
    governance: r.governance,
    payer: r.authority,
    template,
    eventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
    program: pda.RESOLUTION_ID,
    ...t.args,
  });
  await sendIxs(net, r.authority, [ix], `register template ${t.key}`);
}

export async function addResolver(net: Net, r: Roles, resolverAuthority: Address) {
  const resolver = await pda.resolver(resolverAuthority);
  if (await exists(net, resolver)) return console.log('resolver exists: skip');
  const ix = await res.getAddResolverInstructionAsync({
    governance: r.governance,
    payer: r.authority,
    resolverAuthority,
    resolver,
    eventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
    program: pda.RESOLUTION_ID,
  });
  await sendIxs(net, r.authority, [ix], 'add resolver');
}

/** Markets `initialize` (upgrade authority) and `register_integrator`. */
export async function initApp(net: Net, r: Roles, collateralMint: Address, feeDestination: Address) {
  const config = await pda.appConfig();
  if (await exists(net, config)) {
    console.log('app config exists: skip initialize');
  } else {
    const ix = await mkt.getInitializeInstructionAsync({
      authority: r.authority,
      programData: await pda.programData(pda.MARKETS_ID),
      collateralMint,
      feeDestination,
      eventAuthority: await pda.eventAuthority(pda.MARKETS_ID),
      program: pda.MARKETS_ID,
      params: {
        admin: r.admin.address,
        creatorAdmin: r.creatorAdmin.address,
        // Placeholders (O2, O3 and the price band are not set by the spec).
        feeRateBps: 100,
        creatorFeeShareBps: 5_000,
        minFunding: 10n * USDC,
        minTrade: 10_000n,
        priceMinPpm: 10_000,
        priceMaxPpm: 990_000,
      },
    });
    await sendIxs(net, r.authority, [ix], 'markets initialize');
  }
  const integrator = await pda.appIntegrator();
  if (await exists(net, integrator)) return console.log('app integrator exists: skip');
  const ix = await mkt.getRegisterIntegratorInstructionAsync({
    admin: r.admin,
    payer: r.authority,
    resolutionConfig: await pda.resolutionConfig(),
    integrator,
    resolutionEventAuthority: await pda.eventAuthority(pda.RESOLUTION_ID),
  });
  await sendIxs(net, r.authority, [ix], 'register integrator');
}

export async function grantCreator(net: Net, r: Roles, wallet: Address) {
  const creator = await mkt.fetchMaybeCreator(net.rpc, await pda.creator(wallet));
  if (creator.exists && creator.data.status === mkt.CreatorStatus.Active) {
    return console.log('creator already active: skip');
  }
  const ix = await mkt.getGrantCreatorInstructionAsync({
    creatorAdmin: r.creatorAdmin,
    payer: r.authority,
    eventAuthority: await pda.eventAuthority(pda.MARKETS_ID),
    program: pda.MARKETS_ID,
    wallet,
  });
  await sendIxs(net, r.authority, [ix], 'grant creator');
}
