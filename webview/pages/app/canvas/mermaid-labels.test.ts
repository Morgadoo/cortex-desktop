import assert from 'node:assert/strict';
import test from 'node:test';
import DOMPurify from 'dompurify';
import mermaid from 'mermaid';
import { quoteLabels } from './mermaid-labels';

// Mermaid cleans labels with a page's DOM, which Node has not; parsing is what is tested.
Object.assign(DOMPurify, { addHook: () => {}, sanitize: (text: string) => text });
const parses = async (code: string) => (await mermaid.parse(code, { suppressErrors: true })) !== false;
const chart = (line: string) => `flowchart LR\n  ${line}`;

test('a label with a matrix or nested brackets is quoted, and then the chart parses', async () => {
  const cases: [string, string][] = [
    ['A[[0,1],[2,3]] --> B', 'A["[0,1],[2,3]"] --> B'],
    ['A[m[i][j]] --> B', 'A["m[i][j]"] --> B'],
    ['A{a[0] > 1} --> B', 'A{"a[0] > 1"} --> B'],
    ['A(f(x)) --> B([run g(x)])', 'A("f(x)") --> B(["run g(x)"])'],
    ['A((n[0])) --> B{{x[1]}}', 'A(("n[0]")) --> B{{"x[1]"}}'],
    ['A[(db[0])] --> B[[m[i]]]', 'A[("db[0]")] --> B[["m[i]"]]'],
    ['A[x] & B[(a) + (b)] --> C', 'A[x] & B["(a) + (b)"] --> C'],
    ['A -->|a[0]| B:::hot', 'A -->|"a[0]"| B:::hot'],
    ['subgraph S[t[0]]\n  a[y[1]]-->b\n  end', 'subgraph S["t[0]"]\n  a["y[1]"]-->b\n  end'],
    ['A -- v[0] --> B[w[1]]', 'A -- v[0] --> B["w[1]"]'],
  ];
  for (const [broken, mended] of cases) {
    assert.equal(await parses(chart(broken)), false, `${broken} should not parse as written`);
    assert.equal(quoteLabels(chart(broken)), chart(mended));
    assert.equal(await parses(chart(mended)), true, mended);
  }
});

test('what has two readings, or no certain end, is left as it came', () => {
  for (const line of ['A[[[1,0],[0,1]]]', 'A[x[0] --> B', 'A[half [0,1)] --> B', 'A[say "a[0]"]', 'A -- a[0] --> B', 'A["f(x)"] --> B[plain]', 'style A fill:rgb(0,0,0)', 'click A call go()']) {
    assert.equal(quoteLabels(chart(line)), chart(line));
  }
});

test('only flowcharts are touched', () => {
  const sequence = 'sequenceDiagram\n  A->>B: send(m[0])';
  assert.equal(quoteLabels(sequence), sequence);
  assert.equal(quoteLabels('%% x[0]\ngraph TD\n  A[f(x)]'), '%% x[0]\ngraph TD\n  A["f(x)"]');
});
