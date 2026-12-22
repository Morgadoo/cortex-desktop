/**
 * The files of one recent routine run, revealed in place on Today (R6.20b). Each row keeps its own
 * click and Report button; a disclosure beside it lists what that run made, read only when asked.
 * What is expanded, and the control that opened something, belong to one history entry, so Back
 * returns to the same button and another visit starts clean. `today-results-model.ts` has the rules.
 */
import { state } from '../core/state';
import { h } from '../ui/h';
import type { ActivityRow } from './activity-model';
import { MISSING_RESULT, openRecordedTarget, PRIVATE_RESULT, readRecordedResult } from './recorded-navigation';
import { recordedOutputsFor, type RecordedIdentity, type RoutineOutputView } from './recorded-results-model';
import { outputKey, recordedItem, resultStrip } from './result-strip';
import { ReturnFocus } from './return-focus';
import {
  activateTodayResult,
  clearTodayResultReturn,
  collapseTodayResults,
  expandTodayResults,
  findTodayRoutineRow,
  sameTodayRoutineIdentity,
  TODAY_TOGGLE_KEY,
  todayRecordedOutputViews,
  todayResultFocusKey,
  TodayResultReadTracker,
  type TodayResultReturnTarget,
  TodayResultsVisitStore,
  todayRoutineIdentity,
  todayRoutineIdentityKey,
} from './today-results-model';

const visits = new TodayResultsVisitStore();

type Loaded = { status: 'loading' } | { status: 'private' } | { status: 'missing' } | { status: 'ready'; views: RoutineOutputView[] };

/** A confidential chat's row has no title; its files are not offered here either. */
function identityOf(row: ActivityRow): RecordedIdentity | null {
  return row.title === null ? null : todayRoutineIdentity(row);
}

export class TodayResults {
  private entry = state.view;
  private visit = state.visit;
  private now = visits.get(this.entry);
  private reads = new TodayResultReadTracker();
  /** What the expanded run's read gave; `null` before it starts. */
  private loaded: Loaded | null = null;
  private rows: readonly ActivityRow[] = [];
  private back = this.returnFocus();

  constructor(
    private root: HTMLElement,
    private redraw: () => void
  ) {}

  dispose() {
    this.back.stop();
    this.forget();
  }

  /** Before a redraw: follow the history entry, and say which control has the focus. */
  before(rows: readonly ActivityRow[]): TodayResultReturnTarget | null {
    const sameVisit = this.visit === state.visit;
    if (!sameVisit) {
      this.back.stop();
      this.forget();
      this.entry = state.view;
      this.visit = state.visit;
      this.now = visits.get(this.entry);
      this.back = this.returnFocus();
    }
    this.rows = rows;
    const row = this.expandedRow();
    if (!row) this.forget();
    else if (!this.loaded) this.read(this.now.expanded!);
    return sameVisit ? this.focused() : null;
  }

  /** After a redraw: give the focus back to the control that had it, or to the one Back wants. */
  after(focused: TodayResultReturnTarget | null) {
    if (focused) {
      this.back.stop();
      this.focus(focused, true);
    } else this.back.drawn();
  }

  /** Wraps a row with its disclosure, or leaves it as it is when its run was not recorded. */
  wrap(row: ActivityRow, line: (beforeOpen?: (key: string) => void) => HTMLElement): HTMLElement {
    const identity = identityOf(row);
    if (!identity || findTodayRoutineRow(this.rows, identity) !== row) return line();
    const expanded = sameTodayRoutineIdentity(this.now.expanded, identity);
    return h(
      'div',
      { class: 'today-result', 'data-today-result': todayRoutineIdentityKey(identity) },
      line((key) => this.opening(identity, key)),
      h(
        'button',
        {
          class: 'btn btn-ghost btn-sm today-more',
          'aria-expanded': String(expanded),
          'aria-label': `More results: ${row.title}`,
          'data-result-key': TODAY_TOGGLE_KEY,
          on: { click: () => this.toggle(identity, expanded) },
        },
        'More results'
      ),
      expanded ? h('div', { class: 'today-outputs' }, this.outputs(identity)) : null
    );
  }

