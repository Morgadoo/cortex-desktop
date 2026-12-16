/**
 * A synthetic model answer for the streaming-render measurement (core/perf.ts,
 * docs/performance.md): deterministic Markdown of an exact length that repeats, every
 * {@link SECTION} characters, each kind of block the renderer treats differently, so a replay
 * stresses the same paths a long real answer does and two runs stream the same bytes.
 */

/** Each section holds every block kind once and is padded to this length. */
export const SECTION = 2000;

const WORDS = ['local', 'model', 'answer', 'budget', 'stream', 'render', 'frame', 'sidebar', 'project', 'library', 'canvas', 'memory', 'review', 'summary', 'travel', 'garden'];

/** Deterministic words, at least `chars` long. */
function words(seed: number, chars: number): string {
  let out = '';
  let i = seed;
  while (out.length < chars) {
    out += `${WORDS[i % WORDS.length]} `;
    i = (i * 31 + 7) % 9973;
  }
  return out;
}

/** One section: a heading, paragraphs, a list, a table, two fenced code blocks and a formula. */
function section(k: number): string {
  const blocks = [
    `## Section ${k + 1}: ${words(k, 20).trim()}\n\n`,
    `${words(k + 1, 220).trim()}, with **bold**, _emphasis_, \`inline code\` and the formula $e^{i\\pi} + ${k} = ${k - 1}$.\n\n`,
    `- ${words(k + 2, 40).trim()}\n- ${words(k + 3, 40).trim()}\n  - ${words(k + 4, 30).trim()}\n- [a link](https://example.org/${k})\n\n`,
    `| Item | Count | Note |\n|---|---:|---|\n| alpha | ${k} | ${words(k + 5, 20).trim()} |\n| beta | ${k * 2} | ${words(k + 6, 20).trim()} |\n\n`,
    `\`\`\`ts\nexport function step${k}(n: number): number {\n  return n * ${k + 1};\n}\n\`\`\`\n\n`,
    `### Notes ${k + 1}\n\n${words(k + 7, 160).trim()}.\n\n`,
    `\`\`\`python\ndef step_${k}(n):\n    return n + ${k}\n\`\`\`\n\n`,
  ];
  const body = blocks.join('');
  // The rest of the section is one closing paragraph, so the structure repeats every SECTION.
  const room = SECTION - body.length;
  if (room <= 2) return body.slice(0, SECTION);
  return `${body}${words(k + 8, room).slice(0, room - 2)}\n\n`;
}

/** Exactly `chars` characters of Markdown; the same text for the same length, every time. */
export function perfCorpus(chars: number): string {
  let out = '';
  for (let k = 0; out.length < chars; k++) out += section(k);
  return out.slice(0, Math.max(0, chars));
}

/** The corpus cut into the pieces a replay streams, one per frame. */
export function chunks(text: string, size: number): string[] {
  const step = Math.max(1, Math.floor(size));
  const out: string[] = [];
  for (let i = 0; i < text.length; i += step) out.push(text.slice(i, i + step));
  return out;
}
