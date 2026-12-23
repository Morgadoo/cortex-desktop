import assert from 'node:assert/strict';
import test from 'node:test';
import type { Device, Hardware, ThisComputer } from './generated/ipc';
import {
  cardParts,
  DECISOR_CHOICES,
  decisorNote,
  deviceInUse,
  deviceName,
  deviceOptions,
  downloadQuestion,
  howChosen,
  memoryLine,
  modelChoices,
  NOT_DETECTED,
  offerLabel,
  offersDownload,
  privateOffers,
  processorParts,
  speedNote,
  tokensPerSecond,
  verdictNote,
  verdictWords,
} from './this-computer';

const cpu: Device = { id: 'cpu', name: 'Test CPU', kind: 'processor', backend: 'cpu', needsGain: false, vramMb: null, driver: null, llamaDevice: 'none' };
const rtx: Device = { id: 'gpu:RTX', name: 'RTX', kind: 'dedicatedGpu', backend: 'vulkan', needsGain: false, vramMb: 4094, driver: '620', llamaDevice: 'Vulkan1' };

const noGpu: Hardware = {
  ramTotalMb: 16384,
  ramFreeMb: 10922,
  gpus: [],
  cpu: { name: 'Test CPU', threads: 8, features: ['avx2', 'avx_vnni'] },
  appleSilicon: false,
  runtimeListed: true,
};

/** A 16 GB computer with no graphics card, before any test. */
function plain(): ThisComputer {
  return {
    hardware: noGpu,
    devices: [cpu],
    automatic: 'cpu',
    manual: null,
    inUse: 'cpu',
    profiles: [
      { profile: 'fast', model: 'Qwen3.5-4B', modelId: 'qwen3.5-4b', sizeMb: 2741, vision: false, installed: true, verdict: 'slower', measured: false, tokensPerSecond: 7.4, needsGb: null, options: [] },
      { profile: 'balanced', model: 'Qwen3.5-9B', modelId: 'qwen3.5-9b', sizeMb: 6599, vision: true, installed: false, verdict: 'slower', measured: false, tokensPerSecond: 7.4, needsGb: null, options: [] },
      {
        profile: 'smart',
        model: 'Gemma 4 26B-A4B',
        modelId: 'gemma-4-26b-a4b',
        sizeMb: 16948,
        vision: false,
        installed: false,
        verdict: 'notAvailable',
        measured: false,
        tokensPerSecond: null,
        needsGb: 25,
        options: [
          { id: 'gemma-4-26b-a4b', name: 'Gemma 4 26B-A4B', sizeMb: 16948 },
          { id: 'qwen3.6-35b-a3b', name: 'Qwen3.6 35B-A3B', sizeMb: 22135 },
        ],
      },
    ],
    test: null,
    testOutdated: false,
    failed: [],
    canTest: true,
    tier: 'ram32',
    decisor: 'generative',
    decisorInstalled: false,
  };
}

test('without a graphics card Inteligente is not available and says it uses the cloud', () => {
  const view = plain();
  const smart = view.profiles[2]!;
  assert.deepEqual(verdictWords(smart), { label: 'Does not fit on this computer', tone: 'tone-neutral' });
  assert.equal(verdictWords({ ...smart, needsGb: null }).label, 'Too slow on this computer');
  assert.equal(verdictNote(smart), 'Gemma 4 26B-A4B needs about 25 GB of free memory. With Private off, this profile uses the cloud.');
  assert.equal(verdictNote({ ...smart, needsGb: null }), 'Gemma 4 26B-A4B is too slow here. With Private off, this profile uses the cloud.');
  assert.equal(verdictNote(view.profiles[0]!), 'Qwen3.5-4B · 2.7 GB');
});

