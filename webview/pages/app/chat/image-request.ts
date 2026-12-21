import { blockedSentence } from '../core/privado';
import { h } from '../ui/h';
import { button } from '../ui/ui';

/** A check belongs to one visit. A new visit can start immediately, even if IPC is slow. */
export class ImageCheck {
  private pending = false;

  async allow(image: boolean, read: () => Promise<{ imageModel: string | null }>, current: () => boolean, setup: () => void): Promise<boolean> {
    if (!image) return true;
    if (this.pending) return false;
    this.pending = true;
    try {
      const media = await read().catch(() => null);
      if (!current()) return false;
      if (media?.imageModel?.trim()) return true;
      setup();
      return false;
    } finally {
      this.pending = false;
    }
  }
}

type ImageProblem = 'private' | 'reference' | 'unavailable' | 'failed';

function failure(raw: string): ImageProblem {
  if (blockedSentence(raw) || /^(Not sent: )?Private\b/i.test(raw) || /blocked by Private\b/i.test(raw)) return 'private';
  if (/^(No image was attached|There is no image at |The reference must be an image)/.test(raw)) return 'reference';
  if (/IMAGE_SERVICE_UNAVAILABLE|File Not Found|No provider that makes images is set up/i.test(raw)) return 'unavailable';
  return 'failed';
}

/** Only use workspace image receipts for previews. Provider output is never UI text. */
export function imageResult(output: string | null, error: boolean) {
  const empty = { files: [] as string[], artifacts: [] as string[], problem: failure(output ?? '') };
  if (!output || error) return empty;
  try {
    const data = JSON.parse(output);
    const files: unknown = data?.files?.length ? data.files : [data?.file];
    if (!Array.isArray(files) || !files.every((file) => typeof file === 'string' && /^images\/[\w.-]+\.(png|jpe?g|gif|webp)$/i.test(file))) return empty;
    const artifacts: string[] = Array.isArray(data.artifacts) && data.artifacts.length === files.length && data.artifacts.every((id: unknown) => typeof id === 'string') ? data.artifacts : [];
    const problem = Array.isArray(data.failed) && data.failed.length ? failure(data.failed.join(' ')) : null;
    return { files: files as string[], artifacts, problem };
  } catch {
    return empty;
  }
}

/** Only service failures can be addressed by choosing another image model. */
export function imageFailureNotice(problem: ImageProblem, openModel: () => void) {
  const message =
    problem === 'private' ? 'Private keeps it on this computer' : problem === 'reference' ? 'Attach the reference image again.' : problem === 'unavailable' ? 'The image service or model is unavailable.' : 'The image could not be made.';
  const notice: HTMLElement[] = [h('p', { class: 'run-stderr' }, message)];
  if (problem === 'unavailable' || problem === 'failed') notice.push(button({ variant: 'link', label: 'Image model', onClick: openModel }));
  return notice;
}
