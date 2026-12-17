import assert from 'node:assert/strict';
import test from 'node:test';
import { hasFeature, toolOffered } from './features';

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
