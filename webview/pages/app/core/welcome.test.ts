import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import type { KeyCheck, ProviderView } from './generated/ipc';
import { MODEL_REFRESH_FAILED, PROVIDER_SAVE_MESSAGE, providerSaveMessage } from './provider-save';
import {
  cloudNotice,
  CONNECT_MESSAGE,
  recommendations,
  hasChatModel,
  connectService,
  INITIAL_WHERE,
  WHERE,
  finishWelcome,
  homeSuggestions,
  nextStep,
  PLACE_SUGGESTION,
  PLACES,
  previousStep,
  serviceSave,
  shouldShowWelcome,
  STEPS,
  welcomeDone,
  welcomeResume,
  workPlace,
  type Step,
} from './welcome';

const store = new Map<string, string>();

test('welcome keeps a responsive chat and speech choice and excludes impossible downloads', () => {
  const fit = { verdict: 'runs' as const, measured: false, needsGb: null, score: 75, tokensPerSecond: 20, bestQuant: null };
  const chat = { kind: 'chat', sizeMb: 900, fit };
  const speech = { ...chat, kind: 'speech' };
  const parakeet = { ...speech, id: 'parakeet-v3-int8', fit: { ...fit, score: 60 } };
  assert.deepEqual(recommendations([speech, parakeet], parakeet), [parakeet]);
  const unavailable = { ...parakeet, fit: { ...fit, verdict: 'notAvailable' as const } };
  assert.deepEqual(recommendations([speech, unavailable], unavailable), [speech]);
  assert.deepEqual(recommendations([speech, { ...chat, fit: { ...fit, verdict: 'slower', score: 90 } }, chat, { ...chat, kind: 'embedding' }]), [chat, speech]);
  assert.deepEqual(
    recommendations([
      { ...chat, fit: null },
      { ...chat, fit: { ...fit, verdict: 'notAvailable' } },
    ]),
    []
  );
  assert.equal(hasChatModel([{ vendor: 'auto' }, { vendor: 'profile' }]), false);
  assert.equal(hasChatModel([{ vendor: 'local' }]), true);
});
(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};

const provider = (over: { vendor?: string; local?: boolean; ready?: boolean; hasKey?: boolean; enabled?: boolean } = {}): ProviderView => ({
  vendor: over.vendor ?? 'openai',
  label: over.vendor ?? 'OpenAI',
  keyUrl: '',
  local: over.local ?? false,
  requiresKey: true,
  defaultBaseUrl: '',
  envKey: null,
  settings: { enabled: over.enabled ?? false, hasKey: over.hasKey ?? false, baseUrl: null, customModels: [] },
  ready: over.ready ?? false,
  checksKey: true,
  lastCall: null,
});

test('the steps come in order: place, service, profile, ready', () => {
  assert.deepEqual([...STEPS], ['place', 'service', 'profile', 'ready']);
  const walked: Step[] = [];
  for (let s: Step | null = 'place'; s; s = nextStep(s)) walked.push(s);
  assert.deepEqual(walked, [...STEPS]);
  assert.equal(nextStep('ready'), null, 'continuing from the last step finishes');
  assert.equal(previousStep('place'), null, 'nothing before the first step');
  assert.equal(previousStep('profile'), 'service');
});

test('finishing or skipping is remembered, and clears a pending resume', () => {
  store.clear();
  assert.equal(welcomeDone.get(), false);
  welcomeResume.set('ready');
  finishWelcome();
  assert.equal(welcomeDone.get(), true);
  assert.equal(welcomeResume.get(), '');
  assert.equal(store.get('cortex.welcome.done'), 'on');
});

test('the place is stored, and an unknown value reads as unset', () => {
  store.clear();
  assert.equal(workPlace.get(), '');
  workPlace.set('study');
  assert.equal(workPlace.get(), 'study');
  store.set('cortex.welcome.place', 'mars');
  assert.equal(workPlace.get(), '');
});

