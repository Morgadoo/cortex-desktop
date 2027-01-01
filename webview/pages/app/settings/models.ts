import { clear, h } from '../ui/h';
import { forSpecialists } from './specialists';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { button, card, switchInput } from '../ui/ui';
import { call, invoke, reported, shown } from '../core/call';
import { reloadModels } from '../core/models';
import { keyLeft } from '../core/provider-save';
import { row } from './row';
import { builtinModelOffered, hasFeature } from '../core/features';
import { plural } from '../core/plural';
import { showAdvanced } from '../core/prefs';
import { state, subscribe } from '../core/state';
import { agentCatalog, type Acp } from '../pages/code-agents';
import { agentProviders } from './agent-providers';

/** A document reader's own name, put into sentences as it is. */
const engineName = (engine: string) => (engine === 'tika' ? 'Tika' : 'Docling');

export interface EmbeddingSettings {
  enabled: boolean;
  baseUrl: string;
  model: string;
  hasKey: boolean;
  rerankUrl: string;
  rerankModel: string;
  hasRerankKey: boolean;
  vectorStore: string;
  qdrantUrl: string;
  hasQdrantKey: boolean;
  skipSureRerank: boolean;
}

/** What a Qdrant at an address would receive (`chat_vector_store_preview`). */
interface StorePreview {
  local: boolean;
  private: boolean;
  libraries: number;
  passages: number;
  kept: number;
}

/** An address as the backend keeps it: trimmed, without a trailing slash. */
const normalUrl = (url: string) => url.trim().replace(/\/+$/, '');

/** The host of `url`, or the address itself when it does not parse. */
function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * Asks once before libraries are copied to a Qdrant that is not on this computer, saying what goes
 * there. True when the switch may be saved: the address is local, unchanged, or the person agreed.
 */
async function confirmRemoteStore(before: EmbeddingSettings, store: string, url: string): Promise<boolean> {
  if (store !== 'qdrant' || !url || (before.vectorStore === 'qdrant' && normalUrl(before.qdrantUrl) === url)) return true;
  const p = await invoke<StorePreview>('chat_vector_store_preview', { url });
  if (p.local) return true;
  const body = [
    plural(p.libraries, { one: 'Cortex will copy {0} library to {1}.', other: 'Cortex will copy {0} libraries to {1}.' }, hostOf(url)),
    plural(p.passages, { one: 'That is {0} passage, with its text and its vector.', other: 'That is {0} passages, each with its text and its vector.' }),
    "It is a copy on someone else's server: whoever runs it can read it, and vectors can be turned back into text.",
  ];
  if (p.kept) body.push(plural(p.kept, { one: '{0} confidential library stays on this computer.', other: '{0} confidential libraries stay on this computer.' }));
  if (p.private) body.push('Private is on: nothing is sent while it stays on.');
  return confirmDialog('Copy your libraries to this server?', body, 'Copy to this server', false);
}

