/**
 * The languages dictation can be told to expect, by name: a code such as "pt" is something people
 * have to look up. The list is Whisper's, which the services and the models here share; their
 * names come from the system, in the interface's language. Tested without a window.
 */
import { interfaceLanguage, localeOf } from '../core/locale';

const CODES =
  'af,ar,az,be,bg,bn,bs,ca,cs,cy,da,de,el,en,es,et,eu,fa,fi,fr,gl,gu,he,hi,hr,hu,hy,id,is,it,ja,ka,kk,km,kn,ko,lo,lt,lv,mk,ml,mn,mr,ms,mt,my,ne,nl,nn,no,pa,pl,ps,pt,ro,ru,sk,sl,so,sq,sr,sv,sw,ta,te,th,tl,tr,uk,ur,uz,vi,yi,zh'.split(',');

function named(code: string, language: string): string {
  try {
    const name = new Intl.DisplayNames([localeOf(language)], { type: 'language' }).of(code) ?? code;
    return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
  } catch {
    return code;
  }
}

/**
 * Code and name of each language: the interface's own and English first, then the others by name.
 * A code written by hand before, whatever it is, stays a choice.
 */
export function spokenLanguages(current: string, language: string = interfaceLanguage(), nameOf = named): [string, string][] {
  const first = [...new Set([language, 'en'])];
  const codes = !current || CODES.includes(current) ? CODES : [...CODES, current];
  const rest = codes.filter((c) => !first.includes(c)).map((c): [string, string] => [c, nameOf(c, language)]);
  return [...first.map((c): [string, string] => [c, nameOf(c, language)]), ...rest.sort((a, b) => a[1].localeCompare(b[1], language))];
}
