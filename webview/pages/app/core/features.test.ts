/** Tools and models offered by each optional build. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { builtinModelOffered, hasFeature, toolOffered } from './features';

const g = globalThis as { cortexFeatures?: unknown };

test('a build without media-extra offers no video or animation tool', () => {
  delete g.cortexFeatures;
  assert.equal(hasFeature('media-extra'), false);
  assert.equal(toolOffered('generate_video'), false);
  assert.equal(toolOffered('make_animation'), false);
  assert.equal(toolOffered('generate_image'), true);
  g.cortexFeatures = [];
  assert.equal(toolOffered('make_animation'), false);
});

test('a build with media-extra offers them', () => {
  g.cortexFeatures = ['media-extra'];
  try {
    assert.equal(hasFeature('media-extra'), true);
    assert.equal(toolOffered('generate_video'), true);
    assert.equal(toolOffered('make_animation'), true);
  } finally {
    delete g.cortexFeatures;
  }
});

test('MiniLM is offered only by a build with local-models', () => {
  delete g.cortexFeatures;
  assert.equal(hasFeature('local-models'), false);
  assert.equal(builtinModelOffered('minilm-l6'), false);
  assert.equal(builtinModelOffered('harrier-oss-v1-0.6b'), true);
  g.cortexFeatures = ['local-models'];
  try {
    assert.equal(builtinModelOffered('minilm-l6'), true);
    assert.equal(toolOffered('generate_video'), false);
  } finally {
    delete g.cortexFeatures;
  }
});

test('only self-improvement offers proposals; creating tools stays available', () => {
  g.cortexFeatures = [];
  try {
    assert.equal(toolOffered('propose_change'), false);
    assert.equal(toolOffered('create_tool'), true);
    g.cortexFeatures = ['self-improvement'];
    assert.equal(toolOffered('propose_change'), true);
  } finally {
    delete g.cortexFeatures;
  }
});
