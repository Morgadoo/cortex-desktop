/** Only for saving provider settings. A key check or a model request can fail independently. */
export const PROVIDER_SAVE_MESSAGE = {
  'default-keychain-missing': 'Cortex could not find a default keychain. In your system’s password manager, create or choose a keychain, set it as the default, unlock it and try again.',
  'keychain-unavailable': 'Cortex cannot access your system’s keychain. Make sure it is running and unlocked, then try again.',
  'data-key-missing': 'The key that opens your encrypted data is not in your system’s keychain. Unlock your password manager, or restore the keychain from a backup, then try again.',
  'data-key-wrong': 'The key in your system’s keychain does not open your encrypted data. Restore the keychain you used before, then try again.',
  'key-needs-https': 'Enter an HTTPS address, or use HTTP on this computer.',
  'save-failed': 'Could not save these settings. Try again.',
};

export type ProviderSaveFailure = keyof typeof PROVIDER_SAVE_MESSAGE;

export const MODEL_REFRESH_FAILED = 'Settings saved, but the model list could not be refreshed.';

const CODES = new Set(Object.keys(PROVIDER_SAVE_MESSAGE));

/** Accept only the codes sent by provider_key_error. Never show a raw diagnostic or URL. */
export function providerSaveFailure(error: unknown): ProviderSaveFailure {
  const code = typeof error === 'string' ? error.replace(/^Error:\s*/, '') : error instanceof Error ? error.message : null;
  return code !== null && CODES.has(code) ? (code as ProviderSaveFailure) : 'save-failed';
}

export function providerSaveMessage(error: unknown): string {
  return PROVIDER_SAVE_MESSAGE[providerSaveFailure(error)];
}

/** Said when saving another address left a service without its key, which stays with the server it was given for. */
export function keyLeft(had: boolean, has: boolean): string | null {
  return had && !has ? 'The saved key was for the other address, so it was removed. If this one needs a key, enter it here.' : null;
}