test('a verdict in words, the same for a profile and for the whole list, and numbers apart', () => {
  const [fast] = plain().profiles;
  assert.equal(verdictWords(fast!).label, 'Slow on this computer');
  assert.equal(verdictWords({ verdict: 'runs', needsGb: null }).label, 'Answers fast');
  // A dictation model does not answer.
  assert.equal(verdictWords({ verdict: 'runs', needsGb: null }, 'speech').label, 'Runs well');
  // An estimate says it is one.
  assert.equal(tokensPerSecond(fast!), '≈ 7 tokens/s');
  assert.equal(tokensPerSecond({ ...fast!, measured: true }), '7 tokens/s');
  assert.equal(tokensPerSecond({ ...fast!, tokensPerSecond: null }), null);
  assert.equal(tokensPerSecond(null), null);
});

test('where it runs, and how it was chosen', () => {
  const view = plain();
  assert.equal(deviceName(deviceInUse(view)!), 'Processor: Test CPU');
  assert.equal(howChosen(view), '(chosen automatically)');
  const chosen = { ...view, devices: [rtx, cpu], automatic: 'gpu:RTX', manual: 'cpu' };
  assert.equal(howChosen(chosen), '(chosen by you)');
  assert.deepEqual(deviceOptions(chosen), [
    { value: '', label: 'Automatic' },
    { value: 'gpu:RTX', label: 'Graphics card: RTX' },
    { value: 'cpu', label: 'Processor: Test CPU' },
  ]);
});

test('what was detected, with unknowns as "Not detected"', () => {
  assert.equal(memoryLine(noGpu), '16 GB, 11 GB free');
  assert.equal(memoryLine({ ...noGpu, ramTotalMb: null }), NOT_DETECTED);
  assert.deepEqual(processorParts(noGpu), ['Test CPU', '8 threads', 'AVX2, AVX-VNNI']);
  assert.deepEqual(processorParts({ ...noGpu, cpu: { name: null, threads: null, features: [] } }), [NOT_DETECTED]);
  const cards: Hardware = {
    ...noGpu,
    gpus: [
      { name: 'Intel Arc', vendor: 'intel', kind: 'integrated', vramMb: null, freeMb: null, driver: null, llamaDevice: 'Vulkan0' },
      { name: 'RTX', vendor: 'nvidia', kind: 'dedicated', vramMb: 4094, freeMb: 3782, driver: '620.85.02', llamaDevice: 'Vulkan1' },
      { name: 'Mystery', vendor: 'other', kind: 'unknown', vramMb: null, freeMb: null, driver: null, llamaDevice: null },
    ],
  };
  assert.deepEqual(cardParts(cards), [
    ['Intel Arc', 'Shares the system memory', 'Driver not detected'],
    ['RTX', '4 GB of its own memory', 'Driver 620.85.02'],
    ['Mystery', 'Memory not detected', 'Driver not detected'],
  ]);
});

test('the list says whether its speeds are an estimate or were measured, and when the test is out of date', () => {
  const view = plain();
  const token = 'Tokens a second (tokens/s) is how fast a model writes. A token is a short piece of text, often part of a word.';
  assert.deepEqual(speedNote(view, false), ['These speeds are an estimate from your hardware. A short test measures them.']);
  assert.deepEqual(speedNote({ ...view, canTest: false }, true), ['These speeds are an estimate from your hardware. Download a model to be able to measure them.', token]);
  const tested: ThisComputer = {
    ...view,
    profiles: view.profiles.map((p) => ({ ...p, measured: p.verdict !== 'notAvailable' })),
    test: {
      model: 'local/qwen2.5-0.5b',
      billions: 0.5,
      measured: [{ deviceId: 'cpu', deviceName: 'Test CPU', driver: null, tokensPerSecond: 41.6, promptPerSecond: 300 }],
      at: '2026-12-17T12:00:00Z',
    },
  };
  assert.deepEqual(speedNote(tested, false), ['Measured with a short test on this computer.']);
  assert.deepEqual(speedNote(tested, true), ['Measured with a short test on this computer.', token, 'Tested with qwen2.5-0.5b on Test CPU: 42 tokens a second.']);
  assert.match(speedNote({ ...tested, testOutdated: true }, false)[1] ?? '', /run the test again/);
});

