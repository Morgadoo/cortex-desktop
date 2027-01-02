/**
 * The network part of the agent's Machine section (R6.12, decision C8): how the machine reaches
 * the network (no network, approved domains only, or open internet with advanced options), the
 * approved domains with add and remove, the presets it offers, and the domains refused
 * recently with "Allow once" and "Always allow", or all at once (change `agent-computer-ux`: a
 * routine with nobody there skips sites, which wait here), and, with advanced options, whether
 * such a routine waits for the person instead. It redraws when the machine's proxy refuses a
 * domain (`chat://machine-network`); it never polls.
 */
import type { DomainAction, DomainChange, MachineNetView, MachineNetwork, NetBlocked } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { toast } from '../ui/overlay';
import { button, chip, segmented, switchInput } from '../ui/ui';
import { call, invoke } from '../core/call';
import { showAdvanced } from '../core/prefs';
import { listen } from '../../../shared/tauri';
import { MODE_LABEL, entryErrorText, modeNote, modesOffered, presetsOffered } from './agent-machine-network-model';

/** The section for agent `id`'s machine; `refresh` asks the backend again. */
export function machineNetwork(id: string): { el: HTMLElement; refresh: () => Promise<void> } {
  const el = h('div', { class: 'agent-net' });
  let view: MachineNetView | null = null;

  const refresh = async () => {
    try {
      view = await invoke<MachineNetView>('chat_agent_machine_net', { id });
    } catch {
      view = null;
    }
    draw();
  };

  const change = async (domain: string, action: DomainAction): Promise<DomainChange | null> => {
    try {
      const done = await call<DomainChange>('chat_agent_machine_domain', { id, domain, action });
      await refresh();
      return done;
    } catch {
      return null;
    }
  };

  const setMode = (mode: MachineNetwork) => {
    void call('chat_agent_machine_network', { id, mode })
      .then(() => {
        if (view?.mode === 'none' && mode !== 'none') toast('It applies the next time the machine starts.');
        return refresh();
      })
      .catch(() => undefined);
  };

  const domainList = (domains: string[]) => (domains.length ? h('div', { class: 'agent-net-domains' }, ...domains.map((d) => chip({ icon: 'globe', label: d, onRemove: () => void change(d, 'remove') }))) : null);

  const addRow = () => {
    const input = h('input', { class: 'input input-sm', dir: 'ltr', placeholder: 'example.com or *.example.com', 'aria-label': 'Domain to approve' });
    const error = h('p', { class: 'agent-net-error', hidden: true, role: 'alert' });
    const add = async () => {
      const done = await change(input.value, 'add');
      if (done?.outcome === 'refused') {
        error.textContent = entryErrorText(done.reason);
        error.hidden = false;
      }
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void add();
    });
    return h('div', {}, h('div', { class: 'agent-net-add' }, input, button({ label: 'Add', icon: 'plus', size: 'sm', variant: 'secondary', onClick: () => void add() })), error);
  };

  const presets = (domains: string[]) => {
    const offered = presetsOffered(domains);
    if (!offered.length) return null;
    return h(
      'div',
      { class: 'agent-net-presets' },
      h('small', { class: 'muted' }, 'Suggestions:'),
      ...offered.map((p) =>
        button({
          label: p.label,
          icon: 'plus',
          size: 'sm',
          variant: 'subtle',
          onClick: async () => {
            for (const entry of p.entries) await change(entry, 'add');
          },
        })
      )
    );
  };

  const blockedList = (blocked: string[]) =>
    blocked.length
      ? h(
          'div',
          { class: 'agent-net-blocked' },
          h(
            'div',
            { class: 'agent-net-blocked-head' },
            h('strong', {}, 'Blocked recently'),
            blocked.length > 1
              ? button({
                  label: 'Always allow all',
                  size: 'sm',
                  variant: 'secondary',
                  onClick: async () => {
                    for (const host of blocked) await change(host, 'add');
                  },
                })
              : null
          ),
          ...blocked.map((host) =>
            h(
              'div',
              { class: 'agent-net-blocked-row' },
              h('span', { class: 'agent-net-host' }, host),
              button({ label: 'Allow once', size: 'sm', variant: 'subtle', onClick: () => void change(host, 'once') }),
              button({ label: 'Always allow', size: 'sm', variant: 'secondary', onClick: () => void change(host, 'add') })
            )
          )
        )
      : null;

  /** The advanced switch: a routine with nobody there waits on the card instead of skipping. */
  const waitRow = (on: boolean) =>
    h(
      'div',
      { class: 'setting-row' },
      h(
        'div',
        {},
        h('strong', {}, 'In a routine, wait for me when a site is blocked'),
        h('small', { class: 'muted' }, 'Off: the routine skips the site, goes on, and lists it in its report for you to allow. On: a routine set to pause for approval waits until you answer.')
      ),
      switchInput(
        on,
        (next) =>
          void call('chat_agent_machine_wait_for_sites', { id, on: next })
            .then(refresh)
            .catch(() => undefined)
      )
    );

  function draw() {
    if (!view) {
      clear(el);
      return;
    }
    const modes = modesOffered(view.mode, showAdvanced.get()).map((value) => ({ value, label: MODE_LABEL[value] }));
    const listed = view.mode !== 'none';
    const focused = el.querySelector('.agent-net-head .segmented')?.contains(document.activeElement);
    const group = segmented(modes, view.mode, setMode, { label: 'Network' });
    clear(
      el,
      h('div', { class: 'agent-net-head' }, h('strong', {}, 'Network'), group),
      h('p', { class: `muted agent-net-note${view.mode === 'open' ? ' warn' : ''}` }, modeNote(view.mode, view.domains.length)),
      listed && view.mode === 'approved' ? domainList(view.domains) : null,
      listed && view.mode === 'approved' ? addRow() : null,
      listed && view.mode === 'approved' ? presets(view.domains) : null,
      listed ? blockedList(view.blocked) : null,
      listed && view.allowedOnce.length ? h('small', { class: 'muted' }, `Allowed until it stops: ${view.allowedOnce.join(', ')}`) : null,
      listed && showAdvanced.get() ? waitRow(view.waitForSites) : null
    );
    if (focused) group.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  }

  // A domain refused while the page is open redraws it; the first event after the page is gone
  // ends the listener.
  let stop: (() => void) | null = null;
  void listen<NetBlocked>('chat://machine-network', (event) => {
    if (!el.isConnected) return stop?.();
    if (event.agent === id) void refresh();
  }).then((unlisten) => (stop = unlisten));

  return { el, refresh };
}
