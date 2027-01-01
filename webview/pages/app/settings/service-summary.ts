/** Basic settings: who answers and which services can receive data. No service is contacted. */
import { api } from '../core/api';
import { invoke, reportError } from '../core/call';
import { modelName } from '../core/models';
import { AUTO_LABEL, choiceFor, profileOf } from '../core/profiles';
import { currentModel, state } from '../core/state';
import { privateAnswer } from '../chat/composer/private-answer';
import { setPrivate, UNREADABLE } from '../chat/composer/private-badge';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button, card, switchInput } from '../ui/ui';
import { audioApi } from '../voice/audio';
import type { EmbeddingSettings, MediaModels } from './models';
import { remoteHost, remoteProvider } from '../core/remote-services';
import { connectionDestinations } from '../pages/connections/destinations';
import { row } from './row';

export function modelSummary(openPrivacy: () => void) {
  // The name is known at once; which of the local models answers may take a moment to ask.
  const known = currentModel();
  const current = h('div', {}, known ? h('strong', {}, modelName(known.reference)) : 'Checking…');
  // Says whether Private is on: its bare name under an outside service read as "it stays here".
  const privacy = h('div', {});
  void api
    .modelProfiles()
    .then((view) => {
      privacy.append(button({ variant: 'link', icon: 'shield', label: view.settings.private ? 'Private is on' : 'Private is off', onClick: openPrivacy }));
      const profile = profileOf(state.model);
      const local = view.settings.private ? privateAnswer(view, state.model) : null;
      const chosen = profile ? choiceFor(view, profile) : null;
      const ref = local ? (local.kind === 'here' ? local.reference : null) : profile ? chosen?.reference : state.model;
      const model = [...state.models, ...view.localModels, ...view.cloudModels].find((m) => m.reference === ref);
      const name = ref ? modelName(ref) : (chosen?.name ?? 'Not set');
      const provider = ref === 'auto/router' ? (view.cloudModels[0]?.providerLabel ?? view.provider ?? AUTO_LABEL) : (model?.providerLabel ?? ref?.split('/')[0]);
      clear(current, h('strong', {}, name), provider ? h('div', { class: 'muted' }, provider) : null);
    })
    .catch(() => clear(current, known ? modelName(known.reference) : 'Not set'));
  return card(h('h3', {}, 'Current model'), current, privacy);
}

/** Independent reads: an unavailable settings source must not hide the rest. */
async function destinations(body: HTMLElement) {
  const items = new Map<string, Set<string>>();
  const add = (name: string | null | undefined, what: string) => {
    if (!name) return;
    const values = items.get(name) ?? new Set<string>();
    values.add(what);
    items.set(name, values);
  };
  const providers = api.providers();
  const model = async (ref: string | null | undefined, what: string) => {
    if (!ref) return;
    const vendor = ref.split('/')[0];
    const p = (await providers).find((p) => p.vendor === vendor);
    add(p ? remoteProvider(p) : vendor, what);
  };
  const updates = 'Update checks';
  const reads = await Promise.allSettled([
    providers.then((list) => {
      for (const p of list) add(remoteProvider(p), 'Messages and shared files');
    }),
    audioApi.get().then(async (v) => {
      for (const [s, ref, what] of [
        [v.settings.stt, v.providerSpeechModel, 'Microphone audio'],
        [v.settings.tts, v.providerVoiceModel, 'Text to read aloud'],
      ] as const) {
        if (s.engine === 'provider') await model(ref, what);
        else if (!['builtin', 'off', 'browser'].includes(s.engine)) add(s.baseUrl ? remoteHost(s.baseUrl) : s.engine, what);
      }
    }),
    invoke<MediaModels>('chat_media_models').then(async (m) => {
      const what = 'Prompts and reference images';
      add(remoteHost(m.imageServer), what);
      await model(m.imageModel, what);
      await model(m.videoModel, what);
    }),
    invoke<EmbeddingSettings>('chat_embedding_settings').then((s) => {
      add(remoteHost(s.baseUrl), 'Queries and document passages');
      add(remoteHost(s.rerankUrl), 'Queries and document passages');
      if (s.vectorStore === 'qdrant') add(remoteHost(s.qdrantUrl), 'Vectors and document passages');
    }),
    invoke<{ engine: string; url: string }>('chat_extraction', { change: null }).then((s) => {
      if (s.engine !== 'builtin') add(remoteHost(s.url), 'Documents to read');
    }),
    ...connectionDestinations(add),
    invoke<{ updateChecks: boolean }>('chat_diagnostics_prefs').then((p) => {
      if (p.updateChecks) add('GitHub', updates);
    }),
  ]);
  for (const t of state.scheduledTasks) add(remoteHost(t.webhook), 'Task results');
  clear(
    body,
    ...[...items]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([name, values]) => h('div', { class: 'setting-row destination' }, icon('globe', 16), h('strong', {}, name), h('div', { class: 'muted small' }, ...[...values].map((v) => h('div', {}, v))))),
    reads.some((r) => r.status === 'rejected') ? h('p', { class: 'muted' }, 'Some services could not be listed.') : null
  );
}

export function privacySummary() {
  const list = h('div', {});
  const control = h('div', { class: 'privacy-private' });
  void api
    .modelProfiles()
    .then((view) => {
      const toggle = switchInput(
        view.settings.private,
        (on) => {
          toggle.disabled = true;
          void setPrivate(on)
            .catch((e) => {
              toggle.checked = !on;
              reportError(e);
            })
            .finally(() => {
              toggle.disabled = false;
            });
        },
        'Private (on this computer)'
      );
      control.append(
        row(
          'Private (on this computer)',
          view.unreadable
            ? UNREADABLE
            : view.settings.private && view.settings.privateWebSearch
              ? 'Web search is allowed: your search words go to the search engine you chose. Nothing else leaves.'
              : 'Keep messages and files on this computer.',
          toggle
        )
      );
    })
    .catch(reportError);
  void destinations(list);
  return card(h('h3', {}, 'What leaves this computer'), control, h('small', { class: 'muted' }, 'What services can receive when used:'), list);
}
