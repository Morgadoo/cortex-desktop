/** A conversation's own model settings. */
import { api, type ChatParams } from '../core/api';
import { h } from '../ui/h';
import { modal, toast } from '../ui/overlay';
import { reported } from '../core/call';

/** One conversation's model settings: temperature, reply length and its own instructions. */
export async function openChatSettings(id: string) {
  let current: ChatParams;
  try {
    current = (await api.conversation(id)).params;
  } catch {
    current = { temperature: null, maxTokens: null, instructions: '' };
  }
  await modal((close) => {
    const temperature = h('input', { class: 'input', type: 'number', min: '0', max: '2', step: '0.1', placeholder: 'Model default', value: current.temperature ?? '' });
    const maxTokens = h('input', { class: 'input', type: 'number', min: '16', step: '1', placeholder: 'Model default', value: current.maxTokens ?? '' });
    const topP = h('input', { class: 'input', type: 'number', min: '0.05', max: '1', step: '0.05', placeholder: 'Model default', value: current.topP ?? '' });
    const instructions = h('textarea', { class: 'input', rows: 5, placeholder: 'For example: answer in Portuguese; keep code in TypeScript.' }, current.instructions);
    const number = (el: HTMLInputElement) => (el.value.trim() === '' || Number.isNaN(Number(el.value)) ? null : Number(el.value));
    const save = async () => {
      try {
        await reported(api.setParams(id, { temperature: number(temperature), maxTokens: number(maxTokens), topP: number(topP), instructions: instructions.value }));
        close();
        toast('Saved. The next reply uses these settings.');
      } catch {
        // Already shown.
      }
    };
    return h(
      'div',
      { class: 'dialog-small wide' },
      h('h2', {}, 'Chat settings'),
      h('p', { class: 'muted' }, 'For this chat only. Empty fields follow your defaults (Settings → Model), then the model.'),
      h('label', { class: 'field' }, h('span', { class: 'field-label' }, 'Temperature'), temperature, h('span', { class: 'field-hint' }, '0 is focused and repeatable, 1 is balanced, up to 2 is inventive.')),
      h('label', { class: 'field' }, h('span', { class: 'field-label' }, 'Longest reply (tokens)'), maxTokens),
      h('label', { class: 'field' }, h('span', { class: 'field-label' }, 'Top-p'), topP, h('span', { class: 'field-hint' }, 'Only the likeliest words adding up to this share are considered; lower is more predictable.')),
      h('label', { class: 'field' }, h('span', { class: 'field-label' }, 'Instructions for this chat'), instructions, h('span', { class: 'field-hint' }, 'Added to your standing instructions.')),
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, 'Save'))
    );
  });
}
