/**
 * Settings may be moved, joined or renamed, never lost (R8.49, change `settings-in-order`):
 * `settings-2026-12-23.json` is the list as it was before the dialog was put in order. Each of
 * those settings is still there, at least as easy to reach, and found by the words that found it.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { openAt, searchSettings, SECTIONS, SETTINGS, type SettingId } from './schema';

const app = join(cwd(), 'webview', 'pages', 'app');
type Before = { id: string; level: 'basic' | 'advanced'; en: string; pt: string };
const BEFORE: Before[] = JSON.parse(readFileSync(join(app, 'settings', 'settings-2026-12-23.json'), 'utf8'));

test('every setting of before is still there, and none became harder to reach', () => {
  assert.equal(BEFORE.length, 89);
  for (const old of BEFORE) {
    const now = SETTINGS.find((s) => s.id === old.id);
    assert.ok(now, `${old.id} is gone`);
    if (old.level === 'basic') assert.equal(now.level, 'basic', `${old.id} went behind the advanced options`);
  }
});

/** Settings made from part of an old one: a word about that part finds them instead. */
const MADE_FROM: Record<string, string[]> = { 'images-and-voice': ['voice-models'] };

test('every setting of before is found by its old name and each of its old words, in English and Portuguese', () => {
  const pt: Record<string, string> = JSON.parse(readFileSync(join(cwd(), 'src-tauri', 'i18n', 'pt.json'), 'utf8'));
  const portuguese = (text: string) => pt[text] ?? null;
  const lost: string[] = [];
  for (const old of BEFORE) {
    for (const [words, translated] of [
      [old.en, () => null],
      [old.pt, portuguese],
    ] as const) {
      const [label, keywords] = words.split(' | ') as [string, string];
      for (const query of [label, ...keywords.split(' ')]) {
        const ids: string[] = [old.id, ...(MADE_FROM[old.id] ?? [])];
        if (!searchSettings(query, translated).some((s) => ids.includes(s.id))) lost.push(`${old.id} by "${query}"`);
      }
    }
  }
  assert.deepEqual(lost, []);
});

test('a link opens the section its setting is in today, whichever section it names', () => {
  for (const s of SETTINGS) if (s.section) assert.equal(openAt('updates', s.id), s.section);
  assert.equal(openAt('privacy'), 'privacy');
  assert.equal(openAt('privacy', 'show-advanced-options'), 'privacy');
  // And the links in the code name it, so nobody reads a wrong place there.
  const files = (readdirSync(app, { recursive: true } as never) as unknown as string[]).filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'));
  let links = 0;
  for (const file of files) {
    const text = readFileSync(join(app, file), 'utf8');
    for (const [, section, id] of text.matchAll(/(?:openSettings\(|section: |: \[)'([a-z]+)', (?:setting: )?'([a-z0-9-]+)'/g)) {
      if (!SECTIONS.some((s) => s.id === section)) continue;
      links++;
      const setting = SETTINGS.find((s) => s.id === (id as SettingId));
      assert.ok(setting, `${file} links to ${id}, which is not a setting`);
      assert.equal(section, setting.section, `${file} links to ${id} in ${section}`);
    }
  }
  assert.ok(links > 15, `${links} links read`);
});
