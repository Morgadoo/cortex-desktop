/** Shared compact download indicator for the catalogue, speech settings and composer. */
import { h } from './h';

/** A download can finish or be cancelled while another model picker is open. */
export function downloadEnded(id: string) {
  for (const list of document.querySelectorAll('.local-models')) list.dispatchEvent(new CustomEvent('download-ended', { detail: id }));
}

export function percent(done: number, total: number) {
  return total > 0 ? Math.max(0, Math.min(100, Math.floor((100 * done) / total))) : null;
}

export function downloadRing(label: string) {
  const value = h('span');
  const el = h('span', { class: 'download-ring', role: 'progressbar', 'aria-label': label }, value);
  const update = (done: number, total: number) => {
    const pct = percent(done, total);
    el.style.setProperty('--progress', `${pct ?? 25}%`);
    if (pct === null) el.removeAttribute('aria-valuenow');
    else el.setAttribute('aria-valuenow', String(pct));
    value.textContent = pct === null ? '…' : `${pct}%`;
  };
  update(0, 0);
  return { el, update };
}
