/**
 * "Code packages" (V1.8): what each repository uses that others made, and whether something is
 * reported against it. The page begins with one sentence that says whether anything needs the
 * person (`packages-model.ts`), then what does, each with one next step. Everything is read and
 * compared on this computer. Names, versions and the words of a report come from strangers: they
 * are only ever text, and none of a report's words goes to a model.
 */
import { newTask } from '../chat/code-tasks';
import { loadCodeTasks } from '../chat/code-status';
import { refreshConversations } from '../chat/send';
import { invoke, reportError } from '../core/call';
import type { PackagesReport, RepositoryPackages, UsedPackage } from '../core/generated/ipc';
import { translate } from '../core/i18n';
import { formatNumber, shortDate } from '../core/locale';
import { plural } from '../core/plural';
import { showAdvanced } from '../core/prefs';
import { repoLabel } from '../core/repo-label';
import { navigate, state } from '../core/state';
import { activity } from '../ui/activity';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { badge, button, emptyState, pageHeader } from '../ui/ui';
import { attackSource, badgeOf, doubtText, meaning, pageState, replacement, repositoryLine, sorted, whyText } from './packages-model';

/** Packages with nothing to say that are drawn when their list is opened; a large project has thousands. */
const SHOWN = 300;

export const packagesReport = () => invoke<PackagesReport>('chat_packages_report');

/** A name or a version, as a stranger wrote it. */
const written = (text: string) => h('bdi', { class: 'no-translate', dir: 'auto' }, text);

const said = (ic: string, tone: string, title: string, ...body: (string | null)[]) =>
  h('section', { class: `package-state ${tone}`, role: 'status' }, icon(ic, 22), h('div', {}, h('h2', {}, title), ...body.filter((line) => line !== null).map((line) => h('p', { class: 'muted' }, line))));

const NEWER = 'A newer list comes with each new version of Cortex.';

function stateLine(report: PackagesReport): HTMLElement {
  const now = pageState(report);
  const list = report.list.kind === 'ready' ? `Compared on this computer with the list of ${shortDate(report.list.info.date)}.` : null;
  switch (now.kind) {
    case 'needsYou':
      return said('hand', 'needs', plural(now.packages, { one: 'One package needs you', other: '{0} packages need you' }), list);
    case 'notKnown':
      return said(
        'search',
        'unsure',
        plural(now.repositories, { one: 'One repository could not be checked completely', other: '{0} repositories could not be checked completely' }),
        'Nothing is reported against what could be checked.',
        list
      );
    case 'oldList':
      return said('clock', 'unsure', plural(now.days, { one: 'The list is {0} day old', other: 'The list is {0} days old' }), 'Nothing in it is reported against your packages, but it does not know what was found since.', NEWER);
    case 'noList':
      return said('search', 'unsure', 'There is no list to compare with', 'The packages are below, but nobody can say yet whether something is reported against them.', NEWER);
    case 'fine':
      return said('check', 'fine', 'All good', plural(now.packages, { one: 'One package, and nothing is reported against it.', other: '{0} packages, and nothing is reported against them.' }), list);
    case 'empty':
      return said('outputs', 'unsure', 'No packages yet');
  }
}

export class PackagesPage {
  readonly key = 'page:packages';
  readonly el = h('div', { class: 'page packages-page' });
  private body = h('div', { class: 'packages-body', 'aria-live': 'polite' });
  private report: PackagesReport | null = null;
  private again = button({ icon: 'retry', label: 'Look again', onClick: () => void this.load() });
  private gone = false;

  constructor() {
    this.el.append(pageHeader('Code packages', 'What your repositories use that others made, and what is known against it.', this.again), this.body);
    void this.load();
  }

  update() {}

  dispose() {
    this.gone = true;
  }

  private async load() {
    this.again.disabled = true;
    // A first look can take seconds; a later one leaves what is there until it ends.
    if (!this.report) clear(this.body, h('p', { class: 'muted packages-wait' }, activity('task'), 'Reading your repositories…'));
    try {
      const report = await packagesReport();
      if (!state.repos.length && report.repositories.length) await loadCodeTasks();
      if (this.gone) return;
      this.report = report;
      this.draw(report);
    } catch (e) {
      if (this.gone) return;
      reportError(e);
      if (!this.report) clear(this.body, emptyState('search', 'The packages could not be read', 'Your repositories were not changed.', button({ label: 'Try again', onClick: () => void this.load() })));
    } finally {
      this.again.disabled = false;
      this.el.dispatchEvent(new Event('list-ready'));
    }
  }

  private draw(report: PackagesReport) {
    const used = report.repositories.filter((r) => r.standing !== 'noPackages');
    if (!used.length) {
      const some = report.repositories.length > 0;
      clear(
        this.body,
        emptyState(
          'outputs',
          'No packages yet',
          some ? 'None of your repositories uses JavaScript, Python or Rust packages. Other languages are not looked at yet.' : 'The packages of a repository appear here once you add one to Code.',
          button({ variant: some ? 'secondary' : 'primary', label: 'Open Code', onClick: () => navigate({ kind: 'home', code: true }) })
        )
      );
      return;
    }
    // Those with something to say first; the rest in the order they were added.
    const order = { reported: 0, notKnown: 1, nothingReported: 2, noPackages: 3 };
    used.sort((a, b) => order[a.standing] - order[b.standing]);
    clear(this.body, stateLine(report), ...used.map((r) => this.repository(report, r)));
  }