/** Semantic search for libraries: an OpenAI-compatible embedding model, fused with keyword search. */
export async function embeddingCard(): Promise<HTMLElement> {
  let current = await invoke<EmbeddingSettings>('chat_embedding_settings');
  // MiniLM runs on candle, which only a build with `local-models` has for it (R8.7).
  const PRESETS = (
    [
      ['Built-in (Harrier, multilingual)', 'builtin', 'harrier-oss-v1-0.6b'],
      ['Built-in (MiniLM)', 'builtin', 'minilm-l6'],
      ['Ollama (this computer)', 'http://localhost:11434/v1', 'nomic-embed-text'],
      ['LM Studio (this computer)', 'http://localhost:1234/v1', 'text-embedding-nomic-embed-text-v1.5'],
      ['OpenAI', 'https://api.openai.com/v1', 'text-embedding-3-small'],
      ['Mistral', 'https://api.mistral.ai/v1', 'mistral-embed'],
    ] as [string, string, string][]
  ).filter(([, url, m]) => url !== 'builtin' || builtinModelOffered(m));
  const baseUrl = h('input', { class: 'input', dir: 'ltr', value: current.baseUrl, placeholder: 'http://localhost:11434/v1, or builtin' });
  const model = h('input', { class: 'input', value: current.model, placeholder: 'nomic-embed-text' });
  const key = h('input', { class: 'input', type: 'password', placeholder: current.hasKey ? 'Saved in the keychain' : 'Not needed for local servers' });
  const presets = h(
    'div',
    { class: 'preset-row' },
    PRESETS.map(([label, url, m]) =>
      h(
        'button',
        {
          class: 'chip-btn',
          on: {
            click: () => {
              baseUrl.value = url;
              model.value = m;
            },
          },
        },
        label
      )
    )
  );
  // Reranking: a model that orders the found passages by how well they answer the question.
  const rerankUrl = h('input', { class: 'input', dir: 'ltr', value: current.rerankUrl ?? '', placeholder: 'Off. For example http://localhost:8080/v1' });
  const rerankModel = h('input', { class: 'input', value: current.rerankModel ?? '', placeholder: 'bge-reranker-v2-m3' });
  const rerankKey = h('input', { class: 'input', type: 'password', placeholder: current.hasRerankKey ? 'Saved in the keychain' : 'Not needed for local servers' });
  const RERANKERS: [string, string, string][] = [
    ['Built-in (Qwen3 Reranker)', 'builtin', 'qwen3-reranker-0.6b'],
    ['llama.cpp (this computer)', 'http://localhost:8080/v1', 'bge-reranker-v2-m3'],
    ['Jina', 'https://api.jina.ai/v1', 'jina-reranker-v2-base-multilingual'],
    ['Cohere', 'https://api.cohere.com/v2', 'rerank-v3.5'],
    ['Off', '', ''],
  ];
  const rerankPresets = h(
    'div',
    { class: 'preset-row' },
    RERANKERS.map(([label, url, m]) =>
      h(
        'button',
        {
          class: 'chip-btn',
          on: {
            click: () => {
              rerankUrl.value = url;
              rerankModel.value = m;
            },
          },
        },
        label
      )
    )
  );
  // Where vectors are searched: here, or a Qdrant server.
  const store = h('select', { class: 'input' }, h('option', { value: 'local' }, 'This computer (no setup)'), h('option', { value: 'qdrant' }, 'Qdrant'));
  store.value = current.vectorStore === 'qdrant' ? 'qdrant' : 'local';
  const qdrantUrl = h('input', { class: 'input', dir: 'ltr', value: current.qdrantUrl ?? '', placeholder: 'http://localhost:6333' });
  const qdrantKey = h('input', { class: 'input', type: 'password', placeholder: current.hasQdrantKey ? 'Saved in the keychain' : 'Only for Qdrant Cloud or a server with a key' });
  const qdrantStatus = h('small', { class: 'muted' });
  // Privado keeps a Qdrant elsewhere from being used: said under its address.
  const privadoNote = h('p', { class: 'muted', hidden: true }, 'Private is on: nothing is sent to this server, and libraries are searched on this computer.');
  const showPrivado = async () => {
    const url = normalUrl(qdrantUrl.value);
    const p = store.value === 'qdrant' && url ? await invoke<StorePreview>('chat_vector_store_preview', { url }).catch(() => null) : null;
    privadoNote.hidden = !p || p.local || !p.private;
  };
  const checkQdrant = h('button', { class: 'btn btn-secondary' }, 'Check server');
  const qdrantFields = h(
    'div',
    { class: 'qdrant-fields' },
    h('label', { class: 'field-label' }, 'Qdrant server'),
    qdrantUrl,
    h('label', { class: 'field-label' }, 'Qdrant API key'),
    qdrantKey,
    privadoNote,
    h('div', { class: 'card-actions' }, qdrantStatus, checkQdrant)
  );
  const showStore = () => {
    qdrantFields.hidden = store.value !== 'qdrant';
    void showPrivado();
  };
  store.addEventListener('change', showStore);
  qdrantUrl.addEventListener('change', () => void showPrivado());
  showStore();
  let enabled = current.enabled;
  let skipSureRerank = current.skipSureRerank;
  const status = h('small', { class: 'muted' });
  const save = h('button', { class: 'btn btn-primary' }, 'Save');
  const indexNow = h('button', { class: 'btn btn-secondary' }, 'Embed documents now');
  /** Saves the card; false when the person declined copying the libraries to a server elsewhere. */
  const persist = async (): Promise<boolean> => {
    if (!(await confirmRemoteStore(current, store.value, normalUrl(qdrantUrl.value)))) {
      store.value = current.vectorStore === 'qdrant' ? 'qdrant' : 'local';
      qdrantUrl.value = current.qdrantUrl ?? '';
      showStore();
      return false;
    }
    const had = current;
    current = await invoke<EmbeddingSettings>('chat_save_embedding_settings', {
      settings: {
        enabled,
        baseUrl: baseUrl.value,
        model: model.value,
        hasKey: current.hasKey,
        rerankUrl: rerankUrl.value,
        rerankModel: rerankModel.value,
        hasRerankKey: current.hasRerankKey,
        vectorStore: store.value,
        qdrantUrl: qdrantUrl.value,
        hasQdrantKey: current.hasQdrantKey,
        skipSureRerank,
      },
      key: key.value.trim() || null,
      clearKey: false,
      rerankKey: rerankKey.value.trim() || null,
      qdrantKey: qdrantKey.value.trim() || null,
    });
    key.value = '';
    rerankKey.value = '';
    qdrantKey.value = '';
    qdrantKey.placeholder = current.hasQdrantKey ? 'Saved in the keychain' : 'Only for Qdrant Cloud or a server with a key';
    rerankKey.placeholder = current.hasRerankKey ? 'Saved in the keychain' : 'Not needed for local servers';
    key.placeholder = current.hasKey ? 'Saved in the keychain' : 'Not needed for local servers';
    void showPrivado();
    const keyless = keyLeft(had.hasKey, current.hasKey) ?? keyLeft(had.hasRerankKey, current.hasRerankKey) ?? keyLeft(had.hasQdrantKey, current.hasQdrantKey);
    if (keyless) toast(keyless);
    return true;
  };
  save.addEventListener('click', async () => {
    try {
      if (await reported(persist())) toast('Saved.');
    } catch {
      // Already shown.
    }
  });
  checkQdrant.addEventListener('click', async () => {
    qdrantStatus.textContent = 'Checking…';
    try {
      if (!(await persist())) return void (qdrantStatus.textContent = '');
      qdrantStatus.textContent = `Connected: ${await invoke<string>('chat_check_vector_store')}.`;
    } catch (e) {
      qdrantStatus.textContent = String(e);
    }
  });
  indexNow.addEventListener('click', async () => {
    indexNow.setAttribute('disabled', '');
    status.textContent = 'Preparing the library documents…';
    try {
      if (!(await persist())) return void (status.textContent = '');
      const n = await invoke<number>('chat_index_libraries');
      status.textContent = n ? `Embedded ${n} passages. Library searches now match by meaning too.` : 'Every document is already embedded.';
    } catch (e) {
      status.textContent = String(e);
    } finally {
      indexNow.removeAttribute('disabled');
    }
  });
  return card(
    h('h3', {}, 'Search by meaning'),
    h(
      'p',
      { class: 'muted' },
      'Library searches always match words. With a model made for it (an embedding model) they also match meaning ("cancel the contract" finds the termination clause), and both rankings are merged. Use the built-in model (download it under Models on this computer) or any OpenAI-compatible embeddings server, including Ollama on this computer.'
    ),
    row(
      'Search by meaning too',
      'Documents are prepared once and kept with the library.',
      switchInput(enabled, (v) => {
        enabled = v;
      })
    ),
    presets,
    h('label', { class: 'field-label' }, 'Server base URL'),
    baseUrl,
    h('label', { class: 'field-label' }, 'Model for searching by meaning'),
    model,
    h('label', { class: 'field-label' }, 'API key'),
    key,
    h('h4', { class: 'subhead' }, 'Vector store'),
    h(
      'p',
      { class: 'muted' },
      "Where passage vectors are searched. This computer needs nothing more. Qdrant suits very large libraries: Cortex copies to it the text and the vector of every passage. A Qdrant on another computer or in Qdrant Cloud keeps that copy on someone else's server; confidential libraries never go there, and with Private on nothing is sent. Vectors stay cached here either way, so switching never embeds again."
    ),
    store,
    qdrantFields,
    h('h4', { class: 'subhead' }, 'Sort results by relevance (optional)'),
    h(
      'p',
      { class: 'muted' },
      'A second model (a reranker) reads the question beside each passage found and puts the ones that answer it first. Any server with the Cohere or Jina rerank API works (llama.cpp, vLLM, Infinity, TEI, Jina, Cohere); it works with or without search by meaning.'
    ),
    rerankPresets,
    h('label', { class: 'field-label' }, 'Address of the server that sorts'),
    rerankUrl,
    h('label', { class: 'field-label' }, 'Model for sorting results'),
    rerankModel,
    h('label', { class: 'field-label' }, 'API key for sorting'),
    rerankKey,
    showAdvanced.get()
      ? forSpecialists(false, (inside) =>
          inside.append(
            row(
              'Skip this sorting when the search is sure',
              'When the first result is far ahead of the second, the order stands and the answer comes sooner. In the search self-test nothing was lost, and a third of the sorting time was saved.',
              switchInput(skipSureRerank, (v) => {
                skipSureRerank = v;
              })
            )
          )
        ).el
      : null,
    status,
    h('div', { class: 'card-actions' }, indexNow, save)
  );
}

