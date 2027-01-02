/** The cards of Settings → Voice: dictation, reading aloud, voice chat, the wake word and dictation in other apps. */
import { clear, h } from '../ui/h';
import { translate } from '../core/i18n';
import { showAdvanced } from '../core/prefs';
import { toast } from '../ui/overlay';
import { button, card, field, switchInput } from '../ui/ui';
import { audioApi, audioSettings, refreshAudioSettings, speakText, type AudioView } from '../voice/audio';
import { microphoneId, setVoicePauseMs, voicePauseMs } from '../voice/dictation';
import { voiceDiagnostics } from './voice-diagnostics';
import { setWakePrefs, wakePrefs } from '../voice/wakeword';
import { row } from './row';
import type { LocalModel } from './local-models';
import { call, invoke, reported } from '../core/call';
import { keyLeft, providerSaveMessage } from '../core/provider-save';
import { hasFeature } from '../core/features';
import { speechChoice } from './speech';
import { voiceModelsCard } from './voice-models';
import { spokenLanguages } from '../voice/languages';
import type { Cards } from './card';
import { formatNumber } from '../core/locale';

function microphoneSelect() {
  const input = h('select', { class: 'input', 'aria-label': 'Microphone' }, h('option', { value: '' }, 'System default'));
  input.onchange = () => microphoneId.set(input.value || null);
  void navigator.mediaDevices
    ?.enumerateDevices()
    .then((devices) => {
      const selected = microphoneId.get();
      for (const [i, device] of devices.filter((d) => d.kind === 'audioinput' && d.deviceId).entries()) {
        input.append(h('option', { value: device.deviceId, selected: selected === device.deviceId }, device.label || `${translate('Microphone') ?? 'Microphone'} ${i + 1}`));
      }
      if (selected && !input.value) input.append(h('option', { value: selected, selected: true, disabled: true }, 'Microphone unavailable'));
    })
    .catch(() => undefined);
  return input;
}

/** The Whisper models downloaded, to choose one for voice input. */
function builtinSpeechSelect(current: string, onChange: (v: string) => void): HTMLSelectElement {
  const sel = h('select', { class: 'input' }, h('option', { value: '' }, 'The first one downloaded'));
  sel.addEventListener('change', () => onChange(sel.value));
  void invoke<LocalModel[]>('chat_local_models')
    .then((list) => {
      for (const m of list.filter((x) => x.kind === 'speech')) sel.append(h('option', { value: m.id, selected: m.id === current, disabled: !m.installed }, m.installed ? m.name : `${m.name} (not downloaded)`));
    })
    .catch(() => undefined);
  return sel;
}

const KEY_HINT = 'Kept in this computer’s keychain.';

const STT_ENGINES: [string, string][] = [
  ['provider', 'Your chat providers'],
  ['builtin', 'Built-in (on this computer)'],
  ['openai', 'OpenAI-compatible server'],
  ['elevenlabs', 'ElevenLabs'],
  ['off', 'Off'],
];
const TTS_ENGINES: [string, string][] = [
  ['provider', 'Your chat providers'],
  ['openai', 'OpenAI-compatible server'],
  ['xai', 'xAI'],
  ['elevenlabs', 'ElevenLabs'],
  ['browser', 'System voice'],
  ['off', 'Off'],
];

/**
 * Dictation and reading aloud: one form, saved whole by the button of either card, so both cards
 * come from here (once per drawing, through the card context).
 */
