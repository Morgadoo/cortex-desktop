/** Exercise the real recovery buttons with just the DOM operations used by h and icon. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { api } from '../core/api';
import { state } from '../core/state';
import { limitCard } from './resume-card';

class ElementStub extends EventTarget {
  classList = { add() {} };
  children: (ElementStub | string)[] = [];
  setAttribute() {}
  append(child: ElementStub | string) {
    this.children.push(child);
  }
}

test('Continue resumes the same conversation; monthly stops only offer budget and price links', () => {
  const buttons: ElementStub[] = [];
  const createElement = (tag: string) => {
    const el = new ElementStub();
    if (tag === 'button') buttons.push(el);
    return el;
  };
  Object.assign(globalThis, { document: { createElement, createElementNS: () => new ElementStub(), createTextNode: String } });
  const model = state.model;
  const send = api.send;
  const requests: Parameters<typeof api.send>[0][] = [];
  try {
    state.model = 'mock/main';
    api.send = async (request) => {
      requests.push(request);
    };
    const chat = { id: 'chat', agentId: 'agent', usage: { estimatedCost: 1, cost: 0, cachedTokens: 0, inputTokens: 0, outputTokens: 0, contextTokens: 0 } };
    limitCard(chat, 'cost');
    assert.deepEqual(
      buttons.map((b) => b.children[b.children.length - 1]),
      ['Continue', 'Set a price']
    );
    buttons[0]?.dispatchEvent(new Event('click'));
    assert.equal(requests[0]?.resume, true);
    assert.equal(requests[0]?.conversationId, chat.id);
    buttons.length = 0;
    limitCard(chat, 'monthly');
    assert.deepEqual(
      buttons.map((b) => b.children[b.children.length - 1]),
      ['Open agent budget', 'Set a price']
    );
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
    api.send = send;
    state.model = model;
  }
});
