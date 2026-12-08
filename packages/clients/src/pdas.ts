// Every derived address of both programs, from the seeds in
// `docs/protocol/accounts.md` ("PDA seeds"). Hand-written: the generated
// clients cannot derive addresses whose seeds come from account data (the
// market number) or Anchor's event authority. Mirrors
// `crates/trayse-invariants/src/pda.rs`.
import {
  type Address,
  getAddressEncoder,
  getProgramDerivedAddress,
  getU16Encoder,
  getU64Encoder,
} from '@solana/kit';

import { TRAYSE_MARKETS_PROGRAM_ADDRESS } from './generated/markets';
import { TRAYSE_RESOLUTION_PROGRAM_ADDRESS } from './generated/resolution';

export const RESOLUTION_ID = TRAYSE_RESOLUTION_PROGRAM_ADDRESS as Address;
export const MARKETS_ID = TRAYSE_MARKETS_PROGRAM_ADDRESS as Address;
export const BPF_LOADER_UPGRADEABLE =
  'BPFLoaderUpgradeab1e11111111111111111111111' as Address;

const TEMPLATE_ID_LEN = 48;
const TEMPLATE_ID_SEED_SPLIT = 32;

const text = (s: string) => new TextEncoder().encode(s);
const addr = (a: Address) => getAddressEncoder().encode(a);
const u64 = (n: bigint | number) => getU64Encoder().encode(BigInt(n));
const u16 = (n: number) => getU16Encoder().encode(n);

type Seed = Parameters<typeof getProgramDerivedAddress>[0]['seeds'][number];

async function find(programAddress: Address, seeds: Seed[]): Promise<Address> {
  const [address] = await getProgramDerivedAddress({ programAddress, seeds });
  return address;
}

/** Zero-padded ASCII field of `len` bytes (template ids, categories, URIs). */
export function padded(s: string, len: number): Uint8Array {
  const bytes = text(s);
  if (bytes.length > len) throw new Error(`field too long (${bytes.length} > ${len}): ${s}`);
  const out = new Uint8Array(len);
  out.set(bytes);
  return out;
}

export const programData = (program: Address) => find(BPF_LOADER_UPGRADEABLE, [addr(program)]);
export const eventAuthority = (program: Address) => find(program, [text('__event_authority')]);

// Resolution program.
export const resolutionConfig = () => find(RESOLUTION_ID, [text('config')]);
export const bondVault = () => find(RESOLUTION_ID, [text('bond_vault')]);
export const dispute = (resolutionPda: Address, disputer: Address) =>
  find(RESOLUTION_ID, [text('dispute'), addr(resolutionPda), addr(disputer)]);
export const resolver = (authority: Address) => find(RESOLUTION_ID, [text('resolver'), addr(authority)]);
export function template(id: Uint8Array, version: number) {
  if (id.length !== TEMPLATE_ID_LEN) throw new Error('template id must be 48 bytes');
  return find(RESOLUTION_ID, [
    text('template'),
    id.slice(0, TEMPLATE_ID_SEED_SPLIT),
    id.slice(TEMPLATE_ID_SEED_SPLIT),
    u16(version),
  ]);
}
export const integrator = (authority: Address) => find(RESOLUTION_ID, [text('integrator'), addr(authority)]);
export const resolution = (integratorPda: Address, marketRef: Uint8Array) =>
  find(RESOLUTION_ID, [text('resolution'), addr(integratorPda), marketRef]);

// Markets program.
export const appConfig = () => find(MARKETS_ID, [text('app_config')]);
export const creator = (wallet: Address) => find(MARKETS_ID, [text('creator'), addr(wallet)]);
export const market = (creatorWallet: Address, number: bigint | number) =>
  find(MARKETS_ID, [text('market'), addr(creatorWallet), u64(number)]);
export const marketAccess = (marketPda: Address, wallet: Address) =>
  find(MARKETS_ID, [text('market_access'), addr(marketPda), addr(wallet)]);
export const channel = (creatorWallet: Address, number: bigint | number) =>
  find(MARKETS_ID, [text('channel'), addr(creatorWallet), u64(number)]);
export const channelMember = (channelPda: Address, wallet: Address) =>
  find(MARKETS_ID, [text('channel_member'), addr(channelPda), addr(wallet)]);
export const position = (marketPda: Address, wallet: Address) =>
  find(MARKETS_ID, [text('position'), addr(marketPda), addr(wallet)]);
export const vault = (marketPda: Address) => find(MARKETS_ID, [text('vault'), addr(marketPda)]);
export const integratorAuthority = () => find(MARKETS_ID, [text('integrator_authority')]);
export const appIntegrator = async () => integrator(await integratorAuthority());
/** The Resolution record a Markets market registers (`market_ref` = market address). */
export const marketResolution = async (marketPda: Address) =>
  resolution(await appIntegrator(), new Uint8Array(addr(marketPda)));
