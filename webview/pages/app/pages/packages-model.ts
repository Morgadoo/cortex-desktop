/**
 * What the page of code packages says (V1.8, `openspec/changes/trusted-packages/design.md` D14),
 * without a window: which one state the page is in, what of a repository comes first, and the
 * sentences. "Nothing reported" and "not known" are never the same here.
 */
import type { Doubt, Finding, NotKnown, PackagesReport, RepositoryPackages, UsedPackage } from '../core/generated/ipc';
import { plural } from '../core/plural';

/** After this many days the list is too old for the page to say that all is good. */
export const LIST_IS_OLD = 7;

export type PageState =
  /** No repository, or none with packages. */
  | { kind: 'empty'; repositories: number }
  /** There is nothing to compare with. */
  | { kind: 'noList' }
  | { kind: 'needsYou'; packages: number }
  | { kind: 'notKnown'; repositories: number }
  | { kind: 'oldList'; days: number }
  | { kind: 'fine'; packages: number; repositories: number };

/** Whether something reported asks for a decision: that nobody looks after a package does not. */
export const isSerious = (f: Finding): boolean => f.kind === 'malicious' || f.kind === 'vulnerability' || f.kind === 'unsound';

export const needsPerson = (p: UsedPackage): boolean => p.findings.some(isSerious);

/** The one thing the page begins with: what needs the person, then what is not known, then the list's age. */
export function pageState(report: PackagesReport): PageState {
  const used = report.repositories.filter((r) => r.standing !== 'noPackages');
  if (!used.length) return { kind: 'empty', repositories: report.repositories.length };
  if (report.list.kind === 'missing') return { kind: 'noList' };
  const needing = used.flatMap((r) => r.packages.filter(needsPerson).map((p) => [p.package.ecosystem, p.package.name, p.package.version].join('\n')));
  if (needing.length) return { kind: 'needsYou', packages: new Set(needing).size };
  const notKnown = used.filter((r) => r.notKnown.length || r.packages.some((p) => p.doubts.length)).length;
  if (notKnown) return { kind: 'notKnown', repositories: notKnown };
  if (report.list.days > LIST_IS_OLD) return { kind: 'oldList', days: report.list.days };
  const packages = new Set(used.flatMap((r) => r.packages.map((p) => [p.package.ecosystem, p.package.name].join('\n'))));
  return { kind: 'fine', packages: packages.size, repositories: used.length };
}

export interface Sorted {
  /** Something to decide about, the most serious first. */
  needs: UsedPackage[];
  /** Something to know, and nothing to decide. */
  notes: UsedPackage[];
  doubts: UsedPackage[];
  rest: UsedPackage[];
}

const RANK: Record<Finding['kind'], number> = { malicious: 0, vulnerability: 1, unsound: 2, abandoned: 3, notice: 4 };
const HOW_BAD = { critical: 0, high: 1, medium: 2, low: 3 };
/** Lower is more serious. What is already used in attacks comes before what could be. */
const rank = (f: Finding) => RANK[f.kind] * 100 + (f.usedInAttacks.length ? 0 : 10) + (f.severity ? HOW_BAD[f.severity] : 4);
const weight = (p: UsedPackage) => Math.min(...p.findings.map(rank));

/** A repository's packages by what there is to say of each. */
export function sorted(repository: RepositoryPackages): Sorted {
  const out: Sorted = { needs: [], notes: [], doubts: [], rest: [] };
  for (const p of repository.packages) (needsPerson(p) ? out.needs : p.findings.length ? out.notes : p.doubts.length ? out.doubts : out.rest).push(p);
  // Said also of a package that has something else reported, which its own card says.
  out.doubts.push(...repository.packages.filter((p) => p.findings.length && p.doubts.some((d) => d.why === 'maybeMalicious')));
  out.needs.sort((a, b) => weight(a) - weight(b));
  return out;
}

/** What the most serious thing known of a package means, in everyday words. */
export function meaning(p: UsedPackage): string {
  const worst = [...p.findings].sort((a, b) => rank(a) - rank(b))[0];
  if (!worst) return '';
  switch (worst.kind) {
    case 'malicious':
      return 'This version was made to do harm. Do not run the project until it is replaced.';
    case 'vulnerability':
      if (worst.usedInAttacks.length) return 'This version has a mistake that is already being used in attacks.';
      if (worst.severity === 'critical' || worst.severity === 'high') return 'This version has a serious mistake that others can use to attack.';
      return 'This version has a known mistake that others can use to attack.';
    case 'unsound':
      return 'This version has a mistake that can make a program behave wrongly.';
    case 'abandoned':
      return 'Nobody looks after this package any more. It works, but its mistakes will not be corrected.';
    case 'notice':
      return 'Its authors left a notice about it.';
  }
}

