import assert from 'node:assert/strict';
import test from 'node:test';
import type { ModelView } from './generated/ipc';
import { modelGroups, modelOptions, nameOf, readableName, versionOf } from './model-list';

const LABELS: Record<string, string> = { openai: 'OpenAI', anthropic: 'Anthropic', mistral: 'Mistral', profile: 'Profiles' };

/** A model as the listing gives it; `name` defaults to the id, as for a gateway's own ids. */
function model(reference: string, name?: string): ModelView {
  const [vendor = '', ...rest] = reference.split('/');
  const id = rest.join('/');
  return { reference, vendor, providerLabel: LABELS[vendor] ?? vendor, id, name: name ?? id, reasoning: false, tools: true, contextWindow: null };
}

/** The list as text: `Group: title [primary id] (versions…)`, `+` when open. */
function shape(models: ModelView[], active: string | null = null, query = ''): string[] {
  return modelGroups(models, active, query).flatMap((g) => g.rows.map((r) => `${g.label}: ${r.title} [${r.primary.id}]${r.versions.length ? ` ${r.open ? '+' : ''}(${r.versions.map((v) => v.id).join(', ')})` : ''}`));
}

test('dated suffixes and -latest are versions; version numbers are not', () => {
  assert.deepEqual(versionOf('gpt-4.1-2025-04-14'), { base: 'gpt-4.1', stamp: '20250414' });
  assert.deepEqual(versionOf('claude-sonnet-4-20250514'), { base: 'claude-sonnet-4', stamp: '20250514' });
  assert.deepEqual(versionOf('mistral-large-2512'), { base: 'mistral-large', stamp: '20251200' });
  assert.deepEqual(versionOf('mistral-large-latest'), { base: 'mistral-large', stamp: 'latest' });
  assert.deepEqual(versionOf('anthropic/claude-3-5-haiku-20241022'), { base: 'anthropic/claude-3-5-haiku', stamp: '20241022' });
  for (const id of ['claude-sonnet-4-5', 'mistral-large-4-0-8', 'qwen3-8b', 'deepseek-v4-1-flash-1017', 'model-2048', 'gpt-4o-2024-0806', 'latest', 'qwen3:latest']) {
    assert.deepEqual(versionOf(id), { base: id, stamp: null }, id);
  }
});

test('readable names: the catalogue name without its suffix, else built from the id', () => {
  assert.equal(readableName(model('openai/claude-sonnet-5-5')), 'Claude Sonnet 5.5');
  assert.equal(readableName(model('openai/claude-haiku-5-5')), 'Claude Haiku 5.5');
  assert.equal(readableName(model('openai/gpt-5-mini')), 'GPT-5 mini');
  assert.equal(readableName(model('openai/gpt-4o-mini-2024-07-18')), 'GPT-4o mini');
  assert.equal(readableName(model('openai/gpt-5.5')), 'GPT-5.5');
  assert.equal(readableName(model('openai/o3')), 'o3');
  assert.equal(readableName(model('openai/claude-3-5-sonnet-20241022')), 'Claude 3.5 Sonnet');
  assert.equal(readableName(model('ollama/qwen3-235b-a22b')), 'Qwen3 235B A22B');
  assert.equal(readableName(model('ollama/llama-3-1-70b')), 'Llama 3.1 70B');
  assert.equal(readableName(model('ollama/qwen3:8b')), 'Qwen3 8B');
  assert.equal(readableName(model('openrouter/deepseek/deepseek-v4')), 'DeepSeek V4');
  assert.equal(readableName(model('anthropic/claude-haiku-4-5', 'Claude Haiku 4.5 (latest)')), 'Claude Haiku 4.5');
  assert.equal(readableName(model('openai/gpt-4o-2024-08-06', 'GPT-4o (2024-08-06)')), 'GPT-4o');
  assert.equal(readableName(model('openai/gpt-5-mini', 'GPT-5 Mini')), 'GPT-5 Mini');
});

test('a model is named as a person knows it, also one that is no longer listed', () => {
  const list = [model('openai/lab/gpt-5-mini'), model('openai/gpt-5.5', 'GPT-5.5')];
  assert.equal(nameOf('openai/lab/gpt-5-mini', list), 'GPT-5 mini');
  assert.equal(nameOf('openai/gpt-5.5', list), 'GPT-5.5');
  assert.equal(nameOf('openai/lab/claude-haiku-5-5', list), 'Claude Haiku 5.5');
  assert.equal(nameOf('openai/gpt-5-mini', []), 'GPT-5 mini');
  // As a reply records it, without the service's name.
  assert.equal(nameOf('lab/claude-haiku-5-5', list), 'Claude Haiku 5.5');
});

