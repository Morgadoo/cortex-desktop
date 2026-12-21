import { reported } from '../core/call';
export type { Section } from './dialog';

export async function openSettings(...args: Parameters<typeof import('./dialog').openSettings>): Promise<void> {
  const { openSettings } = await reported(import('./dialog'));
  return openSettings(...args);
}
