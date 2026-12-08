// Operator actions named in the incident runbooks (docs/security/runbooks.md).
// Test networks only: there, the deployer key is governance, arbiter and the
// Markets admin. Every role is checked by the programs, not by this script.
//
//   CLUSTER=devnet npm run ops -- status [resolver key ...]
//   CLUSTER=devnet npm run ops -- pause | unpause                       (Markets admin)
//   CLUSTER=devnet npm run ops -- add-resolver <key>                    (governance)
//   CLUSTER=devnet npm run ops -- remove-resolver <key>                 (governance)
//   CLUSTER=devnet npm run ops -- open-review <market or resolution>    (arbiter)
//   CLUSTER=devnet npm run ops -- posted-by <resolver key>              (read only: its records not yet final)
//   CLUSTER=devnet npm run ops -- set-registrar <key>                   (governance; other settings unchanged)
import { address, type Address, type Base58EncodedBytes, getBase58Decoder, getBase64Encoder } from '@solana/kit';

import * as mkt from '../src/generated/markets';
import * as res from '../src/generated/resolution';
import * as pda from '../src/pdas';
import { connect, loadKeypair, sendIxs } from './lib';
import { cluster, keypairPath, rpcUrl, wsUrl } from './network';

const USAGE =
  'usage: npm run ops -- status [resolver key ...] | pause | unpause | add-resolver <key> | remove-resolver <key> | open-review <market or resolution> | posted-by <resolver key> | set-registrar <key>';

async function main() {
  const [cmd, arg, ...rest] = process.argv.slice(2);
  const rpc = rpcUrl();
  const net = connect(rpc, wsUrl(rpc));
  const signer = await loadKeypair(keypairPath());
  const resolutionEvents = await pda.eventAuthority(pda.RESOLUTION_ID);
  const marketsEvents = await pda.eventAuthority(pda.MARKETS_ID);
  const need = (what: string) => {
    if (!arg) throw new Error(`${cmd} needs ${what}\n${USAGE}`);
    return address(arg);
  };
  const resolverStatus = async (key: Address) => {
    const r = await res.fetchMaybeResolver(net.rpc, await pda.resolver(key));
    return r.exists ? res.ResolverStatus[r.data.status] : 'not registered';
  };

  switch (cmd) {
    case 'status': {
      const app = await mkt.fetchAppConfig(net.rpc, await pda.appConfig());
      const cfg = await res.fetchProtocolConfig(net.rpc, await pda.resolutionConfig());
      console.log(`${cluster}: markets paused ${app.data.paused}; governance ${cfg.data.governance}; arbiter ${cfg.data.arbiter}; registrar ${cfg.data.registrar}; admin ${app.data.admin}; window ${cfg.data.defaultDisputeWindow}s; ruling period ${cfg.data.maxRulingPeriod}s; bond ${cfg.data.disputeBondAmount}; integrator registration open ${cfg.data.integratorRegistrationOpen}`);
      for (const k of [arg, ...rest].filter((k): k is string => !!k)) console.log(`resolver ${k}: ${await resolverStatus(address(k))}`);
      return;
    }
    case 'pause':
    case 'unpause': {
      const ix = await mkt.getSetPauseInstructionAsync({ admin: signer, eventAuthority: marketsEvents, program: pda.MARKETS_ID, paused: cmd === 'pause' });
      await sendIxs(net, signer, [ix], `set_pause ${cmd === 'pause'}`);
      const app = await mkt.fetchAppConfig(net.rpc, await pda.appConfig());
      console.log(`markets paused ${app.data.paused}`);
      return;
    }
    case 'add-resolver': {
      const key = need('the resolver key');
      const ix = await res.getAddResolverInstructionAsync({
        governance: signer,
        payer: signer,
        eventAuthority: resolutionEvents,
        program: pda.RESOLUTION_ID,
        resolverAuthority: key,
      });
      await sendIxs(net, signer, [ix], 'add_resolver');
      console.log(`resolver ${key}: ${await resolverStatus(key)}`);
      return;
    }
    case 'remove-resolver': {
      const key = need('the resolver key');
      const ix = await res.getRemoveResolverInstructionAsync({
        governance: signer,
        resolver: await pda.resolver(key),
        eventAuthority: resolutionEvents,
        program: pda.RESOLUTION_ID,
      });
      await sendIxs(net, signer, [ix], 'remove_resolver');
      console.log(`resolver ${key}: ${await resolverStatus(key)}`);
      return;
    }
    case 'open-review': {
      // A Trayse market address or the resolution record itself.
      const given = need('a market or resolution address');
      const direct = await res.fetchMaybeResolution(net.rpc, given).catch(() => null);
      const record = direct?.exists ? given : await pda.marketResolution(given);
      const ix = await res.getOpenReviewInstructionAsync({ arbiter: signer, resolution: record, eventAuthority: resolutionEvents, program: pda.RESOLUTION_ID });
      await sendIxs(net, signer, [ix], 'open_review');
      const after = await res.fetchResolution(net.rpc, record);
      console.log(`record ${record}: state ${res.ResolutionState[after.data.state]}`);
      return;
    }
    case 'posted-by': {
      // Every record this key posted that is not final yet: the ones an
      // arbiter review can still correct (inside their dispute window).
      const key = need('the resolver key');
      const disc = getBase58Decoder().decode(res.getResolutionDiscriminatorBytes()) as Base58EncodedBytes;
      const accounts = await net.rpc
        .getProgramAccounts(pda.RESOLUTION_ID, { encoding: 'base64', filters: [{ memcmp: { offset: 0n, bytes: disc, encoding: 'base58' } }] })
        .send();
      const enc = getBase64Encoder();
      const now = BigInt(Math.floor(Date.now() / 1000));
      let n = 0;
      for (const a of accounts) {
        const r = res.getResolutionDecoder().decode(enc.encode(a.account.data[0]));
        if (r.postedBy !== key || r.state === res.ResolutionState.Final || r.state === res.ResolutionState.Cancelled) continue;
        n += 1;
        const window = r.state === res.ResolutionState.OutcomePosted ? (now <= r.disputeDeadline ? 'window open' : 'window closed') : '';
        console.log(`${a.pubkey}: ${res.ResolutionState[r.state]} ${window}`.trim());
      }
      console.log(`${n} of ${accounts.length} records posted by ${key} are not final`);
      return;
    }
    case 'set-registrar': {
      const key = need('the new registrar key');
      const cfg = (await res.fetchProtocolConfig(net.rpc, await pda.resolutionConfig())).data;
      const ix = await res.getSetConfigInstructionAsync({
        governance: signer,
        treasury: cfg.treasury,
        eventAuthority: resolutionEvents,
        program: pda.RESOLUTION_ID,
        params: {
          governance: cfg.governance,
          registrar: key,
          arbiter: cfg.arbiter,
          defaultDisputeWindow: cfg.defaultDisputeWindow,
          maxRulingPeriod: cfg.maxRulingPeriod,
          disputeBondAmount: cfg.disputeBondAmount,
          integratorRegistrationOpen: cfg.integratorRegistrationOpen,
        },
      });
      await sendIxs(net, signer, [ix], 'set_config');
      console.log(`registrar ${(await res.fetchProtocolConfig(net.rpc, await pda.resolutionConfig())).data.registrar}`);
      return;
    }
    default:
      throw new Error(USAGE);
  }
}

main().catch((e) => {
  console.error(e instanceof Error ? e.message : e);
  process.exit(1);
});