async function audioForm() {
  let view: AudioView = await audioApi.get();
  const s = structuredClone(view.settings);
  const select = (options: [string, string][], value: string, onChange: (v: string) => void) => {
    const el = h(
      'select',
      { class: 'input' },
      options.map(([v, l]) => h('option', { value: v, selected: v === value }, l))
    );
    el.addEventListener('change', () => onChange(el.value));
    return el;
  };
  const text = (value: string, placeholder: string, onInput: (v: string) => void, type = 'text') => {
    const el = h('input', { class: 'input', type, value, placeholder, autocomplete: 'off' });
    el.addEventListener('input', () => onInput(el.value));
    return el;
  };
  const keys = { sttKey: '', ttsKey: '', clearSttKey: false, clearTtsKey: false };
  const keyField = (has: boolean, onInput: (v: string) => void, onClear: () => void) => {
    const input = text('', has ? '•••••••• saved in keychain' : 'API key', onInput, 'password');
    const clearBtn = has
      ? button({
          variant: 'subtle',
          size: 'sm',
          label: 'Remove key',
          onClick: () => {
            onClear();
            input.placeholder = 'Removed on save';
          },
        })
      : null;
    return h('div', { class: 'key-row' }, input, clearBtn);
  };

  const sttBody = h('div', { class: 'audio-fields' });
  const serviceOptions = () => {
    const token = h('input', { class: 'input no-translate', readonly: true, type: 'password' });
    const reveal = async () => {
      try {
        const [, value] = await invoke<[number, string]>('chat_speech_service');
        token.value = value;
        return value;
      } catch {
        toast('Save the service settings and check the GGML model and port.', 'error');
        return '';
      }
    };
    const help = h('code', { class: 'no-translate' });
    const example = () => {
      help.textContent = `curl -H "Authorization: Bearer $TOKEN" -F model=whisper-1 -F file=@speech.wav http://127.0.0.1:${s.stt.servicePort}/v1/audio/transcriptions;`;
    };
    example();
    return h(
      'details',
      {},
      h('summary', {}, 'Advanced: local speech service'),
      field(
        'Enable live transcription',
        switchInput(s.stt.service, (v) => (s.stt.service = v))
      ),
      field(
        'Start Cortex and the service at login',
        switchInput(s.stt.serviceLogin, (v) => (s.stt.serviceLogin = v))
      ),
      field(
        'Port',
        text(
          String(s.stt.servicePort),
          '',
          (v) => {
            s.stt.servicePort = Number(v);
            example();
          },
          'number'
        )
      ),
      field(
        'Unload after idle minutes (0 keeps the model loaded)',
        text(String(s.stt.serviceIdle), '', (v) => (s.stt.serviceIdle = Number(v)), 'number')
      ),
      h('p', {}, 'Use from other apps: set TOKEN and send a mono 16 kHz WAV file.'),
      token,
      button({
        label: 'Show token',
        onClick: async () => {
          if (token.type === 'text') {
            token.type = 'password';
            token.value = '';
          } else if (await reveal()) token.type = 'text';
        },
      }),
      button({
        label: 'Copy token',
        onClick: async () => {
          const value = await reveal();
          if (value) await navigator.clipboard.writeText(value);
        },
      }),
      help
    );
  };
  const ttsBody = h('div', { class: 'audio-fields' });
  const engines = (options: [string, string][], current: string): [string, string][] => (showAdvanced.get() || current === 'mistral' ? [...options, ['mistral', 'Mistral']] : options);
  const mistralModel = (part: typeof s.stt | typeof s.tts, models: string[] = []) => {
    const saved = part.mistralModel ?? '';
    const choices: [string, string][] = models.map((id) => [id, id]);
    if (!saved || !models.includes(saved)) choices.unshift([saved, saved ? `${saved} · ${translate('Unavailable') ?? 'Unavailable'}` : 'Choose a model']);
    return field(
      part === s.stt ? 'Speech-to-text model' : 'Read-aloud model',
      select(choices, saved, (id) => (part.mistralModel = id)),
      !models.length ? 'Check your Mistral connection and voice settings.' : part === s.stt ? 'Manual dictation sends recordings to Mistral. Review the text before sending.' : 'Read aloud and voice tests send text to Mistral.'
    );
  };
  const renderStt = () =>
    clear(
      sttBody,
      field('Microphone', microphoneSelect()),
      field(
        'Transcribed by',
        select(engines(showAdvanced.get() || s.stt.engine === 'hex-http' ? [...STT_ENGINES, ['hex-http', 'Hex (local)']] : STT_ENGINES, s.stt.engine), s.stt.engine, (v) => {
          keys.sttKey = '';
          keys.clearSttKey = false;
          if (v === 'hex-http' && !['pt', 'en'].includes(s.stt.language)) s.stt.language = '';
          s.stt.engine = v as typeof s.stt.engine;
          if (v === 'mistral') {
            s.stt.autoSend = false;
            s.stt.mistralModel ||= view.mistralTranscription?.[0] ?? '';
          }
          if (v === 'builtin' && !/^(whisper-|parakeet-|qwen3-asr-)/.test(s.stt.model)) s.stt.model = '';
          renderStt();
        })
      ),
      s.stt.engine === 'mistral' ? mistralModel(s.stt, view.mistralTranscription) : null,
      s.stt.engine === 'builtin'
        ? hasFeature('local-models')
          ? speechChoice(s.stt)
          : field(
              'Model',
              builtinSpeechSelect(s.stt.model, (v) => (s.stt.model = v)),
              'Chat downloads Whisper on first use. Your voice stays on this computer.'
            )
        : null,
      s.stt.engine === 'provider'
        ? h(
            'p',
            { class: 'muted small' },
            view.providerSpeechModel ? `Uses ${view.providerSpeechModel}. Choose another under Voice models, in the advanced options.` : 'None of your providers offers speech-to-text (OpenAI or Groq). Choose another option.'
          )
        : null,
      s.stt.engine === 'openai'
        ? field(
            'API base URL',
            text(s.stt.baseUrl, 'https://api.openai.com/v1  ·  https://api.groq.com/openai/v1  ·  http://localhost:8000/v1', (v) => (s.stt.baseUrl = v), 'url'),
            'Any server with /audio/transcriptions: OpenAI, Groq, Speaches, LocalAI, faster-whisper-server.'
          )
        : null,
      s.stt.engine === 'hex-http'
        ? field(
            'Port',
            text(String(s.stt.hexPort || ''), '', (v) => (s.stt.hexPort = Number(v)), 'number'),
            'Check the local Hex service, port and API key.'
          )
        : null,
      s.stt.engine === 'openai' || s.stt.engine === 'elevenlabs' || s.stt.engine === 'hex-http'
        ? field(
            'API key',
            keyField(
              s.stt.engine === 'hex-http' ? s.stt.hasHexKey : s.stt.hasKey,
              (v) => (keys.sttKey = v),
              () => (keys.clearSttKey = true)
            ),
            KEY_HINT
          )
        : null,
      s.stt.engine === 'openai' || s.stt.engine === 'elevenlabs'
        ? field(
            'Model',
            text(s.stt.model, s.stt.engine === 'elevenlabs' ? 'scribe_v1' : 'Transcription model, e.g. whisper-large-v3-turbo', (v) => (s.stt.model = v))
          )
        : null,
      s.stt.engine !== 'off' && s.stt.engine !== 'provider'
        ? field(
            'Language you speak',
            select(
              s.stt.engine === 'hex-http'
                ? [
                    ['', 'Detect automatically'],
                    ['pt', 'Portuguese'],
                    ['en', 'English'],
                  ]
                : [['', 'Detect automatically'], ...spokenLanguages(s.stt.language)],
              s.stt.language,
              (v) => (s.stt.language = v)
            )
          )
        : null,
      s.stt.engine !== 'off' && s.stt.engine !== 'mistral'
        ? row(
            'Send automatically after dictation',
            '',
            switchInput(s.stt.autoSend, (v) => (s.stt.autoSend = v))
          )
        : null,
      // For other apps, so after everything about dictating here.
      s.stt.engine === 'builtin' ? serviceOptions() : null
    );
  const voiceList = h('datalist', { id: 'tts-voices' });
  let presets: [string, string][] | undefined;
  const presetField = () => {
    const id = s.tts.mistralVoice ?? '';
    const options = [...(presets ?? [])];
    if (!options.some(([value]) => value === id)) options.unshift([id, id ? (presets ? `${id} · ${translate('Unavailable') ?? 'Unavailable'}` : id) : 'Choose a preset voice']);
    const picker = select(options, id, (v) => (s.tts.mistralVoice = v));
    picker.disabled = !presets?.length;
    const load = button({
      label: 'Load Mistral voices',
      disabled: !view.mistralSpeech?.length,
      onClick: async () => {
        load.disabled = true;
        try {
          const voices = await audioApi.voices('mistral', '');
          if (s.tts.engine !== 'mistral' || !load.isConnected) return;
          if (!voices.length) throw new Error();
          presets = voices.map(([value, name]) => [value, value === 'voice_480' ? 'Gabriela — Portuguese (region unspecified)' : name]);
          renderTts();
          ttsBody.querySelector<HTMLSelectElement>('select[data-presets]')?.focus();
        } catch {
          toast('Check your Mistral connection and voice settings.', 'error');
        } finally {
          load.disabled = false;
        }
      },
    });
    picker.dataset.presets = '';
    return h('div', {}, field('Voice', picker), load);
  };
  const loadVoices = async () => {
    if (s.tts.engine === 'mistral') return;
    const voices =
      s.tts.engine === 'browser' && 'speechSynthesis' in window
        ? speechSynthesis.getVoices().map((v) => [v.name, `${v.name} (${v.lang})`] as [string, string])
        : await audioApi.voices(s.tts.engine, s.tts.baseUrl).catch(() => [] as [string, string][]);
    clear(
      voiceList,
      voices.map(([id, name]) => h('option', { value: id }, name))
    );
  };
  const renderTts = () => {
    const needsServer = ['openai', 'xai', 'elevenlabs'].includes(s.tts.engine);
    const voiceInput = h('input', {
      class: 'input',
      value: s.tts.voice,
      placeholder: s.tts.engine === 'elevenlabs' ? 'Voice id (pick from the list once the key is saved)' : s.tts.engine === 'xai' ? 'eve' : 'marin',
      list: 'tts-voices',
      autocomplete: 'off',
    });
    voiceInput.addEventListener('input', () => (s.tts.voice = voiceInput.value));
    const speed = h('input', { type: 'range', min: '0.5', max: '2', step: '0.05', value: String(s.tts.speed), class: 'speed-range' });
    const speedLabel = h('span', { class: 'muted' }, `${formatNumber(s.tts.speed, 2, true)}×`);
    speed.addEventListener('input', () => {
      s.tts.speed = Number(speed.value);
      speedLabel.textContent = `${formatNumber(s.tts.speed, 2, true)}×`;
    });
    clear(
      ttsBody,
      field(
        'Read by',
        select(engines(TTS_ENGINES, s.tts.engine), s.tts.engine, (v) => {
          keys.ttsKey = '';
          keys.clearTtsKey = false;
          s.tts.engine = v as typeof s.tts.engine;
          if (v === 'mistral') {
            s.tts.autoPlay = false;
            s.tts.mistralModel ||= view.mistralSpeech?.[0] ?? '';
          }
          renderTts();
          void loadVoices();
        })
      ),
      s.tts.engine === 'mistral' ? mistralModel(s.tts, view.mistralSpeech) : null,
      s.tts.engine === 'provider'
        ? h(
            'p',
            { class: 'muted small' },
            view.providerVoiceModel ? `Uses ${view.providerVoiceModel}. Choose another under Voice models, in the advanced options.` : 'None of your providers offers text-to-speech (OpenAI or xAI). Choose another option.'
          )
        : null,
      s.tts.engine === 'browser' ? h('p', { class: 'muted small' }, 'Uses the voices installed on this computer. Nothing leaves the device.') : null,
      needsServer
        ? field(
            'API base URL',
            text(s.tts.baseUrl, s.tts.engine === 'elevenlabs' ? 'https://api.elevenlabs.io' : s.tts.engine === 'xai' ? 'https://api.x.ai' : 'https://api.openai.com/v1  ·  http://localhost:8880/v1', (v) => (s.tts.baseUrl = v), 'url'),
            s.tts.engine === 'openai' ? 'Any server with /audio/speech: OpenAI, Kokoro-FastAPI, LocalAI, Speaches.' : 'Leave empty for the service default.'
          )
        : null,
      needsServer
        ? field(
            'API key',
            keyField(
              s.tts.hasKey,
              (v) => (keys.ttsKey = v),
              () => (keys.clearTtsKey = true)
            ),
            KEY_HINT
          )
        : null,
      needsServer
        ? field(
            'Model',
            text(s.tts.model, s.tts.engine === 'elevenlabs' ? 'eleven_multilingual_v2' : s.tts.engine === 'xai' ? 'grok-tts' : 'Voice model, e.g. kokoro', (v) => (s.tts.model = v))
          )
        : null,
      s.tts.engine === 'mistral' ? presetField() : s.tts.engine !== 'off' ? field('Voice', h('div', {}, voiceInput, voiceList)) : null,
      !['off', 'xai', 'mistral'].includes(s.tts.engine) ? field('Speed', h('div', { class: 'speed-row' }, speed, speedLabel)) : null,
      s.tts.engine !== 'off' && s.tts.engine !== 'mistral'
        ? h(
            'div',
            { class: 'setting-row' },
            h('div', {}, h('strong', {}, 'Read answers aloud automatically'), h('small', { class: 'muted' }, 'Each answer is read when it finishes.')),
            switchInput(s.tts.autoPlay, (v) => (s.tts.autoPlay = v))
          )
        : null
    );
  };
  renderStt();
  renderTts();
  void loadVoices();

  const persist = async () => {
    // Saving the form asks again about a voice service declined before.
    s.tts.notTo = '';
    const had = structuredClone(view.settings);
    view = await audioApi.save(s, keys);
    const keyless = keyLeft(had.stt.hasKey && !keys.clearSttKey, view.settings.stt.hasKey) ?? keyLeft(had.tts.hasKey && !keys.clearTtsKey, view.settings.tts.hasKey);
    if (keyless) toast(keyless);
    Object.assign(s, structuredClone(view.settings));
    keys.sttKey = keys.ttsKey = '';
    keys.clearSttKey = keys.clearTtsKey = false;
    await refreshAudioSettings();
    renderStt();
    renderTts();
    void loadVoices();
  };
  const save = () => saveButton(persist);
  const test = button({
    variant: 'secondary',
    icon: 'speaker',
    label: 'Save and test voice',
    onClick: async () => {
      try {
        await reported(persist(), providerSaveMessage);
        await reported(speakText('Hello! This is how answers will sound.', null, undefined, undefined, true));
      } catch {
        // Already shown.
      }
    },
  });
  return {
    intro: h('p', { class: 'muted intro' }, 'The built-in option and the system voice work on this computer, and nothing you say leaves it. The other choices send your voice, or the text to read, to the service or server you pick.'),
    stt: card(h('h3', {}, 'Dictation'), h('p', { class: 'muted' }, 'Speak instead of typing, with the microphone in the message box.'), sttBody, h('div', { class: 'card-actions' }, save())),
    tts: card(h('h3', {}, 'Reading aloud'), h('p', { class: 'muted' }, 'Hear an answer with Read aloud, in the menu under it.'), ttsBody, h('div', { class: 'card-actions' }, test, save())),
    instructions: instructionsCard(s, persist),
    conversation: card(
      h('h3', {}, 'Voice chat'),
      row(
        'Pause before your turn ends',
        'How long you can stop speaking before your words are sent. Longer suits thinking aloud; shorter feels snappier. Saved straight away.',
        select(
          [
            ['700', '0.7 seconds (default)'],
            ['800', '0.8 seconds'],
            ['1300', '1.3 seconds'],
            ['2000', '2 seconds'],
            ['3000', '3 seconds'],
            ['4500', '4.5 seconds'],
          ],
          String(voicePauseMs()),
          (v) => {
            setVoicePauseMs(Number(v));
            toast('Saved.');
          }
        )
      ),
      voiceDiagnostics()
    ),
  };
}

