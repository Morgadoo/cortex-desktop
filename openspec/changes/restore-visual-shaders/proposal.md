## Why

For R8.1b the owner partially reversed A3 (report 02 §5.3) on 19 December. Bring back voice feedback in glass and let people choose Nebula while keeping idle GPU use low.

## What Changes

- Restore the accent orb in voice mode, retaining CSS for reduced motion and unavailable WebGL.
- Offer Animated background in the existing Appearance picker so everyone can choose a background in one place. Leave animation off by default.
- Other R8.1 cuts, colour controls and speech streaming are out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui/appearance`: allow local shaders for voice and an optional backdrop.

## Impact

Shared webview, five translations and catalog extraction. No network, native API or migration.
