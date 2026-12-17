import assert from 'node:assert/strict';
import test from 'node:test';
import type { Device, Hardware, ThisComputer } from './generated/ipc';
import { cardParts, deviceInUse, deviceName, deviceOptions, howChosen, memoryLine, NOT_DETECTED, processorParts, testLines, VERDICT, verdictNote } from './this-computer';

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
      { profile: 'fast', model: 'Qwen3.5-4B', verdict: 'fits', tokensPerSecond: null, needsGb: null },
      { profile: 'balanced', model: 'Qwen3.5-9B', verdict: 'fits', tokensPerSecond: null, needsGb: null },
      { profile: 'smart', model: 'Gemma 4 26B-A4B', verdict: 'notAvailable', tokensPerSecond: null, needsGb: 25 },
    ],
    test: null,
    testOutdated: false,
    failed: [],
    canTest: true,
  };
}

test('without a graphics card Inteligente is not available and says it uses the cloud', () => {
  const view = plain();
  const smart = view.profiles[2]!;
  assert.equal(VERDICT[smart.verdict].label, 'Not available on this computer');
  assert.equal(VERDICT[smart.verdict].tone, 'no');
  assert.equal(verdictNote(smart), 'Gemma 4 26B-A4B needs about 25 GB of free memory. With Private off, this profile uses the cloud.');
  assert.equal(verdictNote({ ...smart, needsGb: null }), 'Gemma 4 26B-A4B is too slow here. With Private off, this profile uses the cloud.');
  assert.equal(verdictNote(view.profiles[0]!), 'Qwen3.5-4B');
  assert.equal(VERDICT.fits.label, 'Should run');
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

test('the test line says what ran, and when it is out of date', () => {
  const view = plain();
  assert.deepEqual(testLines(view), ['Run the short test to see how fast models run here.']);
  assert.deepEqual(testLines({ ...view, canTest: false }), ['Download a model below to run the short test.']);
  const tested: ThisComputer = {
    ...view,
    test: {
      model: 'local/qwen2.5-0.5b',
      billions: 0.5,
      measured: [{ deviceId: 'cpu', deviceName: 'Test CPU', driver: null, tokensPerSecond: 41.6, promptPerSecond: 300 }],
      at: '2026-12-17T12:00:00Z',
    },
  };
  assert.deepEqual(testLines(tested), ['Tested with qwen2.5-0.5b on Test CPU: 42 tokens a second.']);
  assert.equal(testLines({ ...tested, testOutdated: true }).length, 2);
});
