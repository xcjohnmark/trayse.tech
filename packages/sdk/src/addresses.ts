// Address derivation for the accounts an integrator touches (spec §21.1,
// docs/protocol/accounts.md "PDA seeds").
import { type Address, getAddressEncoder } from '@solana/kit';
import { pdas } from '@trayse/clients';

export const RESOLUTION_PROGRAM = pdas.RESOLUTION_ID;
export const TEMPLATE_ID_LEN = 48;
export const MARKET_REF_LEN = 32;

/** A template identifier as stored on-chain: ASCII, zero-padded to 48 bytes. */
export const templateIdBytes = (id: string) => pdas.padded(id, TEMPLATE_ID_LEN);

/** A market reference: 32 bytes, or an address used as one. */
export function marketRefBytes(ref: Address | Uint8Array): Uint8Array {
  if (typeof ref !== 'string') {
    if (ref.length !== MARKET_REF_LEN) throw new Error('market reference must be 32 bytes');
    return ref;
  }
  return new Uint8Array(getAddressEncoder().encode(ref));
}

/** The `Integrator` account of an integrator authority. */
export const integratorAddress = (authority: Address) => pdas.integrator(authority);

/** The resolution record of an integrator's market. */
export const resolutionAddress = (integrator: Address, marketRef: Address | Uint8Array) =>
  pdas.resolution(integrator, marketRefBytes(marketRef));

/** The `Template` account of a template version. */
export const templateAddress = (id: string, version: number) => pdas.template(templateIdBytes(id), version);

/** A disputer's bonded `Dispute` account on a record. */
export const disputeAddress = (resolution: Address, disputer: Address) => pdas.dispute(resolution, disputer);

export const configAddress = () => pdas.resolutionConfig();
export const bondVaultAddress = () => pdas.bondVault();
export const eventAuthority = () => pdas.eventAuthority(RESOLUTION_PROGRAM);
