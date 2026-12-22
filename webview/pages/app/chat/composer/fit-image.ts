/** Prepare only a local copy. No file paths, uploads or model calls. */
import { blobToBase64 } from '../../core/format';
import { imageHeader, IMAGE_TYPES } from './image-header';

const MIB = 1024 * 1024;
const LIMIT = 8 * MIB;
const EDGE = 2560;

type Size = { width: number; height: number };
type Encode = (width: number, height: number, type: string) => Promise<Blob | null>;

export async function fitStill(file: Blob, { width, height }: Size, encode: Encode): Promise<Blob> {
  const longest = Math.max(width, height);
  if (longest <= EDGE && file.size <= 4 * MIB) return file;
  // Keep screenshots lossless and never flatten transparency onto a black background.
  const type = file.type === 'image/jpeg' ? 'image/jpeg' : 'image/png';
  let scale = Math.min(1, EDGE / longest);
  for (let attempt = 0; attempt < 5; attempt++) {
    const copy = await encode(Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale)), type);
    if (!copy?.size || copy.type !== type) break;
    if (copy.size <= LIMIT) return copy.size < file.size ? copy : file;
    scale *= Math.min(0.85, Math.sqrt(LIMIT / copy.size) * 0.94);
  }
  if (file.size <= LIMIT) return file;
  throw new Error();
}

async function prepare(file: File) {
  if (!file.size || file.size > 64 * MIB) throw new RangeError();
  const header = imageHeader(await file.arrayBuffer(), file.type);
  if (header.animated && file.size > LIMIT) throw new RangeError();
  // Default bitmap orientation applies EXIF before measuring or drawing a rotated photo.
  const bitmap = await createImageBitmap(file);
  const canvas = document.createElement('canvas');
  try {
    if (bitmap.width * bitmap.height !== header.width * header.height) throw new Error();
    const copy = header.animated
      ? file
      : await fitStill(file, bitmap, async (width, height, type) => {
          canvas.width = width;
          canvas.height = height;
          const context = canvas.getContext('2d');
          if (!context) throw new Error();
          context.imageSmoothingQuality = 'high';
          context.drawImage(bitmap, 0, 0, width, height);
          return new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, type, 0.92));
        });
    return { image: { mediaType: copy.type, data: await blobToBase64(copy) }, optimized: copy !== file };
  } finally {
    bitmap.close();
    canvas.width = canvas.height = 0;
  }
}

export interface ImageDraft {
  image?: { mediaType: string; data: string };
  imageState?: 'preparing' | 'failed' | 'optimized';
}

// Even simultaneous paste and drop events decode one image at a time.
let last = Promise.resolve();
export function prepareImage(file: File, draft: ImageDraft, present: () => boolean, read = prepare) {
  draft.imageState = 'preparing';
  last = last.then(async () => {
    if (!present()) return;
    try {
      const result = await read(file);
      if (!present()) return;
      draft.image = result.image;
      draft.imageState = result.optimized ? 'optimized' : undefined;
    } catch {
      if (present()) draft.imageState = 'failed';
    }
  });
  return last;
}

/** Includes recent files and video frames. Do not start a conversation for an invalid draft. */
export function imageIssue(files: readonly ImageDraft[]) {
  let count = 0;
  for (const { image, imageState } of files) {
    if (imageState === 'failed' || imageState === 'preparing') return imageState;
    if (!image) continue;
    if (++count > 6) return 'count';
    const { data, mediaType } = image;
    const padding = data.endsWith('==') ? 2 : data.endsWith('=') ? 1 : 0;
    if (!IMAGE_TYPES.includes(mediaType) || !data.length || data.length % 4 || (data.length / 4) * 3 - padding > LIMIT) return 'failed';
  }
  return null;
}
