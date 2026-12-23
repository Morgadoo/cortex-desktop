import assert from 'node:assert/strict';
import test from 'node:test';
import { ServerCheck, offeredName, onThisComputer, replacesServer, serverAddress } from './compatible-server';
import type { ProviderView } from './generated/ipc';

const server = 'https://models.example.org/team/v1';
const provider: ProviderView = {
  vendor: 'openai',
  label: 'OpenAI',
  local: false,
  keyUrl: '',
  envKey: null,
  checksKey: true,
  ready: false,
  requiresKey: true,
  lastCall: null,
  defaultBaseUrl: 'https://official.example.org/v1',
  settings: { baseUrl: null, customModels: [], hasKey: false, enabled: false },
};

test('only explicit HTTPS or loopback API roots can receive a new key', async () => {
  for (const raw of ['', 'bad', 'https:///bad', 'https://host@other', 'https://a:b@host', 'https://@host', 'https://host?key', 'https://host#', 'https://a\\b', 'http://example.org', 'http://127.0.0.1.example.org', 'file:///path']) {
    assert.equal(serverAddress(raw), null, raw);
  }
  for (const host of ['127.0.0.1', 'localhost', '[::1]']) assert.equal(serverAddress(`http://${host}:8080/v1`)?.hostname, host);
  let calls = 0;
  const read = async () => {
    calls++;
    return [];
  };
  const check = new ServerCheck();
  const result = await Promise.allSettled([check.list('', 'sample', read), check.list(server, '  ', read)]);
  assert.deepEqual(
    result.map((s) => s.status),
    ['rejected', 'rejected']
  );
  assert.equal(calls, 0);
});

test('the first chat uses the selected model at exactly the checked address, including its prefix', async () => {
  const check = new ServerCheck();
  await check.list(` ${server}/ `, ' sample ', async (url, key) => {
    assert.deepEqual([url, key], [server, 'sample']);
    return ['x', 'team/y'];
  });
  const saved = check.selection(provider, server, 'sample', 'team/y', false);
  assert.deepEqual(saved, { vendor: 'openai', enabled: true, baseUrl: server, apiKey: 'sample', customModels: ['team/y'] });
  assert.equal(check.selection(provider, server, 'sample', 'unknown', true), null);
  assert.equal(check.selection(provider, server, 'other', 'x', true), null);
  assert.equal(check.selection(provider, `${server}/other`, 'sample', 'x', true), null);
  const earlier = { ...provider, settings: { ...provider.settings, hasKey: true, customModels: ['existing'] } };
  assert.equal(replacesServer(earlier, server), true);
  assert.equal(check.selection(earlier, server, 'sample', 'x', false), null);
  assert.deepEqual(check.selection(earlier, server, 'sample', 'x', true)?.customModels, ['x']);
  const same = { ...earlier, settings: { ...earlier.settings, baseUrl: `${server}/` } };
  assert.deepEqual(check.selection(same, server, 'sample', 'x', false)?.customModels, ['existing', 'x']);
});

test('late, refused and empty replies cannot enable Save or reuse an earlier success', async () => {
  const check = new ServerCheck();
  const read = () => check.list(server, 'sample', async () => ['x']);
  const selected = () => check.selection(provider, server, 'sample', 'x', true);
  const old = read();
  check.reset();
  assert.equal(await old, null);
  assert.equal(selected(), null);
  for (const result of [
    async () => [],
    async () => {
      throw new Error('refused');
    },
  ]) {
    await read();
    assert.ok(selected());
    const failure = await Promise.allSettled([check.list(server, 'sample', result)]);
    assert.equal(failure[0]?.status, 'rejected');
    assert.equal(selected(), null);
  }
});

async function saveFixture() {
  const check = new ServerCheck();
  await check.list(server, 'sample', async () => ['x']);
  let seen = provider;
  const stored = { ...provider, ready: true, settings: { baseUrl: server, enabled: true, hasKey: true, customModels: ['x'] } };
  const calls: string[] = [];
  const deps = {
    current: () => true,
    readProvider: async () => seen,
    saveProvider: async () => {
      calls.push('save');
      return stored;
    },
    saved: (value: ProviderView) => {
      seen = value;
    },
    setDefaultModel: async (id: string) => {
      calls.push(id);
    },
    models: async () => {
      calls.push('reload');
      return { defaultModel: 'openai/x', models: [{ reference: 'openai/x' }] };
    },
  };
  const save = () => check.save(seen, server, check.saved ? '' : 'sample', 'x', false, deps);
  return { check, calls, deps, save, stored };
}

test('a saved key is never submitted again after model selection or reload fails', async () => {
  const { calls, deps, save, check } = await saveFixture();
  const select = deps.setDefaultModel;
  deps.setDefaultModel = async () => {
    throw new Error();
  };
  assert.equal(await save(), 'model');
  assert.equal(check.saved, true);
  deps.setDefaultModel = select;
  const reload = deps.models;
  deps.models = async () => {
    throw new Error();
  };
  assert.equal(await save(), 'model');
  deps.models = reload;
  assert.deepEqual(await save(), { models: [{ reference: 'openai/x' }], reference: 'openai/x' });
  assert.deepEqual(calls, ['save', 'openai/x', 'reload']);
});

test('a different server before saving or during reload invalidates the selection', async () => {
  const { calls, deps, save, stored } = await saveFixture();
  const read = deps.readProvider;
  deps.readProvider = async () => stored;
  assert.equal(await save(), 'changed');
  assert.deepEqual(calls, []);
  deps.readProvider = read;
  const reload = deps.models;
  deps.models = async () => {
    deps.readProvider = async () => provider;
    return reload();
  };
  assert.equal(await save(), 'changed');
});

test('leaving during save prevents model selection and a failed key save stays distinct', async () => {
  const { calls, deps, save, stored, check } = await saveFixture();
  deps.saveProvider = async () => {
    throw new Error();
  };
  assert.equal(await save(), 'storage');
  assert.equal(check.saved, false);
  deps.saveProvider = async () => {
    check.reset();
    return stored;
  };
  assert.equal(await save(), 'stale');
  assert.deepEqual(calls, []);
});

test('a server on this computer is known as one, and a model reads with its maker after it', () => {
  assert.equal(onThisComputer('http://127.0.0.1:4000/v1'), true);
  assert.equal(onThisComputer('https://localhost/v1'), true);
  assert.equal(onThisComputer('https://models.example.org/v1'), false);
  assert.equal(onThisComputer('http://models.example.org/v1'), false);
  assert.equal(offeredName('mistral/mistral-small'), 'mistral-small · Mistral');
  assert.equal(offeredName('plain-model'), 'plain-model');
  assert.equal(offeredName('odd/'), 'odd/');
});
