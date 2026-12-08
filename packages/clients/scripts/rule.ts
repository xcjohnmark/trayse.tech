// Phase 3.1 operations: the arbiter rules on a filed dispute, then the bond
// is settled: to the treasury on confirm, back to the disputer on correct or
// void. Test networks only: the arbiter is the deployer key.
//
//   CLUSTER=devnet npm run rule -- <market or resolution> <disputer> confirm
//   CLUSTER=devnet npm run rule -- <market or resolution> <disputer> correct <outcome index>
//   CLUSTER=devnet npm run rule -- <market or resolution> <disputer> void <reason code>
//
// The ruling's reasons are hashed on chain: pass them as REASONS="..."
// (default: a fixed test string naming the ruling). If the record has
// already been ruled on, only the bond settlement runs. Settle each
// disputer's bond by running it again with their address; pass "-" as the
// disputer for an arbiter review (open_review) with no bond to settle.
import { createHash } from 'node:crypto';

import { address } from '@solana/kit';
import { findAssociatedTokenPda, TOKEN_PROGRAM_ADDRESS } from '@solana-program/token';

import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';
import { connect, loadKeypair, sendIxs } from './lib';
import { cluster, keypairPath, rpcUrl, wsUrl } from './network';

const sha256 = (s: string) => new Uint8Array(createHash('sha256').update(s).digest());

async function main() {
  const [recordArg, disputerArg, kind, value] = process.argv.slice(2);
  if (!recordArg || !disputerArg || !['confirm', 'correct', 'void'].includes(kind ?? '') || (kind !== 'confirm' && value === undefined)) {
    throw new Error('usage: npm run rule -- <market or resolution> <disputer or -> confirm | correct <outcome index> | void <reason code>');
  }
  const disputer = disputerArg === '-' ? null : address(disputerArg);
  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  // A Trayse market address or the resolution record itself.
  const given = address(recordArg);
  const direct = await res.fetchMaybeResolution(net.rpc, given).catch(() => null);
  const record = direct?.exists ? given : await pda.marketResolution(given);
  const arbiter = await loadKeypair(keypairPath());
  const ev = await pda.eventAuthority(pda.RESOLUTION_ID);
  const r = await res.fetchResolution(net.rpc, record);
  const config = await res.fetchProtocolConfig(net.rpc, await pda.resolutionConfig());
  console.log(`${cluster}: arbiter ${arbiter.address}; record state ${r.data.state}`);

  if (r.data.state === res.ResolutionState.Disputed) {
    // A ruling is final, so a malformed value must stop here rather than
    // encode as 0. Outcome indexes are 0-based, as stored on the record.
    const whole = (s: string | undefined, below: number, what: string) => {
      if (!s || !/^\d+$/.test(s) || Number(s) >= below) throw new Error(`${what} must be a whole number below ${below}, got "${s ?? ''}"`);
      return Number(s);
    };
    if (kind === 'correct') {
      const index = whole(value, r.data.outcomeCount, 'outcome index (0-based)');
      if (!r.data.postedVoid && index === r.data.postedOutcome) throw new Error(`outcome ${index} is the posted outcome: use confirm`);
      console.log(`correcting to outcome index ${index} (posted: ${r.data.postedVoid ? 'void' : r.data.postedOutcome})`);
    }
    const ruling =
      kind === 'confirm'
        ? res.rulingArg('Confirm')
        : kind === 'correct'
          ? res.rulingArg('Correct', { index: whole(value, r.data.outcomeCount, 'outcome index') })
          : res.rulingArg('Void', { reason: whole(value, 256, 'void reason code') });
    const reasons = process.env.REASONS ?? `trayse.rule:${record}:${kind}:${value ?? ''}`;
    const sig = await sendIxs(
      net,
      arbiter,
      [
        await res.getRuleDisputeInstructionAsync({
          arbiter,
          resolution: record,
          template: r.data.template,
          eventAuthority: ev,
          program: pda.RESOLUTION_ID,
          ruling,
          reasonsHash: sha256(reasons),
        }),
      ],
      'rule_dispute',
    );
    console.log(`rule_dispute ${kind}: ${sig}`);
  }

  if (!disputer) {
    const after = await res.fetchResolution(net.rpc, record);
    console.log(`no bond to settle; record state ${after.data.state}, outcome ${after.data.outcome}, void ${after.data.void}`);
    return;
  }
  const [disputerTokenAccount] = await findAssociatedTokenPda({ owner: disputer, mint: config.data.bondMint, tokenProgram: TOKEN_PROGRAM_ADDRESS });
  const sig = await sendIxs(
    net,
    arbiter,
    [
      await res.getSettleBondInstructionAsync({
        resolution: record,
        dispute: await pda.dispute(record, disputer),
        bondMint: config.data.bondMint,
        disputerTokenAccount,
        treasury: config.data.treasury,
        eventAuthority: ev,
        program: pda.RESOLUTION_ID,
      }),
    ],
    'settle_bond',
  );
  console.log(`settle_bond: ${sig}`);
  const after = await res.fetchResolution(net.rpc, record);
  console.log(`record state ${after.data.state}, outcome ${after.data.outcome}, void ${after.data.void}`);
}

main().catch((e) => {
  console.error(e instanceof Error ? e.message : e);
  process.exit(1);
});
