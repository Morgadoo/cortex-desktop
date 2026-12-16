import assert from 'node:assert/strict';
import test from 'node:test';
import { fromMarkdown, lossless, roundTrip, splitFrontMatter, toMarkdown } from './markdown';

/** Every construct the editor keeps as structure (design D5). */
const RICH = `# Project plan

Some **bold**, *italic*, ~~struck~~ and \`inline code\`, with a [link](https://example.com "Example") and $x^2$.

## Lists

- one
- two
  - nested
  - [x] not a task inside a bullet list

1. first
2. second

3. third, after a gap

- [ ] to do
- [x] done

> A quote
> on two lines

\`\`\`python
def hello():


    print("hi")
\`\`\`

| Name | Count |
|:-----|------:|
| Ana | **2** |
| Rui | 3 |

![A diagram](https://example.com/d.png)

---

Line one\\
line two

### Small heading

Last paragraph.
`;

test('a rich document keeps its structure through the editor', () => {
  assert.ok(lossless(RICH));
  const out = roundTrip(RICH);
  for (const line of [
    '# Project plan',
    'Some **bold**, *italic*, ~~struck~~ and `inline code`, with a [link](https://example.com "Example") and $x^2$.',
    '## Lists',
    '  - nested',
    '1. first',
    '- [ ] to do',
    '- [x] done',
    '> A quote',
    '```python',
    '    print("hi")',
    '![A diagram](https://example.com/d.png)',
    '---',
    '### Small heading',
  ]) {
    assert.ok(out.split('\n').includes(line), `missing line ${JSON.stringify(line)} in\n${out}`);
  }
  // A hard break stays a hard break.
  assert.match(out, /Line one( {2}|\\)\nline two/);
  // A blank line inside a code block is the code's, and stays.
  assert.match(out, /def hello\(\):\n\n\n {4}print/);
  // The table keeps its alignment and cells.
  assert.match(out, /\| Name +\| Count +\|/);
  assert.match(out, /\| :-+ +\| -+: +\|/);
  assert.match(out, /\| Ana +\| \*\*2\*\* +\|/);
});

test('a second round trip changes nothing', () => {
  const once = roundTrip(RICH);
  assert.equal(roundTrip(once), once);
});

test('spelling the editor normalises keeps the structure', () => {
  const cases: [string, string][] = [
    ['_x_ and __y__\n', '*x* and **y**\n'],
    ['* a\n* b\n', '- a\n- b\n'],
    ['+ a\n+ b\n', '- a\n- b\n'],
    ['Title\n=====\n\nText\n', '# Title\n\nText\n'],
    ['Sub\n---\n', '## Sub\n'],
    ['A [ref][r] link.\n\n[r]: https://example.com\n', 'A [ref](https://example.com) link.\n'],
  ];
  for (const [input, expected] of cases) {
    assert.equal(roundTrip(input), expected, input);
    assert.ok(lossless(input), input);
  }
});

test('front matter is kept byte for byte', () => {
  const deck = '---\nmarp: true\ntheme: gaia\n---\n\n# Slide one\n\n---\n\n# Slide two\n';
  assert.deepEqual(splitFrontMatter(deck).front, '---\nmarp: true\ntheme: gaia\n---\n');
  const out = roundTrip(deck);
  assert.ok(out.startsWith('---\nmarp: true\ntheme: gaia\n---\n\n# Slide one\n'), out);
  assert.ok(lossless(deck));
  // An edit to the body leaves it as it was.
  const { front, body } = splitFrontMatter(deck);
  const content = fromMarkdown(body);
  content.content?.push({ type: 'paragraph', content: [{ type: 'text', text: 'Added' }] });
  assert.ok(toMarkdown(content, front).startsWith(front));
});

test('raw HTML and comments are reported as parts the editor changes', () => {
  assert.equal(lossless('Text with <span class="x">HTML</span>.\n'), false);
  assert.equal(lossless('<div>\nblock\n</div>\n'), false);
  assert.equal(lossless('Text <!-- a comment -->\n'), false);
  // In the editor raw HTML is text, shown as written.
  assert.equal(roundTrip('a <b>y</b>\n'), 'a &lt;b&gt;y&lt;/b&gt;\n');
});

test('what the app shows as text stays text', () => {
  // Footnotes and display math are not drawn by the app's Markdown; they stay readable as written.
  for (const input of ['A claim[^1].\n\n[^1]: The source.\n', '$$\na^2\n$$\n', 'Price: 5\\*3\n']) assert.ok(lossless(input), input);
  assert.equal(roundTrip('$$\na^2\n$$\n'), '$$\na^2\n$$\n');
});

test('a loose list becomes tight without losing its items', () => {
  assert.equal(roundTrip('- a\n\n- b\n'), '- a\n- b\n');
  assert.ok(lossless('- a\n\n- b\n'));
});

test('an empty document stays empty', () => {
  assert.equal(roundTrip(''), '');
  assert.ok(lossless(''));
});
