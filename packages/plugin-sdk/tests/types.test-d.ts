import type { createPluginClient, PluginClient } from '../src/index';

type MyOperations = {
  start: { payload: { round: number }; result: { ok: boolean; value: string } };
  stop: { payload: { reason?: string }; result: void };
};

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends (<T>() => T extends B ? 1 : 2) ? true : false;
type Expect<T extends true> = T;

declare const createClient: typeof createPluginClient;

/** Never executed: this file only exists to be checked by `tsc --noEmit`. */
export async function typeChecks(): Promise<void> {
  const typed: PluginClient<MyOperations> = createClient<MyOperations>('dev.yrchat.test');
  const legacy = createClient('dev.yrchat.test');

  // A typed map call infers the result type.
  const started = await typed.invoke('start', { round: 1 });
  type StartedIsInferred = Expect<Equal<typeof started, { ok: boolean; value: string }>>;
  const startedIsInferred: StartedIsInferred = true;
  const stopped: void = await typed.invoke('stop');

  // A wrong payload is rejected.
  // @ts-expect-error - `round` must be a number.
  await typed.invoke('start', { round: 'one' });

  // An unknown operation is rejected.
  // @ts-expect-error - `restart` is not part of the operation map.
  await typed.invoke('restart');

  // The legacy explicit-type-argument call still compiles.
  const legacyResult = await legacy.invoke<{ value: string }>('start', { difficulty: 'easy' });
  const legacyValue: string = legacyResult.value;

  void [startedIsInferred, stopped, legacyValue];
}