function saveButton(persist: () => Promise<void>): HTMLButtonElement {
  return button({
    variant: 'primary',
    label: 'Save',
    onClick: async () => {
      try {
        await reported(persist(), providerSaveMessage);
        toast('Voice settings saved.');
      } catch {
        // Already shown.
      }
    },
  });
}

/** The cards of this module, by the schema's setting id (see `cards.ts`). */
export const audioCards = {
  'speech-to-text': async (ctx) => {
    const form = await ctx.once('audio', audioForm);
    return [form.intro, form.stt];
  },
  'text-to-speech': async (ctx) => {
    const form = await ctx.once('audio', audioForm);
    return form.tts;
  },
  'voice-conversation': async (ctx) => (await ctx.once('audio', audioForm)).conversation,
  'voice-instructions': async (ctx) => (await ctx.once('audio', audioForm)).instructions,
  'wake-word': wakeWordCard,
  'dictation-anywhere': dictationCard,
  'voice-models': voiceModelsCard,
} satisfies Cards;

/**
 * R7.0, advanced: what OpenAI's realtime voice is told about accent and style. Empty keeps the
 * app's own (a Portugal accent when the interface is in Portuguese); the voice always reads word
 * for word, which the backend adds whatever is written here.
 */
function instructionsCard(s: AudioView['settings'], persist: () => Promise<void>): HTMLElement {
  const area = h('textarea', { class: 'input', rows: '3', maxlength: '1000', placeholder: 'Speak calmly, with a Lisbon accent.' }) as HTMLTextAreaElement;
  area.value = s.tts.instructions;
  area.addEventListener('input', () => (s.tts.instructions = area.value));
  return card(
    h('h3', {}, 'Voice instructions'),
    h('p', { class: 'muted' }, "For OpenAI's realtime voices. Leave empty to read with a Portugal accent when the interface is in Portuguese. What you write here replaces that accent; the voice always reads word for word."),
    area,
    h('div', { class: 'card-actions' }, saveButton(persist))
  );
}

