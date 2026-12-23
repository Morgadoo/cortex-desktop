/** Lower case without accents, so a search for "acao" finds "Ação". No DOM here. */
export const fold = (text: string): string => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
