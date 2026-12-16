/**
 * The built-in templates (R4.7): each writes the Markdown its type needs, with the headings the
 * spec names, and the deck is a Marp deck of five slides.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { fromTemplate, TEMPLATES } from './templates';

test('the four templates, in the menu order', () => {
  assert.deepEqual(
    TEMPLATES.map((t) => [t.id, t.type, t.label]),
    [
      ['report', 'document', 'Report'],
      ['letter', 'document', 'Letter'],
      ['meeting', 'document', 'Meeting notes'],
      ['deck', 'slides', 'Simple presentation'],
    ]
  );
});

test('the report has its sections, a table and lists', () => {
  const { artifactType, title, content } = fromTemplate('report');
  assert.equal(artifactType, 'document');
  assert.equal(title, 'Report');
  const headings = content.split('\n').filter((l) => l.startsWith('## '));
  assert.deepEqual(headings, ['## Summary', '## Background', '## Findings', '## Recommendations', '## Next steps']);
  assert.match(content, /^# Report\n/);
  assert.match(content, /\| Finding \| Detail \|\n\| --- \| --- \|/);
  assert.match(content, /\n1\. Who does what, and by when\n2\. /);
});

test('the letter and the meeting notes', () => {
  const letter = fromTemplate('letter').content;
  assert.match(letter, /^Your name\\\nYour address\n\nDate\n\n/);
  assert.match(letter, /\*\*Subject:\*\* What this letter is about/);
  assert.match(letter, /Kind regards,\n\nYour name$/);
  const meeting = fromTemplate('meeting');
  assert.equal(meeting.title, 'Meeting notes');
  assert.deepEqual(
    meeting.content.split('\n').filter((l) => l.startsWith('## ')),
    ['## Agenda', '## Notes', '## Decisions', '## Action items']
  );
  assert.match(meeting.content, /\| Action \| Owner \| Due \|/);
});

test('the deck is Marp with five slides', () => {
  const { artifactType, title, content } = fromTemplate('deck');
  assert.equal(artifactType, 'slides');
  assert.equal(title, 'Simple presentation');
  assert.match(content, /^---\nmarp: true\npaginate: true\n---\n\n# Presentation title\n/);
  // Four breaks between five slides, after the front matter.
  const body = content.slice(content.indexOf('---\n\n') + 5);
  assert.equal(body.split('\n\n---\n\n').length, 5);
});
