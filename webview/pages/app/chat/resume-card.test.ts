/** Exercise the real recovery buttons with just the DOM operations used by h and icon. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { api } from '../core/api';
import { state } from '../core/state';
import { MODELS_LOADING } from '../core/models';
import { limitCard, continueStopped, resumeCard } from './resume-card';

// What a notice asks of the page.
Object.assign(globalThis, {
  ResizeObserver: class {
    observe() {}
  },
});

class ElementStub extends EventTarget {
  disabled = false;
  textContent = '';
  classList = { add() {} };
  children: (ElementStub | string)[] = [];
  setAttribute() {}
  append(child: ElementStub | string) {
    this.children.push(child);
  }
}

test('Continue sends once on double click, recovers on rejection and leaves monthly stops blocked', async () => {
  const buttons: ElementStub[] = [];
  const createElement = (tag: string) => {
    const el = new ElementStub();
    if (tag === 'button') buttons.push(el);
    return el;
  };
  const body = new ElementStub();
  const document = { createElement, createElementNS: () => new ElementStub(), createTextNode: String, querySelector: () => null, querySelectorAll: () => [], body, documentElement: { style: { setProperty() {} } } };
  Object.assign(globalThis, { document, window: { setTimeout: () => 0 } });
  const model = state.model;
  const send = api.send;
  const requests: Parameters<typeof api.send>[0][] = [];
  try {
    state.model = 'mock/main';
    api.send = async (request) => {
      requests.push(request);
    };
    const chat = { id: 'chat', agentId: 'agent', stopKey: 'stop-1', resumeLimits: '30 steps, $1.00' };
    const card = limitCard(chat, 'cost');
    assert.ok(JSON.stringify(card).includes(chat.resumeLimits));
    assert.deepEqual(
      buttons.map((b) => b.children[b.children.length - 1]),
      ['Continue', 'Change limits']
    );
    buttons[0]?.dispatchEvent(new Event('click'));
    buttons[0]?.dispatchEvent(new Event('click'));
    assert.equal(buttons[0]?.disabled, true);
    assert.equal(buttons[0]?.textContent, 'Continuing…');
    assert.equal(requests.length, 1);
    assert.equal(requests[0]?.stopKey, chat.stopKey);
    assert.equal(requests[0]?.resume, true);
    assert.equal(requests[0]?.conversationId, chat.id);
    api.send = async () => {
      throw new Error('Rejected');
    };
    limitCard(chat, 'cost');
    buttons[2]?.dispatchEvent(new Event('click'));
    await new Promise((done) => setTimeout(done, 0));
    assert.ok(JSON.stringify(body).includes('Rejected'), 'the refusal says why');
    assert.equal(buttons[2]?.disabled, false);
    assert.equal(buttons[2]?.textContent, 'Continue');
    buttons.length = 0;
    for (const limit of ['loop', 'storage'] as const) {
      assert.ok(!JSON.stringify(limitCard(chat, limit)).includes('Turn limit reached'));
      assert.equal(buttons.length, 1, 'a loop or blocked save cannot be fixed by raising limits');
      assert.equal(buttons[0]?.children.slice(-1)[0], 'Continue');
      buttons.length = 0;
    }
    limitCard(chat, 'monthly');
    assert.deepEqual(
      buttons.map((b) => b.children[b.children.length - 1]),
      ['Open agent budget']
    );
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
    Reflect.deleteProperty(globalThis, 'window');
    api.send = send;
    state.model = model;
  }
});

test('Continue pressed before the list of models arrives waits for it and goes on with the chat’s own model', async () => {
  const buttons: ElementStub[] = [];
  const createElement = (tag: string) => {
    const el = new ElementStub();
    if (tag === 'button') buttons.push(el);
    return el;
  };
  const body = new ElementStub();
  const document = { createElement, createElementNS: () => new ElementStub(), createTextNode: String, querySelector: () => null, querySelectorAll: () => [], body, documentElement: { style: { setProperty() {} } } };
  Object.assign(globalThis, { document, window: { setTimeout: () => 0 } });
  const { model, models, modelsLoaded, defaultModel, conversations, view } = state;
  const { send, models: list } = api;
  const requests: Parameters<typeof api.send>[0][] = [];
  const settled = () => new Promise((done) => setTimeout(done, 0));
  try {
    Object.assign(state, { model: null, models: [], modelsLoaded: false, conversations: [{ id: 'chat', model: 'mock/saved' }], view: { kind: 'chat', id: 'chat' } });
    api.send = async (request) => {
      requests.push(request);
    };
    api.models = async () => {
      throw new Error('Not yet');
    };
    resumeCard('chat', 'Closed', 'Hint', 'Continue');
    buttons[0]?.dispatchEvent(new Event('click'));
    await settled();
    assert.equal(requests.length, 0);
    assert.ok(JSON.stringify(body).includes(MODELS_LOADING), 'says that the list is on its way');
    assert.deepEqual([buttons[0]?.disabled, buttons[0]?.textContent], [false, 'Continue']);
    api.models = async () => ({ models: [{ reference: 'mock/main' }, { reference: 'mock/saved' }], defaultModel: 'mock/main' }) as Awaited<ReturnType<typeof api.models>>;
    buttons[0]?.dispatchEvent(new Event('click'));
    buttons[0]?.dispatchEvent(new Event('click'));
    await settled();
    assert.deepEqual(
      requests.map((r) => [r.conversationId, r.model, r.resume]),
      [['chat', 'mock/saved', true]]
    );
    assert.equal(state.model, 'mock/saved');
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
    Reflect.deleteProperty(globalThis, 'window');
    Object.assign(api, { send, models: list });
    Object.assign(state, { model, models, modelsLoaded, defaultModel, conversations, view });
  }
});

test('activity continues only once with the selected chat’s model and current stop key', async () => {
  const original = api.conversation,
    send = api.send,
    view = state.view;
  const requests: Parameters<typeof api.send>[0][] = [];
  const button = { disabled: false } as HTMLButtonElement;
  try {
    api.conversation = async (id) => ({ id, model: 'mock/saved', stopKey: 'key', limitStop: { limit: 'cost', at: 2 } }) as Awaited<ReturnType<typeof api.conversation>>;
    api.send = async (request) => {
      requests.push(request);
    };
    await Promise.all([continueStopped('selected', button), continueStopped('selected', button)]);
    assert.equal(requests.length, 1);
    assert.equal(requests[0]?.model, 'mock/saved');
    assert.equal(requests[0]?.conversationId, 'selected');
    assert.equal(requests[0]?.stopKey, 'key');
    assert.equal(requests[0]?.resume, true);
    for (const stop of [{ running: true }, { stopKey: undefined }, { limitStop: { limit: 'monthly', at: 2 } }]) {
      button.disabled = false;
      api.conversation = async (id) => ({ id, model: 'mock/saved', stopKey: 'key', limitStop: { limit: 'cost', at: 2 }, ...stop }) as Awaited<ReturnType<typeof api.conversation>>;
      await continueStopped('selected', button);
      assert.equal(requests.length, 1);
    }
  } finally {
    api.conversation = original;
    api.send = send;
    state.view = view;
  }
});

test('a refused Continue from Activity says why and can be tried again', async () => {
  const body = new ElementStub();
  const createElement = () => new ElementStub();
  const document = { createElement, createElementNS: createElement, createTextNode: String, querySelector: () => null, querySelectorAll: () => [], body, documentElement: { style: { setProperty() {} } } };
  Object.assign(globalThis, { document, window: { setTimeout: () => 0 } });
  const original = api.conversation,
    send = api.send;
  const button = { disabled: false } as HTMLButtonElement;
  try {
    api.conversation = async (id) => ({ id, model: 'mock/saved', stopKey: 'key', limitStop: { limit: 'storage', at: 2 } }) as Awaited<ReturnType<typeof api.conversation>>;
    api.send = async () => {
      throw 'The keychain is still locked';
    };
    await continueStopped('selected', button);
    assert.ok(JSON.stringify(body).includes('still locked'), 'the refusal says why');
    assert.equal(button.disabled, false);
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
    Reflect.deleteProperty(globalThis, 'window');
    api.conversation = original;
    api.send = send;
  }
});