test('the full list has the whole id of a name made from its last part', () => {
  const rows = modelGroups([model('openai/lab/gpt-5-mini'), model('openai/home/gpt-5-mini'), model('openai/gpt-5-nano'), model('openrouter/openai/gpt-5', 'GPT-5')], null, '').flatMap((g) => g.rows);
  assert.deepEqual(
    new Map(rows.map((r) => [r.primary.reference, [r.title, r.id]])),
    new Map([
      ['openai/lab/gpt-5-mini', ['GPT-5 mini', 'lab/gpt-5-mini']],
      ['openai/home/gpt-5-mini', ['GPT-5 mini', 'home/gpt-5-mini']],
      ['openai/gpt-5-nano', ['GPT-5 nano', undefined]],
      ['openrouter/openai/gpt-5', ['GPT-5', undefined]],
    ])
  );
});

test('a model listed twice through the same provider is one row; through two providers, two', () => {
  const list = [model('openai/gpt-4.1', 'GPT-4.1'), model('openai/gpt-4.1', 'GPT-4.1'), model('anthropic/claude-sonnet-5-5'), model('openai/claude-sonnet-5-5')];
  assert.deepEqual(shape(list), ['OpenAI: Claude Sonnet 5.5 [claude-sonnet-5-5]', 'OpenAI: GPT-4.1 [gpt-4.1]', 'Anthropic: Claude Sonnet 5.5 [claude-sonnet-5-5]']);
});

test('dated versions fold under the base model, newest first', () => {
  const list = [
    model('openai/gpt-4o-2024-08-06', 'GPT-4o (2024-08-06)'),
    model('openai/gpt-4o', 'GPT-4o'),
    model('openai/gpt-4o-2024-11-20', 'GPT-4o (2024-11-20)'),
    model('anthropic/claude-haiku-4-5-20251001', 'Claude Haiku 4.5'),
    model('anthropic/claude-haiku-4-5', 'Claude Haiku 4.5 (latest)'),
    model('anthropic/claude-sonnet-4-5'),
    model('anthropic/claude-sonnet-5-5'),
    model('mistral/mistral-large-2512', 'Mistral Large 3'),
    model('mistral/mistral-large-latest', 'Mistral Large (latest)'),
    model('mistral/mistral-large-4', 'Mistral Large 4'),
    model('mistral/mistral-large-4-0-8', 'Mistral Large 4.0.8'),
    model('mistral/codestral-2508', 'Codestral 25.08'),
    model('mistral/codestral-2412'),
  ];
  assert.deepEqual(shape(list), [
    'OpenAI: GPT-4o [gpt-4o] (gpt-4o-2024-11-20, gpt-4o-2024-08-06)',
    'Anthropic: Claude Haiku 4.5 [claude-haiku-4-5] (claude-haiku-4-5-20251001)',
    'Anthropic: Claude Sonnet 4.5 [claude-sonnet-4-5]',
    'Anthropic: Claude Sonnet 5.5 [claude-sonnet-5-5]',
    'Mistral: Codestral 25.08 [codestral-2508] (codestral-2412)',
    'Mistral: Mistral Large [mistral-large-latest] (mistral-large-2512)',
    'Mistral: Mistral Large 4 [mistral-large-4]',
    'Mistral: Mistral Large 4.0.8 [mistral-large-4-0-8]',
  ]);
});

test('the model in use comes first, and an older version in use opens its row', () => {
  const list = [
    model('openai/gpt-4o', 'GPT-4o'),
    model('openai/gpt-4o-2024-08-06', 'GPT-4o (2024-08-06)'),
    model('openai/gpt-5', 'GPT-5'),
    model('anthropic/claude-sonnet-5-5'),
    model('mistral/mistral-small-2603', 'Mistral Small 4'),
    model('mistral/mistral-small-latest', 'Mistral Small (latest)'),
    model('mistral/codestral-2508', 'Codestral 25.08'),
  ];
  assert.deepEqual(shape(list, 'mistral/mistral-small-latest').slice(0, 2), ['Mistral: Mistral Small [mistral-small-latest] (mistral-small-2603)', 'Mistral: Codestral 25.08 [codestral-2508]']);
  assert.deepEqual(shape(list, 'openai/gpt-5').slice(0, 2), ['OpenAI: GPT-5 [gpt-5]', 'OpenAI: GPT-4o [gpt-4o] (gpt-4o-2024-08-06)']);
  assert.equal(shape(list, 'openai/gpt-4o-2024-08-06')[0], 'OpenAI: GPT-4o [gpt-4o] +(gpt-4o-2024-08-06)');
});

