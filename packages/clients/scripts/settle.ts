// Interim resolver automation for price markets, until the Phase 4.2 worker.
// Both steps are permissionless on chain; this script only saves a person
// from doing them by hand. It never touches market funds.
//
//   CLUSTER=local npm run settle -- <market address>   # one market
//   CLUSTER=local npm run settle -- --all              # every due price record
//   CLUSTER=local npm run settle -- --all --watch      # keep going every 20 s
//
// For each on-chain-verified (price) resolution record:
//   Registered, past its earliest resolution time
//       -> fetch the first Pyth update at or after that time from Hermes,
//          post it fully verified, call `resolve_with_pyth`
//   OutcomePosted, past its dispute deadline
//       -> call `finalize`
// Markets settle themselves on the first redeem or refund.
import {
  type Address,
  type Base58EncodedBytes,
  address,
  getBase58Decoder,
  getBase64Encoder,
} from '@solana/kit';

import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';
import { connect, loadKeypair, sendIxs } from './lib';
import { cluster, keypairPath, rpcUrl, wsUrl } from './network';
import { postUpdate, updateAt } from './pyth';

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function main() {
  const args = process.argv.slice(2);
  const all = args.includes('--all');
  const watch = args.includes('--watch');
  const target = args.find((a) => !a.startsWith('--'));
  if (!all && !target) throw new Error('usage: npm run settle -- <market address> | --all [--watch]');

  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const payer = await loadKeypair(keypairPath());
  const resEv = await pda.eventAuthority(pda.RESOLUTION_ID);
  console.log(`${cluster}: settling as ${payer.address}`);

  const chainNow = async () => {
    const slot = await net.rpc.getSlot().send();
    return BigInt((await net.rpc.getBlockTime(slot).send()) ?? Math.floor(Date.now() / 1000));
  };

  async function records(): Promise<{ address: Address; record: res.Resolution }[]> {
    if (target) {
      const record = await pda.marketResolution(address(target));
      const r = await res.fetchMaybeResolution(net.rpc, record);
      if (!r.exists) throw new Error(`no resolution record for market ${target}`);
      return [{ address: record, record: r.data }];
    }
    const disc = getBase58Decoder().decode(res.getResolutionDiscriminatorBytes()) as Base58EncodedBytes;
    const accounts = await net.rpc
      .getProgramAccounts(pda.RESOLUTION_ID, {
        encoding: 'base64',
        filters: [{ memcmp: { offset: 0n, bytes: disc, encoding: 'base58' } }],
      })
      .send();
    const enc = getBase64Encoder();
    return accounts.map((a) => ({ address: a.pubkey, record: res.getResolutionDecoder().decode(enc.encode(a.account.data[0])) }));
  }

  do {
    const now = await chainNow();
    for (const { address: record, record: r } of await records()) {
      const isPrice = r.price.feedId.some((b) => b !== 0);
      if (!isPrice) continue;
      try {
        if (r.state === res.ResolutionState.Registered && now >= r.earliestResolution) {
          // Hermes must also be past the time, or it has no update yet.
          if (BigInt(Math.floor(Date.now() / 1000)) <= r.earliestResolution + 5n) continue;
          const feed = Uint8Array.from(r.price.feedId);
          const update = await updateAt(feed, r.earliestResolution);
          const u = update.parsed[0];
          console.log(`${record}: Pyth ${u.price.price}e${u.price.expo} at ${u.price.publish_time} (prev ${u.metadata.prev_publish_time})`);
          const { priceUpdate, signatures } = await postUpdate(rpc, feed, update);
          console.log(`${record}: posted ${priceUpdate} (${signatures.length} transactions)`);
          const sig = await sendIxs(
            net,
            payer,
            [res.getResolveWithPythInstruction({ resolution: record, template: r.template, priceUpdate, eventAuthority: resEv, program: pda.RESOLUTION_ID })],
            'resolve_with_pyth',
          );
          console.log(`${record}: resolve_with_pyth ${sig}`);
        } else if (r.state === res.ResolutionState.OutcomePosted && now > r.disputeDeadline) {
          const sig = await sendIxs(
            net,
            payer,
            [res.getFinalizeInstruction({ resolution: record, eventAuthority: resEv, program: pda.RESOLUTION_ID })],
            'finalize',
          );
          console.log(`${record}: finalize ${sig}`);
        }
      } catch (e) {
        console.error(`${record}: ${(e as Error).message}`);
      }
    }
    if (watch) await sleep(20_000);
  } while (watch);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