export interface MediaModels {
  savedImageModel: string | null;
  imageModel: string | null;
  /** What is in use; `saved…` is only what the person chose. */
  speechModel: string | null;
  voiceModel: string | null;
  savedSpeechModel: string | null;
  savedVoiceModel: string | null;
  voiceVendors: string[];
  imageVendors: string[];
  speechVendors: string[];
  imageServer?: string | null;
  videoModel?: string | null;
  videoVendors?: string[];
}

/** ACP agents (Agent Client Protocol): coding agents that answer as models, with their own tools. Drawn on the Code home (`chat/code-home.ts`); Settings links there. */
export async function acpCard(): Promise<HTMLElement> {
  let all = await invoke<Acp[]>('chat_acp_agents', { agents: null }).catch(() => [] as Acp[]);
  const list = h('div', { class: 'hook-list' });
  // The Code home stays mounted while Settings is open. Keep the form and its drafts
  // in place when the user changes Show advanced options.
  const providers = h('div');
  let access: ReturnType<typeof agentProviders> | null = null;
  let models = state.models;
  const syncAccess = () => {
    const advanced = showAdvanced.get();
    const changed = models !== state.models;
    models = state.models;
    if (advanced === Boolean(access)) {
      if (changed) void access?.refresh();
      return;
    }
    access = advanced ? agentProviders() : null;
    clear(providers, access?.el);
  };
  syncAccess();
  const stop = subscribe((topics) => {
    if (!providers.isConnected) return void stop();
    if (topics.all) syncAccess();
  });
  const own = () => all.filter((a) => !a.detected);
  const save = async (next: Acp[]) => {
    try {
      all = await call<Acp[]>('chat_acp_agents', { agents: next });
      render();
      await reported(reloadModels());
    } catch {
      // Already shown.
    }
  };
  const render = () =>
    clear(
      list,
      all.length
        ? all.map((a) =>
            h(
              'div',
              { class: 'hook-row' },
              h('div', { class: 'hook-text' }, h('strong', {}, a.name), h('code', {}, [a.command, ...a.args].join(' '))),
              own().some((o) => o.id === a.id)
                ? h('button', { class: 'icon-btn small', title: 'Remove', on: { click: () => void save(own().filter((o) => o.id !== a.id)) } }, icon('trash', 15))
                : h('small', { class: 'muted' }, 'found on this computer')
            )
          )
        : h('p', { class: 'muted small' }, 'None found. Install claude-agent-acp, codex-acp or the Gemini CLI, or add an agent below.')
    );
  render();
  const name = h('input', { class: 'input', placeholder: 'Name, e.g. Goose' });
  const command = h('input', { class: 'input mono', placeholder: 'Command, e.g. goose acp' });
  const add = button({
    variant: 'secondary',
    icon: 'plus',
    label: 'Add',
    onClick: () => {
      const parts = command.value.trim().split(/\s+/).filter(Boolean);
      if (!name.value.trim() || !parts.length) return toast('Give the agent a name and its command.', 'error');
      const id =
        name.value
          .trim()
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, '-')
          .replace(/^-|-$/g, '') || 'agent';
      void save([...own().filter((o) => o.id !== id), { id, name: name.value.trim(), command: parts[0]!, args: parts.slice(1) }]);
      name.value = '';
      command.value = '';
    },
  });
  return card(
    h('h3', {}, 'External coding agents'),
    h('p', { class: 'muted' }, 'Coding agents that speak the Agent Client Protocol answer as models in the model menu: they work in the chat’s folder with their own tools, stream their answer and thoughts, and ask you before acting.'),
    list,
    agentCatalog((agents) => {
      all = agents;
      render();
      void access?.refresh();
    }),
    h('div', { class: 'hook-add' }, name, command, add),
    providers
  );
}

