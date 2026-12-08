// Client of the example integrator: what an outside team's front end would do,
// using only @trayse/sdk, the Resolution program's public interface and the
// example program's own IDL.
//
//   npx tsx demo.ts init                 register the program's integrator identity
//   npx tsx demo.ts create [minutes]     BTC/USD >= strike market, expiring in N minutes (default 5)
//   npx tsx demo.ts status <market>      market, record, and the §23.5 verification
//   npx tsx demo.ts watch <market>       follow the record's state over the websocket
//   npx tsx demo.ts finalize <market>    after the dispute window (anyone may send it)
//   npx tsx demo.ts settle <market>      the example program settles on the Final record
//
// Between `create` and `finalize`, Trayse posts the outcome: for price
// templates, `resolve_with_pyth` with the Pyth update at expiry (today
// `npm run settle -- --all` in packages/clients, the interim price resolver).
//
// Environment: RPC_URL (default public devnet), WS_URL, KEYPAIR (default
// ~/.config/solana/trayse-deployer.json), GOVERNANCE_KEYPAIR (init only,
// while integrator registration is closed).
import { createHash, randomBytes } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

import {
  type Address,
  type Instruction,
  type KeyPairSigner,
  AccountRole,
  address,
  appendTransactionMessageInstructions,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  createTransactionMessage,
  fixEncoderSize,
  getAddressDecoder,
  getAddressEncoder,
  getBooleanDecoder,
  getBooleanEncoder,
  getBytesEncoder,
  getI32Encoder,
  getI64Decoder,
  getI64Encoder,
  getProgramDerivedAddress,
  getSignatureFromTransaction,
  getStructDecoder,
  getStructEncoder,
  getU16Encoder,
  getU64Decoder,
  getU64Encoder,
  getU8Decoder,
  getU8Encoder,
  pipe,
  sendAndConfirmTransactionFactory,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
} from '@solana/kit';
import {
  RESOLUTION_PROGRAM,
  ResolutionState,
  commitParameters,
  configAddress,
  eventAuthority,
  fetchMaybeResolution,
  fetchTemplate,
  finalResult,
  finalize,
  integratorAddress,
  resolutionAddress,
  templateAddress,
  templateIdBytes,
  toHex,
  verifyParameters,
  verifyTemplateSpec,
  watchResolution,
} from '@trayse/sdk';

const EXAMPLE = address('4e8uaDsAu3Efu5AsJGizvjK5FeZp9p4xR2SVoHDiqYJE');
const SYSTEM = address('11111111111111111111111111111111');
const TEMPLATE = { id: 'crypto.price_at_time.gte', version: 1 };
const HERE = new URL('.', import.meta.url).pathname;
const REPO = join(HERE, '../../..');
const OUT = join(HERE, '../deployments');

const rpcUrl = process.env.RPC_URL ?? 'https://api.devnet.solana.com';
const rpc = createSolanaRpc(rpcUrl);
const subs = createSolanaRpcSubscriptions(process.env.WS_URL ?? rpcUrl.replace(/^http/, 'ws'));
const send = sendAndConfirmTransactionFactory({ rpc, rpcSubscriptions: subs });

const home = (p: string) => p.replace(/^~(?=\/)/, homedir());
const keypair = async (p: string) =>
  createKeyPairSignerFromBytes(new Uint8Array(JSON.parse(readFileSync(home(p), 'utf8'))));

// Anchor instruction and account discriminators.
const disc = (s: string) => createHash('sha256').update(s).digest().subarray(0, 8);
const text = (s: string) => new TextEncoder().encode(s);
const pda = async (seeds: Uint8Array[]) => (await getProgramDerivedAddress({ programAddress: EXAMPLE, seeds }))[0];
const authority = () => pda([text('authority')]);
const marketAddress = (creator: Address, id: bigint) =>
  pda([text('market'), new Uint8Array(getAddressEncoder().encode(creator)), new Uint8Array(getU64Encoder().encode(id))]);

const ro = (a: Address) => ({ address: a, role: AccountRole.READONLY });
const rw = (a: Address) => ({ address: a, role: AccountRole.WRITABLE });
const signer = (s: KeyPairSigner, writable = false) => ({
  address: s.address,
  role: writable ? AccountRole.WRITABLE_SIGNER : AccountRole.READONLY_SIGNER,
  signer: s,
});
// Anchor's placeholder for an omitted optional account: the program's own id.
const none = ro(EXAMPLE);

async function sendIxs(payer: KeyPairSigner, ixs: Instruction[], label: string) {
  const { value: blockhash } = await rpc.getLatestBlockhash().send();
  const msg = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayerSigner(payer, m),
    (m) => setTransactionMessageLifetimeUsingBlockhash(blockhash, m),
    (m) => appendTransactionMessageInstructions(ixs, m),
  );
  const tx = await signTransactionMessageWithSigners(msg);
  const sig = getSignatureFromTransaction(tx);
  await send(tx as Parameters<typeof send>[0], { commitment: 'confirmed' });
  console.log(`${label}: ${sig}`);
  return sig;
}

