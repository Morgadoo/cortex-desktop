# Spec Delta: artifacts/app-sandbox

## ADDED Requirements

### Requirement: An app's snapshot runs nothing and loads nothing from outside
The app protocol SHALL serve a static snapshot of an app's page at `snapshot/<id>/` under a policy that allows no script and no network (styles, images and fonts only from the app itself or inline), with every script element removed and nothing cached, and SHALL refuse its JavaScript files there. The gallery SHALL show it in a frame sandboxed without scripts.

#### Scenario: The snapshot's policy
- **WHEN** the snapshot of an app is requested
- **THEN** it is served with `script-src 'none'` and `connect-src 'none'`, `Cache-Control: no-store`, and its HTML contains no `<script>`

#### Scenario: A script file
- **WHEN** `snapshot/<id>/app.js` of a multi-file app is requested
- **THEN** the answer is "not found"