/** Which engine reads documents: the built-in readers, Apache Tika or Docling (Open WebUI's extraction engines). */
export async function extractionCard(): Promise<HTMLElement> {
  type Extraction = { engine: string; url: string };
  const now = await invoke<Extraction>('chat_extraction', { change: null }).catch(() => ({ engine: 'builtin', url: '' }));
  const engine = h(
    'select',
    { class: 'input select-sm' },
    [
      ['builtin', 'Built-in readers'],
      ['tika', 'Apache Tika'],
      ['docling', 'Docling'],
    ].map(([v, l]) => h('option', { value: v, selected: (now.engine || 'builtin') === v }, l))
  );
  const url = h('input', { class: 'input', dir: 'ltr', value: now.url, placeholder: 'http://localhost:9998 (Tika) or http://localhost:5001 (Docling)' });
  const sync = () => {
    url.disabled = engine.value === 'builtin';
  };
  engine.addEventListener('change', () => {
    if (!url.value) url.value = engine.value === 'tika' ? 'http://localhost:9998' : engine.value === 'docling' ? 'http://localhost:5001' : '';
    sync();
  });
  sync();
  const save = button({
    variant: 'primary',
    label: 'Save',
    onClick: async () => {
      await call('chat_extraction', { change: { engine: engine.value, url: url.value.trim() } }).then(
        () => toast(engine.value === 'builtin' ? 'Documents are read by the built-in readers.' : `Documents are read by ${engineName(engine.value)}, with the built-in readers as a fallback.`),
        shown
      );
    },
  });
  return card(
    h('h3', {}, 'Document extraction'),
    h(
      'p',
      { class: 'muted' },
      'How text is taken from files you add to libraries or attach in chat. Tika (with OCR) and Docling (layouts and tables, as Markdown) run as servers on your machine; if one fails, the built-in readers take over.'
    ),
    h('div', { class: 'row-inline' }, engine, url),
    h('div', { class: 'card-actions' }, save)
  );
}