const registrationArgs = getStructEncoder([
  ['templateId', fixEncoderSize(getBytesEncoder(), 48)],
  ['templateVersion', getU16Encoder()],
  ['parameterCommitment', fixEncoderSize(getBytesEncoder(), 32)],
  ['outcomeCount', getU8Encoder()],
  ['tradingCutoff', getI64Encoder()],
  ['earliestResolution', getI64Encoder()],
  ['resolveDeadline', getI64Encoder()],
  ['restricted', getBooleanEncoder()],
  ['feedId', fixEncoderSize(getBytesEncoder(), 32)],
  ['strikePrice', getI64Encoder()],
  ['strikeExpo', getI32Encoder()],
]);

const marketDecoder = getStructDecoder([
  ['creator', getAddressDecoder()],
  ['marketId', getU64Decoder()],
  ['resolution', getAddressDecoder()],
  ['outcomeCount', getU8Decoder()],
  ['tradingCutoff', getI64Decoder()],
  ['settled', getBooleanDecoder()],
  ['void', getBooleanDecoder()],
  ['winningOutcome', getU8Decoder()],
  ['bump', getU8Decoder()],
]);

async function fetchMarket(market: Address) {
  const a = await rpc.getAccountInfo(market, { encoding: 'base64' }).send();
  if (!a.value) throw new Error(`no market ${market}`);
  const data = Buffer.from(a.value.data[0], 'base64');
  if (!data.subarray(0, 8).equals(disc('account:Market'))) throw new Error(`${market} is not an example market`);
  return marketDecoder.decode(data.subarray(8));
}

const record = (market: Address) => join(OUT, `${market}.json`);

async function init(payer: KeyPairSigner) {
  const governance = process.env.GOVERNANCE_KEYPAIR ? await keypair(process.env.GOVERNANCE_KEYPAIR) : undefined;
  const auth = await authority();
  await sendIxs(payer, [{
    programAddress: EXAMPLE,
    accounts: [
      signer(payer, true), ro(auth), ro(await configAddress()),
      governance ? signer(governance) : none,
      rw(await integratorAddress(auth)), ro(SYSTEM), ro(await eventAuthority()), ro(RESOLUTION_PROGRAM),
    ],
    data: disc('global:initialize'),
  }], 'initialize');
  console.log(`integrator ${await integratorAddress(auth)} (authority ${auth}, a PDA of ${EXAMPLE})`);
}

async function create(payer: KeyPairSigner, minutes: number) {
  const template = await templateAddress(TEMPLATE.id, TEMPLATE.version);
  const t = (await fetchTemplate(rpc, template)).data;
  const feed = Uint8Array.from(t.feedAllowlist[0]);
  // The current price, only to pick a strike near it (Hermes; PYTH_API_KEY).
  const r = await fetch(`https://hermes.pyth.network/v2/updates/price/latest?ids[]=${toHex(feed)}&parsed=true`, {
    headers: process.env.PYTH_API_KEY ? { Authorization: `Bearer ${process.env.PYTH_API_KEY}` } : {},
  });
  if (!r.ok) throw new Error(`Hermes ${r.status}: set PYTH_API_KEY`);
  const p = (await r.json()).parsed[0].price as { price: string; expo: number };
  const unit = 10n ** BigInt(-p.expo);
  const strikePrice = (BigInt(p.price) / unit) * unit; // whole dollars
  const strike = (strikePrice / unit).toString();
  const expiry = Math.ceil(Date.now() / 1000 / 60) * 60 + minutes * 60;

  // The parameter document, committed with a fresh salt (kept below).
  const parameters = { template: `${TEMPLATE.id}@${TEMPLATE.version}`, feed_id: toHex(feed), strike, expiry_utc: expiry };
  const parametersJson = JSON.stringify(parameters);
  const salt = new Uint8Array(randomBytes(32));
  const commitment = await commitParameters(parametersJson, salt);

  const marketId = BigInt(Date.now());
  const market = await marketAddress(payer.address, marketId);
  const auth = await authority();
  const integrator = await integratorAddress(auth);
  const resolution = await resolutionAddress(integrator, market);
  const data = new Uint8Array([
    ...disc('global:create_market'),
    ...getU64Encoder().encode(marketId),
    ...registrationArgs.encode({
      templateId: templateIdBytes(TEMPLATE.id), templateVersion: TEMPLATE.version,
      parameterCommitment: commitment, outcomeCount: 2,
      tradingCutoff: BigInt(expiry), earliestResolution: BigInt(expiry), resolveDeadline: BigInt(expiry + 86_400),
      restricted: false, feedId: feed, strikePrice, strikeExpo: p.expo,
    }),
  ]);
  const sig = await sendIxs(payer, [{
    programAddress: EXAMPLE,
    accounts: [
      signer(payer, true), rw(market), ro(auth), ro(integrator), ro(await configAddress()), ro(template),
      none, rw(resolution), ro(SYSTEM), ro(await eventAuthority()), ro(RESOLUTION_PROGRAM),
    ],
    data,
  }], 'create_market (registers the resolution record by CPI)');
  mkdirSync(OUT, { recursive: true });
  writeFileSync(record(market), `${JSON.stringify({
    cluster: 'devnet', program: EXAMPLE, market, market_id: marketId.toString(), resolution, integrator,
    question: `Will BTC/USD be at or above ${strike} at ${new Date(expiry * 1000).toISOString()}?`,
    parameters, parameters_json: parametersJson, salt: toHex(salt), parameter_commitment: toHex(commitment),
    signatures: { create_market: sig },
  }, null, 2)}\n`);
  console.log(`market ${market}\nresolution ${resolution}\nwrote ${record(market)}`);
}