test('the welcome shows on a fresh profile only', () => {
  const fresh = [provider(), provider({ vendor: 'ollama', local: true })];
  assert.equal(shouldShowWelcome({ done: false, resumeAt: null, providers: fresh }), true, 'nothing set up');
  assert.equal(shouldShowWelcome({ done: false, resumeAt: null, providers: [] }), true);
  for (const p of [provider({ ready: true }), provider({ hasKey: true }), provider({ enabled: true })]) {
    assert.equal(shouldShowWelcome({ done: false, resumeAt: null, providers: [p] }), false, 'a provider is set up');
  }
  assert.equal(shouldShowWelcome({ done: true, resumeAt: null, providers: fresh }), false, 'finished or skipped');
  assert.equal(shouldShowWelcome({ done: false, resumeAt: 'ready', providers: [provider({ ready: true })] }), true, 'resumed after its own reload');
  assert.equal(shouldShowWelcome({ done: true, resumeAt: 'ready', providers: [] }), false);
});

/** A provider stub that accepts one key and records what was asked and saved. */
function stubProvider(answers: Record<string, KeyCheck>) {
  const asked: string[] = [];
  const saved: string[] = [];
  return {
    asked,
    saved,
    deps: {
      check: async (vendor: string, key: string) => {
        asked.push(`${vendor}:${key}`);
        return answers[key] ?? 'refused';
      },
      save: async (vendor: string, key: string) => void saved.push(`${vendor}:${key}`),
    },
  };
}

test('Mistral reuses one current check, keeping the endpoint and manual models', async () => {
  const p = stubProvider({ fresh: 'valid', blocked: 'unsupported', offline: 'unreachable' });
  assert.deepEqual(await connectService({ ...p.deps, current: () => false }, 'mistral', 'fresh'), { ok: false, reason: 'failed' });
  assert.deepEqual(await connectService(p.deps, 'mistral', 'blocked'), { ok: false, reason: 'private' });
  assert.deepEqual(await connectService(p.deps, 'mistral', 'offline'), { ok: false, reason: 'unreachable' });
  assert.deepEqual(p.saved, []);
  const kept = { enabled: false, hasKey: true, baseUrl: 'https://gateway.invalid/team/v1', customModels: ['manual'] };
  assert.deepEqual(serviceSave('mistral', 'fresh', kept), { vendor: 'mistral', apiKey: 'fresh', enabled: true, baseUrl: kept.baseUrl, customModels: kept.customModels, useCheckedModels: true });
  assert.deepEqual(await connectService(p.deps, 'mistral', 'fresh'), { ok: true });
  assert.deepEqual(p.saved, ['mistral:fresh']);
  assert.equal(p.asked.length, 4);
});

test('a key is checked, and saved only when the provider accepts it', async () => {
  const p = stubProvider({ 'sk-good': 'valid', 'sk-down': 'unreachable', 'sk-500': 'failed' });
  assert.deepEqual(await connectService(p.deps, 'openai', '   '), { ok: false, reason: 'empty' });
  assert.deepEqual(p.asked, [], 'no key, no request');

  assert.deepEqual(await connectService(p.deps, 'openai', 'sk-wrong'), { ok: false, reason: 'refused' });
  assert.deepEqual(await connectService(p.deps, 'openai', 'sk-down'), { ok: false, reason: 'unreachable' });
  assert.deepEqual(await connectService(p.deps, 'openai', 'sk-500'), { ok: false, reason: 'failed' });
  assert.deepEqual(p.saved, [], 'nothing saved before a valid answer');

  assert.deepEqual(await connectService(p.deps, 'openai', '  sk-good\n'), { ok: true });
  assert.deepEqual(p.saved, ['openai:sk-good'], 'saved once, trimmed');
  assert.equal(p.asked[p.asked.length - 1], 'openai:sk-good');
});

