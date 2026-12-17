## 1. Presets

- [ ] 1.1 `email-presets.ts`: `PROVIDER_BUTTONS` with Gmail, Outlook and iCloud servers and hints (design D1, D2, D4); `presetFor` matches them
- [ ] 1.2 Tests in `email-presets.test.ts`: each button's servers, ports and encryption; a saved Gmail/Outlook/iCloud account reopens on its button; Other still starts blank

## 2. Dialog

- [ ] 2.1 `email-setup.ts`: the four-button row; a button fills the fields and shows its hint; Other shows the provider list (design D3); CSS on tokens in `pages.css`
- [ ] 2.2 Strings: `node scripts/ui-strings.mjs`; translations in pt (tu), es, fr, de, ar

## 3. Checks

- [ ] 3.1 App check on a private Xvfb with a fresh HOME and a mock keyring: each button fills the fields; screenshots; no real account
- [ ] 3.2 Plan row R8.11 and `track.md`
- [ ] 3.3 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate email-presets --strict`; all pass