test('search matches names, every version id and the provider; a version-only match opens the row', () => {
  const list = [model('openai/gpt-4o', 'GPT-4o'), model('openai/gpt-4o-2024-08-06', 'GPT-4o (2024-08-06)'), model('openai/gpt-5', 'GPT-5'), model('anthropic/claude-sonnet-5-5')];
  assert.deepEqual(shape(list, null, '2024-08'), ['OpenAI: GPT-4o [gpt-4o] +(gpt-4o-2024-08-06)']);
  assert.deepEqual(shape(list, null, 'sonnet 5.5'), ['Anthropic: Claude Sonnet 5.5 [claude-sonnet-5-5]']);
  assert.deepEqual(shape(list, null, 'ANTHROPIC'), ['Anthropic: Claude Sonnet 5.5 [claude-sonnet-5-5]']);
  assert.deepEqual(shape(list, null, 'gpt-4o'), ['OpenAI: GPT-4o [gpt-4o] (gpt-4o-2024-08-06)']);
  assert.deepEqual(shape(list, null, 'nothing like it'), []);
});

test('the profiles are left out of the full list', () => {
  assert.deepEqual(shape([model('profile/balanced', 'Balanced'), model('openai/gpt-5', 'GPT-5')]), ['OpenAI: GPT-5 [gpt-5]']);
});

test('the models a person set up come first, on the version set up, and are not listed twice', () => {
  const list = [model('openai/gpt-4o', 'GPT-4o'), model('openai/gpt-4o-2024-11-20', 'GPT-4o (2024-11-20)'), model('openai/o3'), model('openai/my-model'), model('anthropic/claude-haiku-4-5')];
  const yours = new Set(['openai/my-model', 'openai/gpt-4o-2024-11-20', 'openai/not-offered']);
  const groups = modelGroups(list, 'anthropic/claude-haiku-4-5', '', yours);
  assert.deepEqual(
    groups.map((g) => [g.label, ...g.rows.map((r) => [r.primary.id, ...r.versions.map((v) => v.id)].join(' > '))]),
    [
      ['Your models', 'gpt-4o-2024-11-20 > gpt-4o', 'my-model'],
      ['Anthropic', 'claude-haiku-4-5'],
      ['OpenAI', 'o3'],
    ]
  );
  assert.deepEqual(
    modelGroups(list, null, 'o3', yours).map((g) => g.label),
    ['OpenAI'],
    'a search with none of them has no group for them'
  );
});

test('no two lines of a model list are alike, and every version can be chosen', () => {
  const m = (id: string, extra: Partial<ModelView> = {}) => ({ reference: `openai/${id}`, id, name: 'GPT-4o', vendor: 'openai', providerLabel: 'OpenAI', ...extra }) as ModelView;
  const models = [m('gpt-4o'), m('gpt-4o-latest'), m('gpt-4o-2024-08-06'), m('gpt-4o-2024-11-20'), m('o3', { name: 'o3' }), m('lab/gpt-4o'), m('codestral-2508', { name: 'Codestral' })];
  const options = modelOptions(models, 'openai/gpt-4o-2024-08-06');
  assert.deepEqual(
    options.map((o) => o.label),
    [
      'OpenAI · GPT-4o · gpt-4o',
      'OpenAI · GPT-4o (latest)',
      'OpenAI · GPT-4o (2024-08-06)',
      'OpenAI · GPT-4o (2024-11-20)',
      'OpenAI · o3',
      'OpenAI · GPT-4o · lab/gpt-4o',
      // One version only: its date would say nothing.
      'OpenAI · Codestral',
    ]
  );
  assert.deepEqual(
    options.map((o) => o.value),
    models.map((x) => x.reference)
  );
  assert.deepEqual(
    options.filter((o) => o.selected).map((o) => o.value),
    ['openai/gpt-4o-2024-08-06']
  );
});
