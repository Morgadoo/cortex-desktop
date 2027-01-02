import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import type { Provider } from '../core/api';
import { timeLabel } from '../core/clock';

installFakeDom();
const { outageCard, providerCard, providerStatus } = await import('./providers');

const settings = { enabled: true, hasKey: true, baseUrl: null, customModels: [] };
const provider = { vendor: 'mistral', label: 'Mistral', keyUrl: '', local: false, requiresKey: true, defaultBaseUrl: '', envKey: null, settings, ready: true, checksKey: false, lastCall: null } as Provider;
const since = Date.UTC(2026, 0, 5, 17, 13);

test('Mistral discovery requires a click and an offline refresh keeps the last check visible', async () => {
  const calls: string[] = [];
  const invoke = async (name: string, args: { provider: { refreshModels: boolean; apiKey?: string } }) => {
    calls.push(name);
    assert.equal(args.provider.refreshModels, true);
    assert.equal(args.provider.apiKey, undefined);
    throw 'unreachable';
  };
  Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout } });
  const card = providerCard({ ...provider, discoveredAt: new Date(since).toISOString() });
  for (const field of byTag(card, 'input')) Object.assign(field, { value: '', checked: true });
  const refresh = byTag(card, 'button').find((b) => b.textContent === 'Refresh models')!;
  assert.deepEqual(calls, []);
  refresh.fire('click');
  await new Promise((done) => setTimeout(done, 5));
  assert.deepEqual(calls, ['chat_save_provider']);
  assert.match(card.textContent!, /Models last checked:/);
  assert.match(card.textContent!, /Could not reach the service/);
});

test('a saved key says only that the provider is on', () => {
  assert.deepEqual(providerStatus(provider), { words: 'On', tone: '', why: '' });
  assert.equal(providerStatus({ ...provider, ready: false }).words, 'Disabled');
  assert.equal(providerStatus({ ...provider, ready: false, settings: { ...settings, hasKey: false } }).words, 'Not set up');
});

test('the last real call says the rest, and since when', () => {
  const after = (ended: 'answered' | 'silent' | 'refused', why: string | null = null) => providerStatus({ ...provider, lastCall: { ended, since, why } });
  const at = timeLabel(since);
  assert.deepEqual(after('answered'), { words: `On, answered at ${at}`, tone: 'ok', why: '' });
  assert.deepEqual(after('silent'), { words: `On, no answer since ${at}`, tone: 'warn', why: '' });
  assert.deepEqual(after('refused', 'The provider account is out of credit.'), { words: `On, refusing since ${at}`, tone: 'warn', why: 'The provider account is out of credit.' });
});

test('the reason stands in the card, and Test is offered only for a provider that is on', () => {
  const why = 'The provider account is out of credit.';
  const card = providerCard({ ...provider, lastCall: { ended: 'refused', since, why } });
  assert.ok(card.textContent!.includes(why));
  const testButton = (el: HTMLElement) => byTag(el, 'button').find((b) => b.textContent === 'Test') as unknown as HTMLButtonElement;
  assert.equal(testButton(card).hidden, false);
  assert.equal(testButton(providerCard({ ...provider, ready: false })).hidden, true);
});

test('the time to keep trying is a choice, also one set by hand, and changes nothing else', async () => {
  const limits = { maxSteps: 60, maxCostCents: 0, maxMinutes: 0, onLimit: 'warn', outageMinutes: 45 };
  const saved: unknown[] = [];
  const invoke = async (name: string, args?: { settings: unknown }) => {
    // No answer, so no "Saved." toast, which needs a real page.
    if (name === 'chat_task_set_settings') return void saved.push(args!.settings);
    return { turnLimits: limits, worktrees: true };
  };
  Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout } });
  const card = await outageCard();
  const select = byTag(card, 'select')[0]! as unknown as HTMLSelectElement;
  const words = byTag(card, 'option').map((o) => o.textContent);
  assert.deepEqual(words.slice(0, 4), ['Do not keep trying', 'Keep trying for 15 minutes', 'Keep trying for 45 min', 'Keep trying for 1 hour']);
  assert.equal(select.value, '45');
  select.value = '0';
  byTag(card, 'select')[0]!.fire('change');
  await new Promise((done) => setTimeout(done, 5));
  assert.deepEqual(saved, [{ turnLimits: { ...limits, outageMinutes: 0 }, worktrees: true }]);
});

test('a model that Privado refuses says so, and not that the address or the key is wrong', async () => {
  const { state } = await import('../core/state');
  const refused = 'Not sent: Private is on and this model is not on this computer. Use the local model, or turn off Private.';
  const invoke = async (name: string) => {
    if (name === 'chat_test_model') throw refused;
    return [];
  };
  Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout } });
  state.models = [{ reference: 'mistral/m', vendor: 'mistral', id: 'm', name: 'M' }] as unknown as typeof state.models;
  const card = providerCard(provider);
  byTag(card, 'button')
    .find((b) => b.textContent === 'Test')!
    .fire('click', { preventDefault: () => undefined });
  await new Promise((done) => setTimeout(done, 5));
  assert.ok(card.textContent!.includes(refused), card.textContent!);
  assert.ok(!card.textContent!.includes('Check the server address'));
});
