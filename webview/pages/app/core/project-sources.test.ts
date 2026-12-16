/**
 * A project's sources (R4.6): typed links, labels, no repeats, and that the Files tab is the
 * project-files module's (R4.1 design D4: a package fills its tab in its own module).
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { newSource, parseLink, sourceLabel, withSource } from './project-sources';

test('a typed address becomes an http or https link, and nothing else does', () => {
  assert.equal(parseLink('https://dre.pt/x'), 'https://dre.pt/x');
  assert.equal(parseLink('  dre.pt/legislacao '), 'https://dre.pt/legislacao');
  assert.equal(parseLink('http://localhost:8080'), 'http://localhost:8080/');
  for (const bad of ['', 'javascript:alert(1)', 'file:///etc/passwd', 'not an address', 'word', 'ftp://x.pt']) {
    assert.equal(parseLink(bad), null, bad);
  }
});

test('a source is called by its name, a library by its own name, else its target', () => {
  const libraries = [{ id: 'lib1', name: 'Leis' }];
  assert.equal(sourceLabel(newSource('link', 'https://eur-lex.europa.eu/', 'EUR-Lex'), libraries), 'EUR-Lex');
  assert.equal(sourceLabel(newSource('library', 'lib1'), libraries), 'Leis');
  assert.equal(sourceLabel(newSource('library', 'gone'), libraries), 'gone');
  assert.equal(sourceLabel(newSource('folder', '/home/ana/act'), libraries), '/home/ana/act');
});

test('the same source is not added twice', () => {
  const one = [newSource('link', 'https://dre.pt/')];
  assert.equal(withSource(one, newSource('link', 'https://dre.pt/')), null);
  assert.equal(withSource(one, newSource('folder', '/x'))?.length, 2);
});

test('the Files tab comes from the project-files module', () => {
  const home = readFileSync(join(cwd(), 'webview/pages/app/pages/project-home.ts'), 'utf8');
  assert.match(home, /import \{[^}]*filesPanel[^}]*\} from '\.\/project-files'/);
  assert.match(home, /files: filesPanel/);
});
