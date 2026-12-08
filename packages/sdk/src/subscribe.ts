// Subscription helper: follow a resolution record's state changes over the
// RPC websocket (accountSubscribe).
import { type Address, type AccountNotificationsApi, type Commitment, type RpcSubscriptions, getBase64Encoder } from '@solana/kit';

import { type ResolutionRecord, decodeResolutionData } from './accounts';

export type WatchOptions = {
  commitment?: Commitment;
  abortSignal?: AbortSignal;
  /** Called for every update, not only state changes. */
  everyUpdate?: boolean;
};

/**
 * Calls `onChange` with the decoded record each time its state changes
 * (Registered → OutcomePosted → Disputed → Final, or Cancelled). Resolves
 * when the signal aborts or the subscription ends.
 */
export async function watchResolution(
  subscriptions: RpcSubscriptions<AccountNotificationsApi>,
  address: Address,
  onChange: (record: ResolutionRecord, slot: bigint) => void,
  options: WatchOptions = {},
) {
  const abortSignal = options.abortSignal ?? new AbortController().signal;
  const stream = await subscriptions
    .accountNotifications(address, { commitment: options.commitment ?? 'confirmed', encoding: 'base64' })
    .subscribe({ abortSignal });
  let last: number | undefined;
  for await (const n of stream) {
    const record = decodeResolutionData(getBase64Encoder().encode(n.value.data[0]));
    if (options.everyUpdate || record.state !== last) {
      last = record.state;
      onChange(record, n.context.slot);
    }
  }
}