async function status(market: Address) {
  const m = await fetchMarket(market);
  // §23.5 step 1: derive the record from our integrator and the market; never take it from input.
  const derived = await resolutionAddress(await integratorAddress(await authority()), market);
  if (derived !== m.resolution) throw new Error(`market points at ${m.resolution}, derived ${derived}`);
  const r = await fetchMaybeResolution(rpc, derived);
  if (!r.exists) throw new Error('no resolution record');
  // §23.5 step 2: owned by the Resolution program (the SDK's decoder checked the discriminator).
  const info = await rpc.getAccountInfo(derived, { encoding: 'base64' }).send();
  console.log(`record ${derived}: owner ${info.value?.owner === RESOLUTION_PROGRAM ? 'Resolution program' : `WRONG ${info.value?.owner}`}`);
  console.log(`state ${ResolutionState[r.data.state]}; result ${JSON.stringify(finalResult(r.data))}`);
  console.log(`market: settled ${m.settled}, void ${m.void}, winning outcome ${m.winningOutcome}`);
  // §23.5 step 5: the rules did not change.
  const t = (await fetchTemplate(rpc, r.data.template)).data;
  const spec = readFileSync(join(REPO, `templates/${TEMPLATE.id}/${TEMPLATE.version}.json`));
  console.log(`template spec hash matches the template account: ${(await verifyTemplateSpec(spec, t)).ok}`);
  if (existsSync(record(market))) {
    const saved = JSON.parse(readFileSync(record(market), 'utf8'));
    console.log(`parameters re-commit to the record: ${(await verifyParameters(saved.parameters_json, saved.salt, r.data)).ok}`);
  }
  if (r.data.state >= ResolutionState.OutcomePosted) console.log(`evidence hash ${toHex(r.data.evidenceHash)}`);
  return { market: m, record: r.data };
}

async function watch(market: Address) {
  const m = await fetchMarket(market);
  console.log(`watching ${m.resolution} (Ctrl-C to stop)`);
  await watchResolution(subs, m.resolution, (r, slot) => {
    console.log(`slot ${slot}: ${ResolutionState[r.state]} ${JSON.stringify(finalResult(r))}`);
  });
}

async function settle(payer: KeyPairSigner, market: Address) {
  const m = await fetchMarket(market);
  const sig = await sendIxs(payer, [{
    programAddress: EXAMPLE,
    accounts: [rw(market), ro(await authority()), ro(m.resolution)],
    data: disc('global:settle'),
  }], 'settle');
  const after = await fetchMarket(market);
  console.log(`settled ${after.settled}: ${after.void ? 'void' : `outcome ${after.winningOutcome}`}`);
  if (existsSync(record(market))) {
    const saved = JSON.parse(readFileSync(record(market), 'utf8'));
    saved.result = after.void ? { kind: 'void' } : { kind: 'outcome', index: after.winningOutcome };
    saved.signatures.settle = sig;
    writeFileSync(record(market), `${JSON.stringify(saved, null, 2)}\n`);
  }
}

async function main() {
  const [cmd, arg] = process.argv.slice(2);
  const payer = await keypair(process.env.KEYPAIR ?? '~/.config/solana/trayse-deployer.json');
  switch (cmd) {
    case 'init': return init(payer);
    case 'create': return create(payer, Number(arg ?? 5));
    case 'status': return void (await status(address(arg)));
    case 'watch': return watch(address(arg));
    case 'finalize': {
      const m = await fetchMarket(address(arg));
      const sig = await sendIxs(payer, [await finalize(m.resolution)], 'finalize');
      if (existsSync(record(address(arg)))) {
        const saved = JSON.parse(readFileSync(record(address(arg)), 'utf8'));
        saved.signatures.finalize = sig;
        writeFileSync(record(address(arg)), `${JSON.stringify(saved, null, 2)}\n`);
      }
      return;
    }
    case 'settle': return settle(payer, address(arg));
    default: throw new Error('usage: demo.ts init | create [minutes] | status|watch|finalize|settle <market>');
  }
}

main().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });
