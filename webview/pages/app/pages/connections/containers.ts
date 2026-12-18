/**
 * Ligações → Apps: the Ligação "Podman / Docker" (R6.1), status only. It asks the backend to
 * detect when it is drawn (the page opening) and when the person presses Verify, never at app
 * start. It installs and starts nothing: the next step names the command for the person to run.
 */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { toast } from '../../ui/overlay';
import { button, card } from '../../ui/ui';
import { call, invoke } from '../../core/call';
import { showAdvanced } from '../../core/prefs';
import { advancedParts } from '../../core/connections';
import { engineLine, facts, NEXT_STEP, PREFERENCE, STATE } from '../../core/containers';
import type { ContainersStatus, Preference } from '../../core/generated/ipc';

function drawStatus(body: HTMLElement, s: ContainersStatus) {
  const step = NEXT_STEP[s.next];
  const state = STATE[s.state];
  const command = step.command
    ? h(
        'div',
        { class: 'containers-command' },
        h('code', {}, step.command),
        h(
          'button',
          {
            class: 'icon-btn small',
            title: 'Copy',
            on: {
              click: () => {
                void navigator.clipboard.writeText(step.command ?? '');
                toast('Copied.');
              },
            },
          },
          icon('copy', 15)
        )
      )
    : null;
  const shown = facts(s, advancedParts(showAdvanced.get()).engineFacts);
  clear(
    body,
    h('div', { class: 'containers-head' }, h('strong', {}, engineLine(s)), h('span', { class: `status-badge tone-${state.tone}` }, state.label)),
    shown.length
      ? h(
          'dl',
          { class: 'containers-facts' },
          shown.flatMap(([label, value]) => [h('dt', {}, label), h('dd', {}, value)])
        )
      : null,
    h('p', { class: 'containers-next' }, step.text),
    command
  );
}

/** The advanced choice of engine, for computers that have both. */
function preferenceField(current: Preference, onChange: (p: Preference) => void): HTMLElement {
  const select = h(
    'select',
    { class: 'input select-sm' },
    (Object.keys(PREFERENCE) as Preference[]).map((p) => h('option', { value: p, selected: p === current }, PREFERENCE[p]))
  );
  select.addEventListener('change', () => onChange(select.value as Preference));
  return h('label', { class: 'field containers-preference' }, h('span', {}, 'Container engine'), select, h('small', { class: 'field-hint' }, 'Which engine agents’ machines use when this computer has both.'));
}

export function containersCard(): HTMLElement {
  const body = h('div', { class: 'containers-status' }, h('small', { class: 'muted' }, 'Looking for Podman or Docker…'));
  const advanced = h('div', {});
  let checking = false;
  const verify = button({
    variant: 'secondary',
    size: 'sm',
    icon: 'check',
    label: 'Verify',
    onClick: () => void check(),
  });
  const drawAdvanced = (s: ContainersStatus) => {
    clear(
      advanced,
      showAdvanced.get()
        ? preferenceField(s.preference, async (preference) => {
            try {
              await call('chat_containers_set_preference', { preference });
              await check();
            } catch {
              // Already shown.
            }
          })
        : null
    );
  };
  const check = async () => {
    if (checking) return;
    checking = true;
    verify.disabled = true;
    try {
      const s = await invoke<ContainersStatus>('chat_containers_status');
      drawStatus(body, s);
      drawAdvanced(s);
    } catch (e) {
      clear(body, h('p', { class: 'error-text' }, String(e)));
    } finally {
      checking = false;
      verify.disabled = false;
    }
  };
  void check();
  return card(h('h3', {}, 'Podman / Docker'), h('p', { class: 'muted' }, 'The container engine that agents’ machines run in. It gives the assistant no tools of its own.'), body, h('div', { class: 'containers-actions' }, verify), advanced);
}
