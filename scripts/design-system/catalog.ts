import { h } from '../../webview/pages/app/ui/h';
import { actionToast } from '../../webview/pages/app/ui/overlay';
import * as ui from '../../webview/pages/app/ui/ui';

function check(ok: boolean, message: string) {
  if (!ok) throw new Error(message);
}

export async function render() {
  const rtl = document.dir === 'rtl';
  const text = (en: string, ar: string) => rtl ? ar : en;
  const row = (...items: HTMLElement[]) => h('div', { class: 'sample-row' }, items);
  const noop = () => {};
  const create = ui.button({ label: text('New', 'جديد'), icon: 'plus', variant: 'primary' });
  const busy = ui.button({ label: text('Saving…', 'جارٍ الحفظ…'), disabled: true });
  busy.setAttribute('aria-busy', 'true');
  const name = h('input', { class: 'input', value: text('Notebook', 'دفتر'), 'aria-label': text('Name', 'الاسم') });
  let enabled = false;
  const toggle = ui.switchInput(false, value => { enabled = value; }, text('Show hints', 'عرض التلميحات'));
  const panel = ui.emptyState('folder', text('No files', 'لا توجد ملفات'), text('Add your first file.', 'أضف ملفك الأول.'),
    ui.button({ label: text('Add file', 'إضافة ملف') }));
  const sections = ui.tabs([
    { value: 'files', label: text('Files', 'الملفات'), count: 0 },
    { value: 'notes', label: text('Notes', 'الملاحظات'), count: 2 },
  ], 'files', noop, { label: text('Sections', 'الأقسام'), panel });
  const views = ui.segmented([
    { value: 'grid', label: text('Grid', 'شبكة') },
    { value: 'list', label: text('List', 'قائمة') },
  ], 'grid', noop, { label: text('View', 'عرض') });
  const picker = ui.trigger({ label: text('Model', 'النموذج'), title: text('Choose model', 'اختر النموذج'), popup: 'dialog' });
  const main = h('main', {},
    ui.pageHeader(text('Projects', 'المشاريع'), text('Component catalog', 'دليل المكونات'), create),
    row(sections, views),
    ui.card(h('div', { class: 'sample-stack' },
      row(ui.iconButton({ icon: 'back', title: text('Back', 'رجوع') }),
        picker,
        ui.chip({ label: 'demo.md', tone: 'accent', onRemove: noop })),
      row(ui.badge(text('Ready', 'جاهز'), 'success'), ui.badge(text('Save failed', 'تعذر الحفظ'), 'danger'), busy),
      ui.field(text('Name', 'الاسم'), name, text('Use a short name.', 'اختر اسمًا قصيرًا.')),
      row(toggle, h('span', {}, text('Show hints', 'عرض التلميحات'))))),
    panel,
    ui.card(ui.modalHeader(text('Delete project?', 'حذف المشروع؟'), noop),
      ui.dialogActions(ui.button({ label: text('Cancel', 'إلغاء') }),
        ui.button({ label: text('Delete', 'حذف'), variant: 'danger' }))));
  document.body.append(main);
  check(getComputedStyle(document.documentElement).getPropertyValue('--motion-distance').trim() === '0', 'Reduced motion');
  const probe = h('div', { class: 'toast' });
  document.body.append(probe);
  const solid = getComputedStyle(probe).backgroundColor;
  document.documentElement.dataset.material = 'glass';
  check(getComputedStyle(probe).backgroundColor !== solid, 'Glass surface');
  delete document.documentElement.dataset.material;
  probe.remove();
  toggle.click();
  check(enabled && toggle.checked, 'Switch callback');
  views.querySelectorAll('button')[1].click();
  check(views.lastElementChild?.getAttribute('aria-checked') === 'true', 'Segment selection');
  check(picker.getAttribute('aria-haspopup') === 'dialog', 'Correct popup semantics');
  check(name.labels?.[0]?.control === name && Boolean(name.getAttribute('aria-describedby')), 'Field semantics');
  const [first, second] = sections.querySelectorAll('button');
  first.focus();
  first.dispatchEvent(new KeyboardEvent('keydown', { key: rtl ? 'ArrowLeft' : 'ArrowRight' }));
  check(document.activeElement === second && panel.getAttribute('aria-labelledby') === second.id, 'Tab arrow');
  second.dispatchEvent(new KeyboardEvent('keydown', { key: 'Home' }));
  check(document.activeElement === first && second.tabIndex === -1, 'Tab focus');
  const close = main.querySelector('.modal-close')!.getBoundingClientRect();
  const title = main.querySelector('.modal-head h2')!.getBoundingClientRect();
  check((rtl ? title.left - close.right : close.left - title.right) >= 4, 'Dialog button spacing');
  const before = getComputedStyle(name).boxShadow;
  name.focus();
  await document.fonts.ready;
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  check(document.activeElement === name && getComputedStyle(name).boxShadow !== before, 'Field focus');
  check(getComputedStyle(sections.children[0]).backgroundColor !== getComputedStyle(sections.children[1]).backgroundColor, 'Tab selection');
  check(Number(getComputedStyle(busy).opacity) < 1, 'Disabled style');
  check((sections.children[0].getBoundingClientRect().left > sections.children[1].getBoundingClientRect().left) === rtl, 'Tab direction');
  for (const el of [main, ...main.querySelectorAll<HTMLElement>('button, input, .card, .empty-state, .chip, .status-badge')]) {
    const r = el.getBoundingClientRect();
    check(r.width > 0 && r.height > 0 && r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight,
      `Outside viewport: ${el.className || el.tagName} ${JSON.stringify(r)}`);
  }
  actionToast(text('Chat deleted.', 'حُذفت الدردشة.'), text('Undo', 'تراجع'), noop, 60_000);
  const notice = document.querySelector('.toast')!.getBoundingClientRect();
  check(main.getBoundingClientRect().bottom <= notice.top && notice.bottom <= innerHeight, 'A notice covers nothing');
  check(document.activeElement === name, 'A notice takes no focus');
  return getComputedStyle(document.body).backgroundColor;
}
