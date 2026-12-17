/**
 * The optional parts compiled into this build (Cargo features), as `webview.rs →
 * features_script` sets them in `window.cortexFeatures` before the page loads. The window offers
 * only what the build has: without `media-extra` there is no video generation and no animation
 * tool to show. Read from `globalThis`, so unit tests see a build with no optional features.
 */

/** The Cargo features the window cares about. */
export type Feature = 'media-extra';

/** Tools that exist only with a feature. */
const FEATURE_TOOLS: Record<string, Feature> = {
  generate_video: 'media-extra',
  make_animation: 'media-extra',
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