/** The wake word (Osaurus): "Hey Cortex" from anywhere, while Cortex runs. */
function wakeWordCard(): HTMLElement {
  let prefs = wakePrefs();
  const changed = (next: Partial<typeof prefs>) => {
    prefs = { ...prefs, ...next };
    setWakePrefs(prefs);
    window.dispatchEvent(new Event('cortex:wake-word-changed'));
  };
  const phrase = h('input', { class: 'input', value: prefs.phrase, placeholder: 'Hey Cortex', 'aria-label': 'Wake phrase' });
  phrase.addEventListener('change', () => {
    changed({ phrase: phrase.value.trim() || 'Hey Cortex' });
    toast('Saved.');
  });
  const local = audioSettings?.stt.engine === 'builtin' || audioSettings?.stt.engine === 'mistral' || (audioSettings?.stt.engine === 'openai' && /localhost|127\.0\.0\.1|\[::1\]/.test(audioSettings.stt.baseUrl ?? ''));
  return card(
    h('h3', {}, 'Wake word'),
    h(
      'p',
      { class: 'muted' },
      'Say the wake word and a question (“Hey Cortex, what’s on my calendar today?”) and Cortex comes forward and asks it in a new chat; say it alone to start a voice chat. Works while Cortex is open or in the tray.'
    ),
    row(
      'Listen for the wake word',
      local
        ? 'Short phrases go to your local speech-to-text, so nothing leaves this computer.'
        : 'Every short phrase said near the microphone goes to the dictation service above to be checked. Use the Built-in option (or a Whisper server of your own) to keep it on this computer.',
      switchInput(prefs.enabled, (v) => {
        changed({ enabled: v });
        toast(v ? `Listening for “${prefs.phrase}”.` : 'Wake word off.');
      })
    ),
    row('Wake phrase', 'A greeting and a name work best; “Hi” or “OK” in place of “Hey” is understood too.', phrase)
  );
}

