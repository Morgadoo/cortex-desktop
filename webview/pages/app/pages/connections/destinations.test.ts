/** The privacy summary names every service a web search can reach. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { connectionDestinations } from './destinations';

async function searchDestinations(engine: string): Promise<string[]> {
  const answers: Record<string, unknown> = { chat_search_settings: { engine, baseUrl: '' } };
  const invoke = async (command: string) => answers[command] ?? Promise.reject(new Error(command));
  Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, __TAURI_INTERNALS__: { invoke } } });
  const named: string[] = [];
  await Promise.allSettled(connectionDestinations((name) => void (name && named.push(name))));
  return named;
}

test('with no search service chosen, Wikipedia is named beside the search pages', async () => {
  assert.deepEqual(await searchDestinations('auto'), ['Bing / DuckDuckGo', 'Wikipedia']);
  // A chosen service falls back to the search pages only.
  assert.deepEqual(await searchDestinations('brave'), ['brave', 'Bing / DuckDuckGo']);
});
