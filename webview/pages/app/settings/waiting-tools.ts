/**
 * Tools the person approved that wait to be approved again: Cortex cannot check that they are as
 * they were approved (`script_tools/signing.rs`, `Waits`). They stay in "Your tools" and are not
 * offered to the assistant meanwhile.
 */
import { attempted, invoke } from '../core/call';
import { dateTime } from '../core/locale';
import { h } from '../ui/h';
import { modal, toast } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';

export interface WaitingTool {
  kind: 'noKey' | 'notAsApproved';
  /** Names the state shown, so that nothing else is approved. */
  seen: string;
  access: { httpHosts: string[]; readPrefixes: string[]; writePrefixes: string[]; tools: string[]; credentials: string[] };
  /** When the last of that access ends; null when some of it has no end. */
  until: string | null;
}

const WHY: Record<WaitingTool['kind'], string> = {
  noKey: 'Cortex cannot check that this tool is as you approved it: your system’s keychain does not give the key. Unlock the keychain and restart Cortex, or approve the tool again.',
  notAsApproved: 'Cortex cannot confirm that this tool is as you approved it, so it is off. Look at it, and approve it again if it is what you want.',
};

/** How long an approval lasts, where it does not last for good. */
const LASTS: Partial<typeof WHY> = { noKey: 'Without the keychain, your approval lasts until Cortex closes.' };

export const whyItWaits = (waits: WaitingTool): string => WHY[waits.kind];

const NOT_APPROVED = { what: 'The tool was not approved', next: 'It stays off until you approve it.' };

/** What the tool may still reach, each kind with its label. */
export function accessRows({ access }: WaitingTool): [string, string[]][] {
  const rows: [string, string[]][] = [
    ['Network hosts', access.httpHosts],
    ['Folders it reads', access.readPrefixes],
    ['Folders it changes', access.writePrefixes],
    ['Other tools it calls', access.tools],
    // `host=NAME`: the name of the secret, never its value.
    ['Saved secrets it uses', access.credentials],
  ];
  return rows.filter(([, items]) => items.length);
}

/** Shows the tool as it is now, and approves exactly that. */
export function reviewWaitingTool(tool: { name: string; description: string; script: string }, waits: WaitingTool, done: () => Promise<void>): Promise<void> {
  return modal((close) => {
    const approve = button({
      variant: 'primary',
      label: 'Approve',
      onClick: async () => {
        approve.disabled = true;
        try {
          await attempted(invoke('chat_approve_script_tool', { name: tool.name, seen: waits.seen }), NOT_APPROVED);
          toast('Tool approved.');
          close();
        } catch {
          // Already shown.
          approve.disabled = false;
        }
        await done();
      },
    });
    const rows = accessRows(waits);
    const lasts = LASTS[waits.kind];
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Approve this tool again?', close, { flush: true }),
      h('p', { class: 'muted' }, whyItWaits(waits)),
      h('p', { class: 'no-translate' }, h('strong', {}, tool.name), ` ${tool.description}`),
      h('h4', {}, 'What it may reach'),
      rows.length
        ? rows.map(([label, items]) => h('p', {}, h('strong', {}, label), ' ', h('span', { class: 'mono no-translate', dir: 'ltr' }, items.map((i) => i || '/').join(', '))))
        : h('p', { class: 'muted' }, 'Nothing: it only calculates.'),
      rows.length ? h('p', { class: 'hint' }, waits.until ? `All of this access ends by ${dateTime(waits.until)}.` : 'This access has no end date.') : null,
      h('h4', {}, 'Script'),
      h('pre', { class: 'step-pre no-translate', dir: 'ltr' }, tool.script),
      lasts ? h('p', { class: 'hint' }, lasts) : null,
      h('div', { class: 'dialog-actions' }, button({ variant: 'secondary', label: 'Cancel', onClick: close }), approve)
    );
  });
}
