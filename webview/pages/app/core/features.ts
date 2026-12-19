/**
 * The optional parts compiled into this build (Cargo features), as `webview.rs →
 * features_script` sets them in `window.cortexFeatures` before the page loads. The window offers
 * only what the build has: without `media-extra` there is no video generation and no animation
 * tool to show, and without `local-models` no MiniLM embedder (candle runs only Whisper). Read
 * from `globalThis`, so unit tests see a build with no optional features.
 */

/** The Cargo features the window cares about. */
export type Feature = 'media-extra' | 'local-models' | 'self-improvement';

/** Tools that exist only with a feature. */
const FEATURE_TOOLS: Record<string, Feature> = {
  propose_change: 'self-improvement',
  generate_video: 'media-extra',
  make_animation: 'media-extra',
};

/** Built-in models that exist only with a feature: MiniLM runs on candle (R8.7). */
const FEATURE_MODELS: Record<string, Feature> = {
  'minilm-l6': 'local-models',
};

/** Whether this build has `feature`. */
export function hasFeature(feature: Feature): boolean {
  const features = (globalThis as { cortexFeatures?: unknown }).cortexFeatures;
  return Array.isArray(features) && features.includes(feature);
}

/** Whether this build has the tool `name` (a tool no feature owns is always there). */
export function toolOffered(name: string): boolean {
  const feature = FEATURE_TOOLS[name];
  return feature === undefined || hasFeature(feature);
}

/** Whether this build runs the built-in model `id` (a model no feature owns is always there). */
export function builtinModelOffered(id: string): boolean {
  const feature = FEATURE_MODELS[id];
  return feature === undefined || hasFeature(feature);
}