  private outputs(identity: RecordedIdentity): (HTMLElement | null)[] {
    const loaded = this.loaded;
    if (!loaded || loaded.status === 'loading') return [h('span', { class: 'muted', role: 'status' }, 'Loading results…')];
    if (loaded.status === 'private') return [h('span', { class: 'muted', role: 'status' }, PRIVATE_RESULT)];
    if (loaded.status === 'missing')
      return [
        h('span', { class: 'muted', role: 'status' }, MISSING_RESULT),
        // The report is written just after the run ends, so asking again can find it.
        h('button', { class: 'result-chip', 'data-result-key': 'retry', on: { click: () => this.retry() } }, 'Try again'),
      ];
    return [resultStrip(loaded.views.map((view) => recordedItem(view, () => this.open(identity, view)))), loaded.views.length === 1 ? h('span', { class: 'muted' }, 'This run made no other files.') : null];
  }

  private expandedRow(): ActivityRow | null {
    const row = findTodayRoutineRow(this.rows, this.now.expanded);
    return row && identityOf(row) ? row : null;
  }

  private keep(next: typeof this.now) {
    this.now = next;
    visits.set(this.entry, next);
  }

  private forget() {
    this.reads.cancel();
    this.loaded = null;
  }

  private toggle(identity: RecordedIdentity, expanded: boolean) {
    this.forget();
    this.keep(expanded ? collapseTodayResults() : expandTodayResults(identity));
    this.redraw();
  }

  private retry() {
    this.forget();
    this.redraw();
  }

  private read(identity: RecordedIdentity) {
    const token = this.reads.begin(identity, this.visit);
    this.loaded = { status: 'loading' };
    void readRecordedResult(identity).then((result) => {
      if (!this.reads.isCurrent(token, identity, state.visit)) return;
      this.reads.finish(token);
      const views = todayRecordedOutputViews(recordedOutputsFor(result, identity));
      this.loaded = views ? { status: 'ready', views } : result?.kind === 'private' ? { status: 'private' } : { status: 'missing' };
      this.redraw();
    });
  }

  /** Remember where Back returns to, just before something opens. */
  private opening(identity: RecordedIdentity, key: string) {
    this.back.stop();
    this.keep(activateTodayResult(this.now, identity, key));
  }

  private open(identity: RecordedIdentity, view: RoutineOutputView) {
    const { artifactId, versionId, report } = view.output;
    this.opening(identity, outputKey(view));
    void openRecordedTarget({ ...identity, artifactId, versionId, report });
  }

  // --- focus ---------------------------------------------------------------------------------

  private returnFocus(): ReturnFocus<TodayResultReturnTarget> {
    return new ReturnFocus(
      this.now.returnTarget,
      (target) => {
        // One of the expanded run's files: its read redraws when it ends.
        const waits = this.loaded?.status === 'loading' && sameTodayRoutineIdentity(this.now.expanded, target.identity);
        if (waits && !this.controls(target).some((el) => el.dataset.resultKey === target.resultKey)) return false;
        this.focus(target, false);
        return true;
      },
      () => this.keep(clearTodayResultReturn(this.now))
    );
  }

  /** The focusable controls of one run's row, by its identity and never by its position. */
  private controls(target: TodayResultReturnTarget): HTMLElement[] {
    const row = this.root.querySelector(`[data-today-result="${CSS.escape(todayRoutineIdentityKey(target.identity))}"]`);
    return row ? [...row.querySelectorAll<HTMLElement>('[data-result-key]')] : [];
  }

  private focus(target: TodayResultReturnTarget, preventScroll: boolean) {
    const controls = this.controls(target);
    const key = todayResultFocusKey(
      target.resultKey,
      controls.map((el) => el.dataset.resultKey!)
    );
    controls.find((el) => el.dataset.resultKey === key)?.focus({ preventScroll });
  }

  private focused(): TodayResultReturnTarget | null {
    const active = document.activeElement;
    if (!(active instanceof HTMLElement) || !this.root.contains(active) || !active.dataset.resultKey) return null;
    const row = active.closest<HTMLElement>('[data-today-result]')?.dataset.todayResult;
    const identity = this.rows.map(identityOf).find((each) => each && todayRoutineIdentityKey(each) === row);
    return identity ? { identity, resultKey: active.dataset.resultKey } : null;
  }
}