  private repository(report: PackagesReport, r: RepositoryPackages): HTMLElement {
    const repo = state.repos.find((item) => item.id === r.repoId);
    const label = repo ? repoLabel(repo, state.projects, state.repos) : { name: r.name, icon: '' };
    const { needs, notes, doubts, rest } = sorted(r);
    const unsure = r.notKnown.length + doubts.length;
    return h(
      'section',
      { class: 'card package-repository' },
      h('h2', {}, projectIcon(label.icon, 20), written(label.name)),
      h('p', { class: 'muted' }, repositoryLine(report, r.repoId) ?? ''),
      needs.map((p) => this.reported(r, p)),
      // Nothing to decide about these, and a large project has many: one line until somebody opens it.
      notes.length
        ? h(
            'details',
            { class: 'package-fold' },
            h('summary', {}, plural(notes.length, { one: 'One package to know about, with nothing to decide', other: '{0} packages to know about, with nothing to decide' })),
            notes.map((p) => this.reported(r, p))
          )
        : null,
      unsure
        ? h(
            'details',
            { class: 'package-fold' },
            h('summary', {}, plural(unsure, { one: 'One thing is not known', other: '{0} things are not known' })),
            h(
              'ul',
              {},
              r.notKnown.map((n) => h('li', {}, n.file ? h('strong', {}, written(n.file)) : null, h('span', {}, whyText(n)))),
              doubts.map((p) => h('li', {}, h('strong', {}, written(named(p))), h('span', {}, doubtText(p.doubts[0]!))))
            )
          )
        : null,
      rest.length ? this.rest(rest, report.list.kind === 'ready') : null
    );
  }

  /** The packages with nothing to say, drawn only when somebody opens them. */
  private rest(packages: UsedPackage[], compared: boolean): HTMLElement {
    const list = h('ul', {});
    const fold = h(
      'details',
      { class: 'package-fold' },
      h('summary', {}, compared ? plural(packages.length, { one: 'One package with nothing reported', other: '{0} packages with nothing reported' }) : plural(packages.length, { one: 'One package', other: '{0} packages' })),
      list
    );
    fold.addEventListener('toggle', () => {
      if (!fold.open || list.childElementCount) return;
      list.append(...packages.slice(0, SHOWN).map((p) => h('li', {}, written(named(p)), h('span', { class: 'muted' }, broughtBy(p)))));
      if (packages.length > SHOWN) list.append(h('li', { class: 'muted' }, `And ${formatNumber(packages.length - SHOWN)} more.`));
    });
    return fold;
  }

  /** A package that something is reported against: what it means, and the one next step. */
  private reported(r: RepositoryPackages, p: UsedPackage): HTMLElement {
    const mark = badgeOf(p);
    const repo = state.repos.find((item) => item.id === r.repoId);
    const task = repo ? replacement(p) : null;
    const refresh = async () => {
      await loadCodeTasks();
      await refreshConversations();
    };
    return h(
      'article',
      { class: 'package-row' },
      h(
        'div',
        { class: 'package-text' },
        h('div', { class: 'package-name' }, h('strong', {}, written(named(p))), badge(mark.label, mark.tone)),
        h('p', {}, meaning(p)),
        attackSource(p) ? h('p', { class: 'muted' }, attackSource(p)) : null,
        p.correctedBy ? h('p', { class: 'muted' }, `Version ${p.correctedBy} corrects it.`) : null,
        h('p', { class: 'muted' }, broughtBy(p)),
        showAdvanced.get() ? this.details(p) : null
      ),
      // It opens the ordinary dialog of a new task: nothing starts, or changes, before the person says so.
      task && repo ? button({ variant: mark.tone === 'neutral' ? 'secondary' : 'primary', size: 'sm', label: p.correctedBy ? 'Update it…' : 'Replace it…', onClick: () => void newTask(repo, refresh, translate(task) ?? task) }) : null
    );
  }

  /** The reports as they are, for those who look them up. */
  private details(p: UsedPackage): HTMLElement {
    return h(
      'details',
      { class: 'package-fold' },
      h('summary', {}, 'Reports'),
      h(
        'ul',
        {},
        p.findings.map((f) =>
          h(
            'li',
            {},
            h(
              'span',
              {},
              f.ids.flatMap((id, i) => [i ? ', ' : '', h('a', { class: 'no-translate', href: `https://osv.dev/vulnerability/${encodeURIComponent(id)}`, target: '_blank', rel: 'noopener noreferrer' }, id)])
            ),
            f.summary ? written(f.summary) : null
          )
        ),
        p.files.map((file) => h('li', { class: 'muted' }, written(file)))
      )
    );
  }
}

const named = (p: UsedPackage) => [p.package.name, p.package.version].filter(Boolean).join(' ');

const broughtBy = (p: UsedPackage) => (p.package.chosen === null ? '' : p.package.chosen ? 'The project chose it.' : 'Another package brought it.');