/** Dictation anywhere: a global shortcut that types what you say into any app. */
async function dictationCard(): Promise<HTMLElement> {
  type Prefs = { enabled: boolean; shortcut: string; insert: 'type' | 'paste' | 'copy'; stopOnPause: boolean; holdToTalk: boolean };
  let prefs: Prefs = { enabled: false, shortcut: 'Ctrl+Alt+D', insert: 'type', stopOnPause: false, holdToTalk: false };
  try {
    prefs = await invoke<Prefs>('dictation_prefs');
  } catch {
    /* defaults */
  }
  const save = async (next: Partial<Prefs>) => {
    const before = prefs;
    prefs = { ...prefs, ...next };
    try {
      await call('set_dictation_prefs', { prefs });
      toast(prefs.enabled ? `Dictation anywhere is on: press ${prefs.shortcut} in any app.` : 'Saved.');
    } catch {
      prefs = before;
    }
  };
  const shortcut = h('input', { class: 'input', value: prefs.shortcut, placeholder: 'Ctrl+Alt+D', 'aria-label': 'Dictation shortcut' });
  shortcut.addEventListener('change', () => void save({ shortcut: shortcut.value.trim() || 'Ctrl+Alt+D' }));
  const how = h(
    'select',
    { class: 'input', 'aria-label': 'How the text goes in', on: { change: (e: Event) => void save({ insert: (e.target as HTMLSelectElement).value as Prefs['insert'] }) } },
    h('option', { value: 'type' }, 'Type it into the app'),
    h('option', { value: 'paste' }, 'Paste it (uses the clipboard)'),
    h('option', { value: 'copy' }, 'Copy it, I paste myself')
  );
  how.value = prefs.insert;
  return card(
    h('h3', {}, 'Dictation anywhere'),
    h(
      'p',
      { class: 'muted' },
      'Press a shortcut in any app, speak, and press it again: what you said is transcribed the way Dictation above is, and typed where your cursor is. A small pill shows while Cortex listens; it never takes focus.'
    ),
    row(
      'Dictation anywhere',
      'Registers the shortcut below for the whole system while Cortex runs.',
      switchInput(prefs.enabled, (v) => void save({ enabled: v }))
    ),
    row('Shortcut', 'Like Ctrl+Alt+D or Alt+Shift+Space.', shortcut),
    row(
      'How the text goes in',
      'Typing works on X11 and Wayland (xdotool, wtype or ydotool); macOS and Windows paste it. GNOME on Wayland pastes by default, as it lets no app type into another. Terminals paste with Ctrl+Shift+V, so typing suits them better.',
      how
    ),
    row(
      'Hold to talk',
      'Listen while the shortcut is held and insert when you let go. A quick tap still starts and stops as usual.',
      switchInput(prefs.holdToTalk, (v) => void save({ holdToTalk: v }))
    ),
    row(
      'Finish when I pause',
      'Also stop after about two seconds of silence, not only on the second press.',
      switchInput(prefs.stopOnPause, (v) => void save({ stopOnPause: v }))
    )
  );
}