/** Who says that something of a package is already used in attacks; null when nobody does. */
export function attackSource(p: UsedPackage): string | null {
  const by = new Set(p.findings.flatMap((f) => f.usedInAttacks));
  if (by.has('enisa') && by.has('cisa')) return 'Source: the lists of ENISA, the European cybersecurity agency, and CISA, the American one.';
  if (by.has('enisa')) return 'Source: the list of ENISA, the European cybersecurity agency.';
  if (by.has('cisa')) return 'Source: the list of CISA, the American cybersecurity agency.';
  return null;
}

/** What corrects a package, or that nothing does yet where its badge does not say so. */
export function correctionText(p: UsedPackage): string | null {
  if (p.correctedBy) return `Version ${p.correctedBy} corrects it.`;
  return badgeOf(p).label === 'Used in attacks' ? 'No correction yet' : null;
}

/** The word on a package's badge, with its tone. */
export function badgeOf(p: UsedPackage): { label: string; tone: 'danger' | 'warning' | 'neutral' } {
  const kinds = new Set(p.findings.map((f) => f.kind));
  if (kinds.has('malicious')) return { label: 'Harmful', tone: 'danger' };
  if (attackSource(p)) return { label: 'Used in attacks', tone: 'danger' };
  if (needsPerson(p)) return { label: p.correctedBy ? 'Update it' : 'No correction yet', tone: 'warning' };
  return { label: 'Good to know', tone: 'neutral' };
}

/** Whether the name can go into a request to the assistant: one that a registry would take, and nothing else. */
export const isPlainName = (name: string): boolean => /^(@[a-z0-9._~-]+\/)?[a-z0-9._~-]+$/i.test(name) && name.length <= 214;

/** What the assistant is asked, as the catalogue has it; null when there is nothing it could do. */
export function replacement(p: UsedPackage): string | null {
  const { name, version } = p.package;
  if (!isPlainName(name) || !version || !isPlainName(version.replace(/[+!]/g, ''))) return null;
  if (p.correctedBy) return `Update ${name} from ${version} to ${p.correctedBy} and check that the project still works`;
  if (p.findings.some((f) => f.kind === 'malicious')) return `Remove ${name} ${version} from the project, because this version is harmful, and use something else in its place`;
  return null;
}

export function doubtText(d: Doubt): string {
  switch (d.why) {
    case 'notFromRegistry':
      return 'It does not come from a public registry, so no list has it.';
    case 'versionNotKnown':
      return 'The project does not say which version it uses.';
    case 'reportNotUnderstood':
      return 'There is a report about it that does not say clearly which versions it is about.';
    case 'maybeMalicious':
      return 'Some versions of it were reported as made to do harm, and Cortex could not tell whether this is one of them.';
  }
}

const LANGUAGE = { npm: 'JavaScript', pypi: 'Python', crates: 'Rust' };

/** Why something of a repository is not known; the file is said beside it. */
export function whyText({ why }: NotKnown): string {
  switch (why.kind) {
    case 'unread':
      if (why.reason === 'damaged') return 'The file is damaged.';
      if (why.reason === 'unknownLayout') return 'The file is of a kind that Cortex does not know yet.';
      return 'The file is too large to read.';
    case 'leftOut':
      if (why.gap.kind === 'whatTheyBring') return 'It lists what the project chose, and not what those packages bring with them.';
      if (why.gap.kind === 'otherFile') return `It sends to another file, ${why.gap.name}, which was not read.`;
      return `Line ${why.gap.line} says something that Cortex does not follow.`;
    case 'noLockfile':
      return `It asks for ${LANGUAGE[why.ecosystem]} packages, and no file says which versions are used.`;
    case 'otherTool':
      return 'It is from a tool whose files Cortex does not read yet.';
    case 'isLink':
      return 'The file is a link to another place, and Cortex does not follow it.';
    case 'cannotOpen':
      return 'The file could not be opened.';
    case 'folderGone':
      return 'The folder is not where it was.';
    case 'notAllSearched':
      return 'The repository is very large, so not all of it was looked at.';
  }
}

/** One line about a repository, for the project's page. */
export function repositoryLine(report: PackagesReport, repoId: string): string | null {
  const repository = report.repositories.find((r) => r.repoId === repoId);
  if (!repository || repository.standing === 'noPackages') return null;
  const state = pageState({ ...report, repositories: [repository] });
  switch (state.kind) {
    case 'needsYou':
      return plural(state.packages, { one: 'One package needs you', other: '{0} packages need you' });
    case 'notKnown':
      return 'Some of its packages could not be checked';
    case 'noList':
      return 'Its packages were not compared with any list';
    case 'oldList':
      return plural(state.days, { one: 'Nothing reported, in a list that is {0} day old', other: 'Nothing reported, in a list that is {0} days old' });
    case 'fine':
      return plural(state.packages, { one: 'One package, and nothing reported', other: '{0} packages, and nothing reported' });
    case 'empty':
      return null;
  }
}
