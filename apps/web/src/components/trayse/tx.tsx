'use client';

// Transaction-state stepper (D.4.6): signing → submitted → confirmed, or
// failed with "nothing moved" where that is true.
import type { Instruction } from '@solana/kit';
import { Check, Loader2, X } from 'lucide-react';
import { useCallback, useState } from 'react';

import { client } from '@/lib/client';
import { explainError } from '@/lib/chain';
import { explorerTx } from '@/lib/config';
import { cn } from '@/lib/utils';

export type TxState =
  | { step: 'idle' }
  | { step: 'signing' }
  | { step: 'confirmed'; signature: string }
  | { step: 'failed'; message: string; nothingMoved: boolean };

/** Sends instructions with the connected wallet and tracks the state. */
export function useTx() {
  const [state, setState] = useState<TxState>({ step: 'idle' });
  const send = useCallback(async (build: () => Promise<Instruction[]>, onDone?: (signature: string) => void) => {
    setState({ step: 'signing' });
    try {
      const ixs = await build();
      const result = await client.sendTransaction(ixs);
      const signature = String(result.context.signature);
      setState({ step: 'confirmed', signature });
      onDone?.(signature);
      return signature;
    } catch (e) {
      console.error(e);
      setState({ step: 'failed', ...explainError(e) });
      return null;
    }
  }, []);
  const reset = useCallback(() => setState({ step: 'idle' }), []);
  return { state, send, reset, busy: state.step === 'signing' };
}

export function TxStatus({ state }: { state: TxState }) {
  if (state.step === 'idle') return null;
  const steps = ['Sign in wallet', 'Submitted', 'Confirmed'];
  const reached = state.step === 'signing' ? 0 : state.step === 'confirmed' ? 3 : -1;
  return (
    <div className="space-y-2" aria-live="polite">
      {state.step !== 'failed' && (
        <ol className="flex items-center gap-2 text-xs">
          {steps.map((s, i) => (
            <li key={s} className="flex items-center gap-1.5">
              {i < reached ? (
                <Check className="size-3.5 text-yes-text" aria-hidden />
              ) : i === reached ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden />
              ) : (
                <span className="size-3.5 rounded-full border" aria-hidden />
              )}
              <span className={cn(i > reached && 'text-muted-foreground')}>{s}</span>
            </li>
          ))}
        </ol>
      )}
      {state.step === 'confirmed' && (
        <p className="text-xs">
          Confirmed.{' '}
          <a className="text-brand-text underline-offset-4 hover:underline" href={explorerTx(state.signature)} target="_blank" rel="noreferrer">
            View transaction
          </a>
        </p>
      )}
      {state.step === 'failed' && (
        <div role="alert" className="flex gap-2 rounded-lg border border-no/40 bg-no-soft p-3 text-sm">
          <X className="mt-0.5 size-4 shrink-0 text-no-text" aria-hidden />
          <p>{state.message}</p>
        </div>
      )}
    </div>
  );
}
