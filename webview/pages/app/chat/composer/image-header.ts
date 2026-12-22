/** Check allocation bounds before asking the platform decoder to allocate a bitmap. */
export const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];

function dimensions(width: number, height: number, animated = false) {
  if (!width || !height || Math.max(width, height) > 32768 || width * height > 48_000_000) throw new RangeError();
  return { width, height, animated };
}

function jpeg(d: DataView) {
  if (d.getUint16(0) !== 0xffd8) throw new Error();
  let i = 2;
  while (i < d.byteLength && d.getUint8(i++) === 0xff) {
    while (d.getUint8(i) === 0xff) i++;
    const marker = d.getUint8(i++);
    if (marker === 0xda || marker === 0xd9) break;
    const length = d.getUint16(i);
    if (length < 2 || i + length > d.byteLength) break;
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) return dimensions(d.getUint16(i + 5), d.getUint16(i + 3));
    i += length;
  }
  throw new Error();
}

function png(d: DataView) {
  if (d.getUint32(0) !== 0x89504e47 || d.getUint32(4) !== 0x0d0a1a0a || d.getUint32(12) !== 0x49484452) throw new Error();
  // An APNG animation control chunk precedes the first IDAT. Never inspect compressed pixels.
  for (let i = 8; i + 12 <= d.byteLength; i += 12 + d.getUint32(i)) {
    const chunk = d.getUint32(i + 4);
    if (chunk === 0x6163544c || chunk === 0x49444154) return dimensions(d.getUint32(16), d.getUint32(20), chunk === 0x6163544c);
  }
  throw new Error();
}

function webp(d: DataView) {
  if (d.getUint32(0) !== 0x52494646 || d.getUint32(8) !== 0x57454250) throw new Error();
  switch (d.getUint32(12)) {
    case 0x56503858: {
      // VP8X: animation flag and two little-endian 24-bit values.
      const size = (i: number) => 1 + d.getUint16(i, true) + 65536 * d.getUint8(i + 2);
      return dimensions(size(24), size(27), !!(d.getUint8(20) & 2));
    }
    case 0x5650384c: {
      // VP8L
      const sizes = d.getUint32(21, true);
      return dimensions(1 + (sizes & 0x3fff), 1 + ((sizes >>> 14) & 0x3fff));
    }
    case 0x56503820: // VP8
      return dimensions(d.getUint16(26, true) & 0x3fff, d.getUint16(28, true) & 0x3fff);
    default:
      throw new Error();
  }
}

function gif(d: DataView) {
  if (d.getUint32(0) !== 0x47494638 || ![0x3761, 0x3961].includes(d.getUint16(4))) throw new Error();
  const table = (flags: number) => (flags & 128 ? 6 << (flags & 7) : 0);
  let i = 13 + table(d.getUint8(10));
  let frames = 0;
  while (i < d.byteLength) {
    const block = d.getUint8(i++);
    if (block === 0x3b && frames) return dimensions(d.getUint16(6, true), d.getUint16(8, true), frames > 1);
    if (block === 0x21)
      i++; // extension label
    else if (block === 0x2c) {
      frames++;
      dimensions(d.getUint16(i + 4, true), d.getUint16(i + 6, true));
      i += 10 + table(d.getUint8(i + 8)); // descriptor, local table and LZW code size
    } else break;
    while (d.getUint8(i)) i += 1 + d.getUint8(i);
    i++;
  }
  throw new Error();
}

export function imageHeader(bytes: ArrayBuffer, type: string) {
  const data = new DataView(bytes);
  switch (type) {
    case 'image/png':
      return png(data);
    case 'image/jpeg':
      return jpeg(data);
    case 'image/webp':
      return webp(data);
    case 'image/gif':
      return gif(data);
    default:
      throw new Error();
  }
}