/** Which model makes images; and clips, when the build has video (`media-extra`). Voice has its own (`voice-models.ts`). */
export async function mediaCard(): Promise<HTMLElement> {
  const media = await invoke<MediaModels>('chat_media_models');
  const withVideo = hasFeature('media-extra');
  let savedChoice = media.savedImageModel ?? '';
  const image = h('input', { class: 'input', value: savedChoice, placeholder: media.imageModel ?? 'Image model, e.g. xai/grok-imagine-image' });
  const server = h('input', { class: 'input', dir: 'ltr', value: media.imageServer ?? '', placeholder: 'http://127.0.0.1:7860' });
  const video = h('input', { class: 'input', value: media.videoModel ?? '', placeholder: 'Video model, e.g. xai/grok-imagine-video' });
  const showImageChoice = (saved: MediaModels, submitted: string) => {
    savedChoice = saved.savedImageModel ?? '';
    if (image.value === submitted) image.value = savedChoice;
    image.placeholder = saved.imageModel ?? 'Image model, e.g. xai/grok-imagine-image';
  };
  const serverSave = button({
    variant: 'secondary',
    label: 'Connect',
    onClick: async () => {
      try {
        const saved = await call<MediaModels>('chat_set_image_server', { url: server.value.trim() || null });
        showImageChoice(saved, savedChoice);
        toast(saved.imageServer ? 'The local image server answered.' : 'Local image server removed.');
      } catch {
        // Already shown.
      }
    },
  });
  const save = h('button', { class: 'btn btn-primary' }, 'Save');
  save.addEventListener('click', async () => {
    try {
      const submitted = image.value;
      const saved = await call<MediaModels>('chat_set_media_models', {
        imageModel: submitted.trim() || null,
        changeImage: submitted.trim() !== savedChoice,
        videoModel: withVideo ? video.value.trim() || null : null,
      });
      showImageChoice(saved, submitted);
      video.value = saved.videoModel ?? '';
      toast(saved.imageModel ? 'Saved.' : 'Saved. No provider set up can serve these yet.');
    } catch {
      // Already shown.
    }
  });
  const note = (vendors: string[], what: string) => h('small', { class: 'muted' }, vendors.length ? `Available from: ${vendors.join(', ')}. Leave empty for the default.` : `Set up a provider that offers ${what} to use this.`);
  return card(
    h('h3', {}, withVideo ? 'Images and video' : 'Images'),
    h('p', { class: 'muted' }, withVideo ? 'Which model makes the images, and which one the clips, that you ask for in a chat.' : 'Which model makes the images you ask for in a chat.'),
    h('label', { class: 'field-label' }, 'Image model'),
    image,
    h('small', { class: 'muted' }, 'For a custom server, enter the exact image model as provider/model. Leave blank to use an available default or local server.'),
    h('label', { class: 'field-label', title: 'Stable Diffusion WebUI (started with --api), Forge, SD.Next or Draw Things: images made on your own computer' }, 'Local image server'),
    h('div', { class: 'row-inline' }, server, serverSave),
    h('small', { class: 'muted' }, 'Its models show as sdwebui/<checkpoint>; with no other image model, it is used by itself.'),
    ...(withVideo ? [h('label', { class: 'field-label' }, 'Video model'), video, note(media.videoVendors ?? [], 'video generation (xAI)')] : []),
    h('div', { class: 'card-actions' }, save)
  );
}