test('the screen offers the table model that is not downloaded and fits, asking above 5 GB', () => {
  const [fast, balanced, smart] = plain().profiles;
  assert.equal(offersDownload(fast!), false, 'already here');
  assert.equal(offersDownload(balanced!), true);
  assert.equal(offersDownload(smart!), false, 'it does not fit');
  assert.equal(offersDownload({ ...smart!, modelId: null }), false);
  assert.equal(verdictNote(balanced!), 'Qwen3.5-9B · 6.6 GB');
  assert.equal(downloadQuestion('Qwen3.5 4B', 3413), null);
  assert.equal(downloadQuestion('Decider Flash', 3816, 'decider-flash-v1.3')?.title, 'Download Decider Flash?');
  assert.deepEqual(downloadQuestion('Qwen3.5 9B', 6599), {
    title: 'Download Qwen3.5 9B?',
    body: 'It takes 6.6 GB. It is downloaded once from Hugging Face and then works offline.',
  });
});

test('the advanced setting lists the recommended model first, then the alternatives', () => {
  const smart = plain().profiles[2]!;
  assert.deepEqual(modelChoices(smart), [
    { value: '', label: 'Recommended: Gemma 4 26B-A4B (16.9 GB)' },
    { value: 'qwen3.6-35b-a3b', label: 'Qwen3.6 35B-A3B (22.1 GB)' },
  ]);
  assert.deepEqual(modelChoices(plain().profiles[0]!), []);
});

test('with Privado on, the model menu offers what is missing, one whole line per profile', () => {
  const here = [
    { profile: 'fast' as const, notHere: false, id: 'qwen3.5-2b', name: 'Qwen3.5 2B', sizeMb: 1281, installed: true, fits: true },
    { profile: 'balanced' as const, notHere: false, id: 'qwen3.5-4b', name: 'Qwen3.5 4B', sizeMb: 3413, installed: false, fits: true },
    { profile: 'smart' as const, notHere: true, id: null, name: null, sizeMb: 0, installed: false, fits: false },
  ];
  // A model that does not fit in the free memory is not offered.
  assert.deepEqual(privateOffers([{ ...here[1]!, fits: false }]), []);
  const offers = privateOffers(here);
  assert.deepEqual(
    offers.map((o) => o.profile),
    ['balanced']
  );
  assert.equal(offerLabel(offers[0]!), 'Download Qwen3.5 4B for Balanced, with image reading (3.4 GB)');
  assert.equal(offerLabel(here[0]!), 'Download Qwen3.5 2B for Fast (1.3 GB)');
});

test('the Decisor offers the local chat model first and says where to get Laya while it is missing', () => {
  assert.deepEqual(
    DECISOR_CHOICES.map((c) => c.value),
    ['generative', 'vectors', 'laya', 'flash', 'off']
  );
  assert.match(DECISOR_CHOICES.find((c) => c.value === 'flash')?.label ?? '', /57 out of 68/);
  assert.match(decisorNote({ decisor: 'flash', decisorInstalled: false }) ?? '', /local chat model/);
  assert.equal(decisorNote({ decisor: 'flash', decisorInstalled: true }), null);
  assert.match(decisorNote({ decisor: 'laya', decisorInstalled: false }) ?? '', /Models on this computer/);
  // "Fast (vectors)" (R5.13) needs harrier, the search model.
  assert.match(decisorNote({ decisor: 'vectors', decisorInstalled: false }) ?? '', /Harrier .*Search by meaning/);
  assert.equal(decisorNote({ decisor: 'vectors', decisorInstalled: true }), null);
  assert.equal(decisorNote({ decisor: 'laya', decisorInstalled: true }), null);
  // Another choice does not need Laya, so nothing is said about it.
  assert.equal(decisorNote({ decisor: 'generative', decisorInstalled: false }), null);
  assert.equal(decisorNote({ decisor: 'off', decisorInstalled: false }), null);
});
