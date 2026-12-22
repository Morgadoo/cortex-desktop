/** A failed reply's error said for the person, with the raw text kept for Details (audit C7). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { errorKind, errorText } from './error-text';

test('the audit’s full disk reads as one sentence with what to do, the path only in the raw text', () => {
  const raw = 'could not write /home/u/.config/io.github.morgadoo.cortex-desktop/chat/conversations/b8d.json.tmp: Quota do disco excedida (os error 122)';
  assert.equal(errorKind(raw), 'diskFull');
  const said = errorText(raw);
  assert.equal(said, 'The disk is full, so the chat could not be saved. Free some space, then press Continue.');
  assert.ok(!said.includes('/'));
  assert.equal(errorKind('No space left on device (os error 28)'), 'diskFull');
});

test('a provider that is busy or out of reach says to wait or check the connection', () => {
  assert.equal(errorKind('the model: HTTP 429 Too Many Requests'), 'busy');
  assert.equal(errorKind('the model: overloaded_error'), 'busy');
  assert.equal(errorKind('api.anthropic.com: error sending request: connection refused'), 'offline');
  // A provider's quota is not the disk's.
  assert.notEqual(errorKind('Quota exceeded for model gemini'), 'diskFull');
});

test('an unknown technical error gets the general sentence; a plain one is said as it is', () => {
  assert.equal(errorText('thread panicked at src/chat/x.rs:12: index out of bounds'), 'Something went wrong while answering. Press Continue to try again.');
  assert.equal(errorText('the model: {"type":"error"}'), 'Something went wrong while answering. Press Continue to try again.');
  assert.equal(errorText('Choose a model first.'), 'Choose a model first.');
  const signedOut = 'You are not signed in to Gemini CLI. Sign in to it, then send your message again.';
  assert.equal(errorText(signedOut), signedOut);
});