test('welcome and settings give the same recovery steps when a checked key cannot be saved', async () => {
  const p = stubProvider({ example: 'valid' });
  for (const reason of ['default-keychain-missing', 'keychain-unavailable'] as const) {
    const deps = { ...p.deps, save: () => Promise.reject(new Error(reason)) };
    assert.deepEqual(await connectService(deps, 'openai', 'example'), { ok: false, reason });
    assert.equal(CONNECT_MESSAGE[reason], providerSaveMessage(reason));
    assert.equal(providerSaveMessage(`Error: ${reason}`), CONNECT_MESSAGE[reason]);
    assert.match(CONNECT_MESSAGE[reason], /unlock.*try again/);
  }
  assert.match(providerSaveMessage('default-keychain-missing'), /create or choose a keychain, set it as the default/);
  assert.equal(providerSaveMessage('keychain-unavailable').includes('default'), false);
  assert.deepEqual(await connectService(p.deps, 'openai', 'example'), { ok: true });
  assert.deepEqual(p.saved, ['openai:example']);
});

test('endpoint failures cannot trigger keychain advice and other save failures stay private', async () => {
  const p = stubProvider({ example: 'valid' });
  const check = () => Promise.reject(new Error('default-keychain-missing'));
  assert.deepEqual(await connectService({ ...p.deps, check }, 'openai', 'example'), { ok: false, reason: 'failed' });
  assert.deepEqual(p.saved, []);
  const diagnostic = 'https://example.invalid/?key=private-detail: no result found';
  const save = () => Promise.reject(new Error(diagnostic));
  assert.deepEqual(await connectService({ ...p.deps, save }, 'openai', 'example'), { ok: false, reason: 'save-failed' });
  assert.equal(providerSaveMessage(diagnostic), 'Could not save these settings. Try again.');
});

test('provider save messages are translated in all five bundled languages', () => {
  for (const lang of ['pt', 'es', 'fr', 'de', 'ar']) {
    const strings = JSON.parse(readFileSync(join(cwd(), `src-tauri/i18n/${lang}.json`), 'utf8')) as Record<string, string>;
    for (const message of [...Object.values(PROVIDER_SAVE_MESSAGE), MODEL_REFRESH_FAILED]) {
      assert.ok(strings[message], `${lang}.json lacks ${message}`);
      assert.notEqual(strings[message], message);
    }
  }
});

test('the home screen suggests exactly four everyday tasks, the place first (R2.17)', () => {
  const none = homeSuggestions('');
  assert.equal(none.length, 4);
  assert.equal(new Set(none.map((s) => s.text)).size, 4);
  for (const place of PLACES) {
    const shown = homeSuggestions(place);
    assert.equal(shown.length, 4, place);
    assert.equal(shown[0]!.text, PLACE_SUGGESTION[place], place);
    assert.deepEqual(new Set(shown.map((s) => s.text)), new Set(none.map((s) => s.text)), place);
  }
});

test('the service step picks nothing, puts this computer first, and says where data goes', () => {
  assert.equal(INITIAL_WHERE, '');
  assert.deepEqual([...WHERE], ['local', 'cloud']);
  assert.equal(cloudNotice('Anthropic'), 'What you write, and the files you share, are sent to Anthropic.');
  assert.match(cloudNotice(null), /sent to the service you choose/);
});

test('saving a checked key keeps the address it was checked at, and the models already set', () => {
  const kept = { enabled: false, hasKey: false, baseUrl: 'http://127.0.0.1:8080/v1', customModels: ['my-model'] };
  assert.deepEqual(serviceSave('openai', 'sk-1', kept), { vendor: 'openai', enabled: true, apiKey: 'sk-1', baseUrl: 'http://127.0.0.1:8080/v1', customModels: ['my-model'] });
  // A provider with nothing set yet: its default address.
  assert.deepEqual(serviceSave('openai', 'sk-1', undefined), { vendor: 'openai', enabled: true, apiKey: 'sk-1', baseUrl: null, customModels: [] });
});
