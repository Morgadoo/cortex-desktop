/**
 * What a failed reply offers when another model can answer it (change `blocked-model`): which
 * failures, and which models. No window code here, so it is unit-tested; the picker
 * (`composer/pickers.ts`) draws it.
 */
import type { ModelView, ProfilesView } from '../core/generated/ipc';
import { errorKind, providerError } from './error-text';
import { runsHere } from './composer/private-answer';

/** The app's sentences for failures of one model or service, which another model does not share. */
const ANOTHER_MODEL: readonly string[] = [
  'The provider account is out of credit.',
  'The provider is limiting requests; wait a moment and continue.',
  'The provider has no access to this model right now.',
  'This account is not allowed to use this model; pick another model.',
  'The provider does not offer this model in your country or region.',
  'The provider’s service is having trouble; wait a moment and continue.',
];

/** The same for a model on this computer. The card says to continue first: it can be started again. */
const AGAIN_FIRST: readonly string[] = [
  'The model on this computer stopped. Press Continue to start it again; if it keeps stopping, pick a smaller model.',
  'The model on this computer did not start. Press Continue to try again; if it still does not start, pick a smaller model.',
  'The model server on this computer is not answering. Check that it is running, then press Continue.',
  'The model on this computer could not answer this request. Press Continue to try again, or pick another model.',
];

/** Whether the main action after `error` is to go on with the same model. */
export function continuesFirst(error: string): boolean {
  const provider = providerError(error);
  // No connection: another model would not answer either, and the card says to press Continue.
  return provider ? AGAIN_FIRST.includes(provider.said) : errorKind(error) === 'offline';
}

/** Whether another model may answer the reply that failed with `error`. */
export function offersAnotherModel(error: string): boolean {
  const provider = providerError(error);
  if (provider) return [...ANOTHER_MODEL, ...AGAIN_FIRST].includes(provider.said);
  // No answer at all, or a service too busy to give one.
  const kind = errorKind(error);
  return kind === 'offline' || kind === 'busy';
}

/** External agents keep their own conversation, so they cannot go on with this one's work. */
const AGENTS = /^(acp|agentcli)\//;

export interface Recovery {
  /** The models that just failed, to mark. */
  failed: ModelView[];
  /** The ones the person set up: what the profiles use, the default, those on this computer. */
  yours: ModelView[];
  /** Every other one. */
  more: ModelView[];
}

export function recoveryModels(input: { models: readonly ModelView[]; view: ProfilesView | null; confidential: boolean; failed: readonly string[]; defaultModel: string | null }): Recovery {
  const { models, view, failed } = input;
  // When Private cannot be read, it counts as on.
  const hereOnly = input.confidential || !view || view.settings.private;
  const here = (reference: string) => (view ? runsHere(view, reference) : reference.startsWith('local/'));
  const configured = new Set<string | null>([input.defaultModel, ...(view ? [...view.cloud, ...view.local].map((c) => c.reference) : []), ...(view?.localModels ?? []).map((m) => m.reference)]);
  const down = new Set(models.filter((m) => failed.includes(m.reference)).map((m) => m.vendor));
  const offered = models
    .filter((m) => !failed.includes(m.reference) && !AGENTS.test(m.reference) && (!hereOnly || here(m.reference)))
    // Another service first: an empty account or a service in trouble takes its other models too.
    .sort((a, b) => Number(down.has(a.vendor)) - Number(down.has(b.vendor)));
  return {
    failed: models.filter((m) => failed.includes(m.reference)),
    yours: offered.filter((m) => configured.has(m.reference)),
    more: offered.filter((m) => !configured.has(m.reference)),
  };
}
