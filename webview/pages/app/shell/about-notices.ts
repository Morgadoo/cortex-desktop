/**
 * What the About screen says: the legal notices GPL-3.0 asks an interactive program to show
 * (§5(d), "Appropriate Legal Notices" in §0) and the credit to Lumo Desktop, which Cortex is a
 * modified version of. Kept apart from the view so a test reads it without a window. NOTICE at
 * the repository's root says the same at length.
 */

/** Where the complete source of every version is (GPL-3.0 §6). */
export const SOURCE_URL = 'https://github.com/Morgadoo/cortex-desktop';

/** The work Cortex modifies. */
export const UPSTREAM_URL = 'https://github.com/ProtonLumo/lumo-desktop';

/** The notices, one paragraph each, in the order the screen shows them. */
export const LEGAL_NOTICES = [
  'Copyright © Proton AG and the Cortex Desktop contributors.',
  'This program comes with ABSOLUTELY NO WARRANTY.',
  'This is free software: you may share and change it under the terms of the GNU General Public License, version 3.',
  'Based on Lumo Desktop by Proton AG.',
] as const;

/** Said once, so the credit is not read as an endorsement. */
export const TRADEMARKS = 'Proton and Lumo are trademarks of their owners. Cortex is not affiliated with or endorsed by Proton AG.';
