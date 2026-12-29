/**
 * The first dictation needs a model on this computer. It is hundreds of megabytes, so nothing is
 * fetched until the person has read its size and agreed.
 */
export interface SpeechDownload {
  models: { id: string; kind: string; installed: boolean; sizeMb: number }[];
  /** The model for this computer, by id. */
  pick(): Promise<string>;
  ask(sizeMb: number): Promise<boolean>;
  download(id: string): Promise<void>;
}

/** Whether dictation can go on: a model is here, or was just downloaded. */
export async function readySpeechModel({ models, pick, ask, download }: SpeechDownload): Promise<boolean> {
  if (models.some((m) => m.kind === 'speech' && m.installed)) return true;
  const id = await pick();
  if (!(await ask(models.find((m) => m.id === id)?.sizeMb ?? 0))) return false;
  await download(id);
  return true;
}
