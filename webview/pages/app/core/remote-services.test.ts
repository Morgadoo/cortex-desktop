/** The privacy summary never displays URL credentials, query strings or local destinations. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { ProviderView } from './generated/ipc';
import { remoteHost, remoteProvider } from './remote-services';

test('only the destination host is displayed, including remote overrides of local providers', () => {
  const provider = { label: 'Provider', local: true, ready: true, settings: { baseUrl: 'https://example.org/path?query' } } as ProviderView;
  assert.equal(remoteProvider(provider), 'Provider · example.org');
  assert.equal(remoteHost('http://localhost:9000/path'), null);
  assert.equal(remoteHost('builtin'), null);
  provider.settings.baseUrl = null;
  assert.equal(remoteProvider(provider), null);
  provider.local = false;
  assert.equal(remoteProvider(provider), 'Provider');
  provider.ready = false;
  assert.equal(remoteProvider(provider), null);
});
