## 1. Catalog

- [x] 1.1 `connector-catalog.ts`: `setup`, `auth: 'token'`, category `home` (design D2, D4)
- [x] 1.2 `connector-catalog.json`: Home Assistant, Gitea and Forgejo entries with the confirmed servers (design D1); icons
- [x] 1.3 Tests: each entry's server and sign-in; `serverFor` and `credentialsFor` fill the server settings and credentials; entries with `setup` have no `url`

## 2. Dialog

- [x] 2.1 `connections/catalog-setup.ts`: the address and token dialog; Add opens it for entries with `setup` (design D3); no new CSS, the existing dialog classes suffice
- [x] 2.2 Strings: `node scripts/ui-strings.mjs`, which now also collects the catalog's names, descriptions and category labels; translations in pt (tu), es, fr, de, ar for all of them, old and new; a test fails when one is missing

## 3. Checks

- [x] 3.1 App check on a private Xvfb with a fresh HOME and a mock keyring: each entry's dialog fills the form; connecting to a real or test server, or why not; screenshots
- [x] 3.2 Plan row R8.12 and `track.md`
- [x] 3.3 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate catalog-homeassistant-gitea --strict`; all pass
