/**
 * The activity log in everyday words: one line per message the person sent, routine that ran,
 * request made outside a turn or service used. The engine gives the lines as data
 * (`chat/storage/audit/lines.rs`); the sentences are written here so they translate. Names of
 * chats, routines, files, sites and search words are the user's or the model's text.
 */
import { invoke } from '../core/call';
import { api } from '../core/api';
import type { Provider } from '../core/api';
import type { ActivityLine } from '../core/generated/ipc';
import { isThisComputer, loggedRecipient } from '../core/remote-services';
import { gapSentence } from '../core/record';
import { dateTime } from '../core/locale';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';

/** What a request made outside a message was for. */
const REQUESTS: Record<string, string> = {
  turn: 'The app made a request for a chat',
  title: 'A title was asked for a chat',
  follow_ups: 'Questions to continue a chat were asked for',
  reflection: 'The app looked back at an answer to learn from it',
  summary: 'A chat was summarised for its project',
  typing: 'A suggestion was asked for while you typed',
  translation: 'A text was translated',
  rewrite: 'A text was rewritten',
  search_answer: 'An answer was written from search results',
  setup: 'An agent or routine was drafted',
  translate_app: 'The app’s own words were translated',
  recording: 'A recording was summarised',
  other_app: 'Another app asked a model through Cortex',
};

const SERVICES: Record<string, string> = {
  web_search: 'The web was searched',
  speech_synthesis: 'Text was turned into speech',
  transcription: 'Speech was turned into text',
  voice_list: 'The list of voices was asked for',
  image_generation: 'A picture was made',
  image_server: 'A picture service was checked',
  video_evidence: 'A video was looked at',
  video_generation: 'A video was made',
  video_download: 'A video was downloaded',
  embedding: 'Documents were prepared for search',
  rerank: 'Search results were put in order',
  vector_store: 'Documents were copied to a search service',
  vector_search: 'A search service was asked about your documents',
  vector_probe: 'A search service was checked',
};

function title(line: ActivityLine): string | HTMLElement {
  if (line.kind === 'gap') return 'Some activity was not recorded';
  if (line.kind === 'routine') return `Routine “${line.routine ?? ''}” ran`;
  if (line.kind === 'service') return SERVICES[line.about ?? ''] ?? 'A service was used';
  if (line.kind === 'request') return REQUESTS[line.about ?? ''] ?? 'The app made a request on its own. What it was for was not recorded';
  return line.temporary ? 'You sent a message in a temporary chat' : 'You sent a message';
}

/** Who got the line's requests, and what kind of data they held. */
function recipients(line: ActivityLine, providers: Provider[]): string[] {
  if (line.kind === 'service') {
    const host = line.pages[0] ?? '';
    // A person does not know these addresses; the full list, with advanced options, has them.
    if (isThisComputer(host)) return [line.refused ? 'Nothing was sent to the server on this computer: Private is on, or the address is not valid.' : 'Sent to a server on this computer.'];
    return [line.refused ? `Nothing was sent to ${host}: Private is on, or the address is not valid.` : `Sent to ${host}.`];
  }
  if (!line.to.length) {
    return line.kind === 'message' && !line.searches.length && !line.pages.length && !line.connections.length ? ['Nothing was sent to another computer: the model is on this one.'] : [];
  }
  return line.to.map((to) => {
    if (isThisComputer(to.host)) {
      if (line.kind === 'routine') return 'Sent to a server on this computer: the routine’s instructions and what was said in it.';
      if (line.kind === 'request') return 'Sent to a server on this computer: the text for this request.';
      return 'Sent to a server on this computer: your message and what was said before it in the chat.';
    }
    const name = loggedRecipient(to, providers);
    if (name === null) return 'Sent to a compatible service. Its address was not recorded.';
    if (line.kind === 'routine') return `Sent to ${name}: the routine’s instructions and what was said in it.`;
    if (line.kind === 'request') return `Sent to ${name}: the text for this request.`;
    return `Sent to ${name}: your message and what was said before it in the chat.`;
  });
}

function searched(search: ActivityLine['searches'][number], temporary: boolean): string[] {
  const services = search.services.join(', ');
  // SearXNG run here: the address says nothing to a person.
  if (search.services.length && search.services.every(isThisComputer)) {
    const facts: string[] = [];
    if (search.words !== null) facts.push(`A server on this computer searched for “${search.words}”.`);
    else facts.push('Searched with a server on this computer.', temporary ? 'The words of a temporary chat are not kept.' : 'The words are not shown for this entry.');
    return facts;
  }
  if (search.words !== null) return [services ? `Searched ${services} for “${search.words}”.` : `Searched the web for “${search.words}”.`];
  return [services ? `Searched ${services}.` : 'Searched the web.', temporary ? 'The words of a temporary chat are not kept.' : 'The words are not shown for this entry.'];
}

/** Every sentence of a line, after its title. */
export function lineFacts(line: ActivityLine, providers: Provider[]): string[] {
  if (line.kind === 'gap') return [gapSentence(line.since, line.until ?? line.at, line.missed)];
  const facts = recipients(line, providers);
  if (line.files.length) facts.push(`Files sent: ${line.files.join(', ')}`);
  if (line.filesUnrecorded) facts.push('Whether files went with it was not recorded.');
  if (line.images) facts.push(plural(line.images, { one: '{0} picture sent.', other: '{0} pictures sent.' }));
  for (const search of line.searches) facts.push(...searched(search, line.temporary));
  if (line.kind !== 'service' && line.pages.length) facts.push(`Pages asked from: ${line.pages.join(', ')}`);
  for (const name of line.connections) facts.push(`Used ${name}. What it sent is not recorded here.`);
  return facts;
}

function lineRow(line: ActivityLine, providers: Provider[]): HTMLElement {
  const glyph = line.kind === 'gap' ? 'shield' : line.kind === 'routine' ? 'workflow' : line.to.length || line.searches.length || line.kind === 'service' ? 'globe' : 'monitor';
  return h(
    'div',
    { class: 'activity-row activity-line' },
    h('span', { class: 'activity-icon' }, icon(glyph, 15)),
    h(
      'div',
      { class: 'grow activity-main' },
      h('div', { class: 'activity-head' }, h('strong', {}, title(line))),
      ...lineFacts(line, providers).map((fact) => h('div', { class: 'small activity-what-plain' }, fact)),
      h('div', { class: 'muted small activity-meta' }, h('span', {}, dateTime(line.at)), line.chat ? h('span', { class: 'no-translate' }, line.chat) : null)
    )
  );
}

/** The list of lines, newest first, with the way to older ones. */
export function activityLines(): { list: HTMLElement; more: HTMLButtonElement; reload: () => void } {
  const list = h('div', { class: 'activity-list' });
  let shownLines = 0;
  const load = async () => {
    try {
      const [lines, providers] = await Promise.all([invoke<ActivityLine[]>('chat_audit_lines', { skip: shownLines }), api.providers()]);
      if (!shownLines && !lines.length) list.append(h('p', { class: 'muted' }, 'Nothing has been sent or done yet.'));
      list.append(...lines.map((line) => lineRow(line, providers)));
      shownLines += lines.length;
      more.hidden = lines.length < 100;
    } catch (e) {
      clear(list, h('p', { class: 'error-text' }, String(e)));
    }
  };
  const more = button({ variant: 'secondary', label: 'Show more', onClick: () => void load() });
  more.hidden = true;
  void load();
  const reload = () => {
    clear(list);
    shownLines = 0;
    void load();
  };
  return { list, more, reload };
}
