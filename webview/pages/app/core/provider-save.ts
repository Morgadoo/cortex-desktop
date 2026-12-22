/** Only for saving provider settings. A key check or a model request can fail independently. */
export const PROVIDER_SAVE_MESSAGE = {
  'default-keychain-missing': 'Cortex could not find a default keychain. In your system’s password manager, create or choose a keychain, set it as the default, unlock it and try again.',
  'keychain-unavailable': 'Cortex cannot access your system’s keychain. Make sure it is running and unlocked, then try again.',
  'save-failed': 'Could not save these settings. Try again.',
};

export type ProviderSaveFailure = keyof typeof PROVIDER_SAVE_MESSAGE;

export const MODEL_REFRESH_FAILED = 'Settings saved, but the model list could not be refreshed.';

/** Accept only the codes sent by provider_key_error. Never show a raw diagnostic or URL. */
export function providerSaveFailure(error: unknown): ProviderSaveFailure {
  const code = typeof error === 'string' ? error.replace(/^Error:\s*/, '') : error instanceof Error ? error.message : null;
  return code === 'default-keychain-missing' || code === 'keychain-unavailable' ? code : 'save-failed';
}

export function providerSaveMessage(error: unknown): string {
  return PROVIDER_SAVE_MESSAGE[providerSaveFailure(error)];
}
