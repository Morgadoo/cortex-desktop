/** The one composer the home screen and conversations share, with every part of it loaded. */
import { Composer } from './composer';
import { setComposer } from './current';
import './plus-menu';
import './attachments';
import './folder-chips';
import './menus';
import './suggestions';
import './dictation';

export const composer = new Composer();
setComposer(composer);
