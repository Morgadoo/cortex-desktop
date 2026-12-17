/**
 * "Este computador consegue correr" (report 05 §6.2, roadmap R5.3): at the top of Built-in
 * models, what each profile can run here, where the models run and what was detected, with the
 * short startup test; and the advanced setting that chooses the device by hand. The words come
 * from `core/this-computer.ts`; the backend detects and judges.
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { button, card } from '../ui/ui';
import { call, invoke, shown } from '../core/call';
import type { ThisComputer } from '../core/generated/ipc';
import { PROFILE_LABEL } from '../core/profiles';
import { cardParts, deviceInUse, deviceName, deviceOptions, howChosen, memoryLine, processorParts, testLines, VERDICT, verdictNote } from '../core/this-computer';

const TONE_ICON = { ok: 'check', slow: 'check', maybe: 'check', no: 'close' } as const;

/** Pieces side by side, each its own text so each is translated whole. */
const parts = (items: string[]) =>
  h(
    'span',
    { class: 'tc-parts' },
    items.map((p) => h('span', {}, p))
  );

function draw(body: HTMLElement, view: ThisComputer, rerun: () => void, running: boolean) {
  const device = deviceInUse(view);
  const hw = view.hardware;
  clear(
    body,
    h(
      'div',
      { class: 'tc-profiles' },
      view.profiles.map((p) => {
        const v = VERDICT[p.verdict];
        return h(
          'div',
          { class: `tc-profile tc-${v.tone}`, dataset: { profile: p.profile } },
          h('strong', {}, PROFILE_LABEL[p.profile]),
          h('span', { class: 'tc-verdict' }, icon(TONE_ICON[v.tone], 14), h('span', {}, v.label)),
          h('small', { class: 'muted' }, verdictNote(p))
        );
      })
    ),
    h('p', { class: 'tc-where' }, h('span', {}, 'Where it runs:'), ' ', h('strong', {}, device ? deviceName(device) : 'Not detected'), ' ', h('span', { class: 'muted' }, howChosen(view))),
    h(
      'div',
      { class: 'tc-test' },
      h(
        'div',
        {},
        testLines(view).map((l) => h('small', { class: 'muted' }, l))
      ),
      button({ variant: 'secondary', label: running ? 'Testing…' : view.test ? 'Run the test again' : 'Run the short test', disabled: running || !view.canTest, onClick: rerun })
    ),
    h(
      'details',
      { class: 'tc-detected' },
      h('summary', {}, 'What was detected'),
      h(
        'dl',
        {},
        h('dt', {}, 'Memory'),
        h('dd', {}, memoryLine(hw)),
        h('dt', {}, 'Graphics cards'),
        hw.gpus.length ? cardParts(hw).map((c) => h('dd', {}, parts(c))) : h('dd', {}, 'None detected'),
        h('dt', {}, 'Processor'),
        h('dd', {}, parts(processorParts(hw)))
      )
    )
  );
}

/** The screen: drawn at once with a placeholder, filled when detection answers. */
export async function thisComputerCard(): Promise<HTMLElement> {
  const body = h('div', { class: 'this-computer' }, h('small', { class: 'muted' }, 'Looking at this computer…'));
  let view: ThisComputer | null = null;
  const rerun = async () => {
    if (!view) return;
    draw(body, view, rerun, true);
    try {
      view = (await call<ThisComputer | null>('chat_device_test', { onlyIfNeverRun: false })) ?? view;
      toast('The test is done.');
    } catch {
      // Already shown.
    }
    draw(body, view, rerun, false);
  };
  void invoke<ThisComputer>('chat_this_computer').then(
    (v) => {
      view = v;
      draw(body, v, rerun, false);
    },
    (e) => clear(body, h('p', { class: 'error-text' }, String(e)))
  );
  return card(h('h3', {}, 'This computer can run'), body);
}

/** Advanced: the device for the built-in models, "Automatic" by default. */
export async function localDeviceCard(): Promise<HTMLElement> {
  const view = await invoke<ThisComputer>('chat_this_computer');
  const select = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Device for local models' },
    deviceOptions(view).map((o) => h('option', { value: o.value, selected: (view.manual ?? '') === o.value }, o.label))
  );
  select.addEventListener('change', () => {
    void call<ThisComputer>('chat_set_local_device', { id: select.value || null }).then(() => toast('Saved. The next built-in model starts there.'), shown);
  });
  return card(
    h('h3', {}, 'Device for local models'),
    h('p', { class: 'muted' }, 'Where the built-in models run. Automatic takes a graphics card when there is one, integrated graphics only when the short test shows they are faster, and the processor otherwise.'),
    select
  );
}
