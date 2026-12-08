// Builders for the three Resolution-program instructions an integrator (or
// anyone) sends: register_resolution, file_dispute and finalize. Every
// derived account is filled in; callers pass signers and arguments.
import { type Address, type TransactionSigner } from '@solana/kit';
import * as res from '@trayse/clients/resolution';

import {
  RESOLUTION_PROGRAM,
  configAddress,
  disputeAddress,
  eventAuthority,
  integratorAddress,
  marketRefBytes,
  resolutionAddress,
  templateAddress,
  templateIdBytes,
} from './addresses';
import type { ApproveResponse } from './api';

const hex = (s: string) => {
  if (!/^([0-9a-f]{2})*$/.test(s)) throw new Error('not lowercase hex');
  return Uint8Array.from(s.match(/../g) ?? [], (b) => parseInt(b, 16));
};

export type RegisterResolutionInput = {
  /** The integrator authority (a wallet, or a PDA signing through CPI). */
  authority: TransactionSigner;
  payer: TransactionSigner;
  marketRef: Address | Uint8Array;
  templateId: string;
  templateVersion: number;
  parameterCommitment: Uint8Array;
  declaredCreator: Address;
  outcomeCount: number;
  tradingCutoff: bigint;
  earliestResolution: bigint;
  resolveDeadline: bigint;
  restricted?: boolean;
  /** On-chain-verified (price) templates only. */
  price?: { feedId: Uint8Array; strikePrice: bigint; strikeExpo: number };
  /** Approval-mode templates: the registrar, whose signature the API supplies. */
  registrar?: TransactionSigner;
};

export async function registerResolution(i: RegisterResolutionInput) {
  const integrator = await integratorAddress(i.authority.address);
  return res.getRegisterResolutionInstructionAsync({
    authority: i.authority,
    payer: i.payer,
    config: await configAddress(),
    integrator,
    template: await templateAddress(i.templateId, i.templateVersion),
    registrar: i.registrar,
    resolution: await resolutionAddress(integrator, i.marketRef),
    eventAuthority: await eventAuthority(),
    program: RESOLUTION_PROGRAM,
    marketRef: marketRefBytes(i.marketRef),
    templateId: templateIdBytes(i.templateId),
    templateVersion: i.templateVersion,
    parameterCommitment: i.parameterCommitment,
    declaredCreator: i.declaredCreator,
    outcomeCount: i.outcomeCount,
    tradingCutoff: i.tradingCutoff,
    earliestResolution: i.earliestResolution,
    resolveDeadline: i.resolveDeadline,
    restricted: i.restricted ?? false,
    price: i.price ?? { feedId: new Uint8Array(32), strikePrice: 0n, strikeExpo: 0 },
  });
}

/** `register_resolution` from an API approval (`ProtocolApi.approve`). */
export function registerResolutionFromApproval(
  q: ApproveResponse,
  signers: { authority: TransactionSigner; payer: TransactionSigner; registrar?: TransactionSigner },
) {
  return registerResolution({
    ...signers,
    marketRef: q.market_ref as Address,
    templateId: q.template_id,
    templateVersion: q.template_version,
    parameterCommitment: hex(q.parameter_commitment),
    declaredCreator: q.declared_creator as Address,
    outcomeCount: q.outcome_count,
    tradingCutoff: BigInt(q.trading_cutoff),
    earliestResolution: BigInt(q.earliest_resolution),
    resolveDeadline: BigInt(q.resolve_deadline),
    restricted: q.restricted,
  });
}

/**
 * `file_dispute`: bonds the configured amount of the bond mint from
 * `disputerTokenAccount`. `evidenceHash` is what
 * `ProtocolApi.disputeEvidence` returned.
 */
export async function fileDispute(i: {
  disputer: TransactionSigner;
  resolution: Address;
  bondMint: Address;
  disputerTokenAccount: Address;
  evidenceHash: Uint8Array;
}) {
  return res.getFileDisputeInstructionAsync({
    disputer: i.disputer,
    config: await configAddress(),
    resolution: i.resolution,
    dispute: await disputeAddress(i.resolution, i.disputer.address),
    bondMint: i.bondMint,
    disputerTokenAccount: i.disputerTokenAccount,
    eventAuthority: await eventAuthority(),
    program: RESOLUTION_PROGRAM,
    evidenceHash: i.evidenceHash,
  });
}

/** `finalize`: anyone may send it once the dispute window has passed. */
export async function finalize(resolution: Address) {
  return res.getFinalizeInstruction({
    resolution,
    eventAuthority: await eventAuthority(),
    program: RESOLUTION_PROGRAM,
  });
}
