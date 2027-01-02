/** What goes with a message: files, images, a quote and image options, shown as chips. */
import { clear } from '../../ui/h';
import { confirmDialog, popover, toast } from '../../ui/overlay';
import { audioApi } from '../../voice/audio';
import { searchInstead } from '../uploads';
import { authorizeSpeech, extracted, medium, recipientNames, representation, workbook } from './attachment-receipt';
import { blobToBase64 } from '../../core/format';
import { chip, iconButton } from '../../ui/ui';
import { pausedQueues, queued, saveQueue, setQueue } from '../queue';
import { sendQueued, steer } from '../steer';
import { wasTyped } from '../drafts';
import { modelName } from '../../core/models';
import { attachmentRecipient, compareModels, toolsOff, setCompareModels } from '../send';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { IMAGE_TEMPLATES } from '../send';
import { type Attachment, Composer, RefTag } from './composer';
import { prepareImage } from './fit-image';
import { offerModel, speechPlace } from './hear';
import { IMAGE_TYPES } from './image-header';
import { type Source, attachOnce } from '../carried';
import { invoke } from '../../core/call';
import { staysSentence } from '../../core/privado';
import { sentence, translate, translateFailure } from '../../core/i18n';
import { askImport, importOffice, isOfficeFile } from '../../canvas/office-import';
import { openArtifact } from '../../canvas/artifact-panel';

const methods = {
  /** Turns image mode on (with the image tool) or off. */
  setImage(this: Composer, next: { shape: 'square' | 'landscape' | 'portrait'; count: number; template: string | null } | null) {
    this.image = next;
    if (next) toolsOff.delete('generate_image');
    this.textarea.placeholder = next ? 'Describe the image you want…' : this.placeholder;
    this.renderChips();
    this.renderBar();
  },

  imageOptions(this: Composer, anchor: HTMLElement) {
    if (!this.image) return;
    const img = this.image;
    let close = () => {};
    const pick = (change: Partial<typeof img>) => {
      this.setImage({ ...img, ...change });
      close();
      this.focus();
    };
    const row = (label: string, on: boolean, run: () => void, ic?: string) =>
      h('button', { class: `menu-item${on ? ' selected' : ''}`, on: { click: run } }, ic ? icon(ic, 15) : icon(on ? 'check' : 'dot', 14), h('span', { class: 'grow' }, label));
    close = popover(
      anchor,
      h(
        'div',
        { class: 'menu image-menu' },
        h('div', { class: 'menu-heading' }, 'Shape'),
        (['square', 'landscape', 'portrait'] as const).map((s) => row(s === 'square' ? 'Square 1:1' : s === 'landscape' ? 'Landscape 3:2' : 'Portrait 2:3', img.shape === s, () => pick({ shape: s }))),
        h('div', { class: 'menu-heading' }, 'How many'),
        h(
          'div',
          { class: 'count-row' },
          [1, 2, 3, 4].map((n) => h('button', { class: `count-btn${img.count === n ? ' active' : ''}`, on: { click: () => pick({ count: n }) } }, String(n)))
        ),
        h('div', { class: 'menu-heading' }, 'Template'),
        row('None: just my description', !img.template, () => pick({ template: null })),
        IMAGE_TEMPLATES.map((t) => row(t.label, img.template === t.id, () => pick({ template: t.id }), t.icon))
      ),
      'above'
    );
  },

  setQuote(this: Composer, text: string) {
    this.quote = text;
    this.renderChips();
    this.focus();
  },

  /**
   * "Ask about this" on a confidential or restricted artifact (R5.10): the selected words must not
   * go into the message, so it carries the artifact's reference and a short note instead.
   */
  askAboutArtifact(this: Composer, id: string, title: string) {
    if (!this.attachments.some((a) => a.ref?.id === id)) this.attachments.push({ name: `Canvas: ${title || 'Untitled'}`, text: '', ref: { tag: RefTag.Artifact, id, title } });
    // The person sees it in the box and in the message, so it is in the interface language.
    const english = '(about the part you selected)';
    const note = translate(english) ?? english;
    const typed = this.textarea.value.trim();
    if (!typed.includes(note)) this.textarea.value = typed ? `${note} ${typed}` : `${note} `;
    this.renderChips();
    this.renderBar();
    this.focus();
  },

  renderChips(this: Composer) {
    this.chipsDrawnRunning = this.running();
    const extra: HTMLElement[] = [];
    // Messages waiting for the running task to end, with Add to the task, Edit and remove.
    const waiting = this.conversationId ? (queued.get(this.conversationId) ?? []) : [];
    if (waiting.length && this.conversationId) {
      const id = this.conversationId;
      const paused = pausedQueues.has(id);
      const idle = !this.running();
      // The queue's own controls: pause or resume it, and send the next one when nothing runs
      // (after a restart, or while paused).
      extra.push(
        h(
          'div',
          { class: 'queued-head' },
          h('span', { class: 'queued-label' }, `${waiting.length} queued${paused ? ' · paused' : ''}`),
          h('span', { class: 'spacer' }),
          idle
            ? h(
                'button',
                {
                  class: 'link-btn',
                  title: 'Send the first queued message now',
                  on: {
                    click: () => {
                      // A reply started meanwhile: the queue resumes, so this goes as soon as it ends.
                      if (this.running()) {
                        pausedQueues.delete(id);
                        saveQueue(id);
                        this.renderChips();
                        return void toast('A reply is running; the queue resumes and this goes next.');
                      }
                      const [next, ...rest] = waiting;
                      setQueue(id, rest);
                      this.renderChips();
                      if (next) void sendQueued(id, next).then((sent) => sent || this.renderChips());
                    },
                  },
                },
                'Send next'
              )
            : null,
          // Nothing to resume while nothing runs: Send next is the way on.
          idle && paused
            ? null
            : h(
                'button',
                {
                  class: 'link-btn',
                  title: paused ? 'Send queued messages again as each turn ends' : 'Keep them waiting until you resume',
                  on: {
                    click: () => {
                      if (paused) pausedQueues.delete(id);
                      else pausedQueues.add(id);
                      saveQueue(id);
                      this.renderChips();
                    },
                  },
                },
                paused ? 'Resume' : 'Pause'
              ),
          h(
            'button',
            {
              class: 'link-btn',
              on: {
                click: () => {
                  setQueue(id, []);
                  this.renderChips();
                },
              },
            },
            'Clear'
          )
        )
      );
    }
    waiting.forEach((text, i) => {
      const id = this.conversationId!;
      const drop = () => {
        const list = [...(queued.get(id) ?? [])];
        list.splice(i, 1);
        setQueue(id, list);
        this.renderChips();
      };
      const move = (by: -1 | 1) => {
        const list = [...(queued.get(id) ?? [])];
        const j = i + by;
        if (j < 0 || j >= list.length) return;
        [list[i], list[j]] = [list[j]!, list[i]!];
        setQueue(id, list);
        this.renderChips();
      };
      extra.push(
        h(
          'div',
          { class: 'queued-row' },
          icon('clock', 14),
          h('span', { class: 'queued-label' }, `${i + 1}`),
          h('span', { class: 'queued-text', title: text }, text),
          waiting.length > 1 ? iconButton({ icon: 'chevronUp', title: 'Move up', size: 'xs', class: 'chip-x', onClick: () => move(-1) }) : null,
          waiting.length > 1 ? iconButton({ icon: 'chevron', title: 'Move down', size: 'xs', class: 'chip-x', onClick: () => move(1) }) : null,
          this.running()
            ? h(
                'button',
                {
                  class: 'link-btn',
                  title: 'It joins the running task at its next step',
                  on: {
                    click: () => {
                      drop();
                      void steer(id, text, wasTyped(text)).then((joined) => {
                        if (joined) return;
                        setQueue(id, [text, ...(queued.get(id) ?? [])]);
                        this.renderChips();
                      });
                    },
                  },
                },
                'Add to the task'
              )
            : null,
          h(
            'button',
            {
              class: 'link-btn',
              title: 'Edit',
              on: {
                click: () => {
                  drop();
                  this.putBack(id, text);
                  this.focus();
                },
              },
            },
            'Edit'
          ),
          iconButton({ icon: 'close', title: 'Remove from the queue', size: 'xs', class: 'chip-x', onClick: drop })
        )
      );
    });
    if (this.quote) {
      extra.push(
        h(
          'div',
          { class: 'quote-chip' },
          icon('forward', 15),
          h('span', {}, this.quote),
          iconButton({
            icon: 'close',
            title: 'Remove quote',
            size: 'xs',
            class: 'chip-x',
            onClick: () => {
              this.quote = null;
              this.renderChips();
            },
          })
        )
      );
    }
    if (!this.conversationId && compareModels.length > 1) {
      extra.push(
        chip({
          icon: 'apps',
          tone: 'accent',
          label: `Compare · ${compareModels.map(modelName).join(' vs ')}`,
          onRemove: () => {
            setCompareModels([]);
            this.renderChips();
          },
        })
      );
    }
    const tokenChip = (ic: string, label: string, clearIt: () => void) =>
      chip({
        icon: ic,
        label,
        tone: 'accent',
        onRemove: () => {
          clearIt();
          this.renderChips();
          this.renderBar();
        },
      });
    if (this.workflow) extra.push(tokenChip('workflow', `Workflow · ${this.workflow.name}`, () => (this.workflow = null)));
    if (this.library) extra.push(tokenChip('library', `Library · ${this.library}`, () => (this.library = null)));
    if (this.folder) extra.push(tokenChip('folder', this.folder.split(/[\\/]/).pop() || this.folder, () => (this.folder = null)));
    if (this.useCanvas) {
      extra.push(
        chip({
          icon: 'file',
          tone: 'accent',
          label: 'Canvas',
          onRemove: () => {
            this.useCanvas = false;
            this.renderChips();
          },
        })
      );
    }
    if (this.image) {
      const img = this.image;
      const label = ['Image', img.template ? IMAGE_TEMPLATES.find((t) => t.id === img.template)?.label : null, img.shape !== 'square' ? (img.shape === 'landscape' ? 'Landscape' : 'Portrait') : null, img.count > 1 ? `×${img.count}` : null]
        .filter(Boolean)
        .join(' · ');
      const c = chip({
        icon: 'image',
        tone: 'accent',
        label,
        onRemove: () => {
          this.setImage(null);
          this.renderChips();
        },
      });
      c.classList.add('chip-clickable');
      c.title = 'Shape, how many, and templates';
      c.addEventListener('click', (e) => {
        if (!(e.target as HTMLElement).closest('.chip-x')) this.imageOptions(c);
      });
      extra.push(c);
    }
    clear(
      this.chips,
      extra,
      this.grantChips(),
      this.attachments.map((file, i) => {
        const card = chip({
          leading: file.image ? h('img', { class: 'chip-thumb', src: `data:${file.image.mediaType};base64,${file.image.data}`, alt: '' }) : icon(file.ref ? (file.ref.tag === RefTag.Chat ? 'chat' : 'grid') : 'file', 14),
          label:
            file.imageState === 'preparing'
              ? sentence('Preparing {0}…', file.name).join('')
              : file.imageState === 'failed'
                ? sentence('Cannot attach {0}', file.name).join('')
                : file.imageState === 'optimized'
                  ? sentence('Optimized · {0}', file.name).join('')
                  : file.name,
          onRemove: () => {
            this.attachments.splice(i, 1);
            this.renderChips();
            this.renderBar();
          },
        });
        const label = card.querySelector('.chip-label')!;
        const details = h('small', { class: 'attachment-details' });
        for (const part of representation(file, searchInstead)) details.append(h('span', {}, part), ' · ');
        details.append(h('bdi', { class: 'attachment-recipient' }));
        label.append(details);
        return card;
      })
    );
    this.refreshRecipients();
  },

  refreshRecipients(this: Composer) {
    if (!this.attachments.length) return;
    const chosen = attachmentRecipient(this.conversationId);
    const recipient = chosen ? recipientNames(chosen, modelName) : 'Choose a model';
    for (const node of this.chips.querySelectorAll('.attachment-recipient')) {
      if (node.textContent !== recipient) node.textContent = recipient;
    }
  },

  pickFiles(this: Composer) {
    const target = this.attachments;
    const input = h('input', { type: 'file', multiple: true, class: 'hidden' });
    // WebKitGTK only reports the choice for an input that is in the document.
    document.body.append(input);
    input.addEventListener('change', () => {
      input.remove();
      this.focus(); // The menu entry that opened the chooser is gone, and the keyboard with it.
      if (target === this.attachments) void this.addFiles(Array.from(input.files ?? []));
    });
    input.click();
  },

  /** Attaches files: images as images, documents and workbooks as their text; an Office file may be imported as an artifact instead. */
  async addFiles(this: Composer, files: File[], prepared?: Attachment[], current = () => true, pasted = false) {
    const target = prepared ?? this.attachments;
    const chat = this.conversationId;
    const images: Promise<void>[] = [];
    for (const file of files) {
      if (!current() || (!prepared && target !== this.attachments)) return;
      if (IMAGE_TYPES.includes(file.type)) {
        const draft: Attachment = { name: file.name || (translate('pasted image') ?? 'pasted image'), text: '', file: !pasted };
        target.push(draft);
        images.push(
          prepareImage(file, draft, () => current() && target.includes(draft)).then(() => {
            if (!target.includes(draft) || (!prepared && target !== this.attachments)) return;
            if (!prepared) {
              this.renderChips();
              this.renderBar();
            }
            if (draft.imageState === 'failed' && !prepared) toast('Remove the unreadable image or try a smaller copy.', 'error');
          })
        );
        continue;
      }
      const kind = medium(file);
      if (kind) {
        try {
          if (kind === 'video' && file.size > 200 * 1024 * 1024) throw new Error(`${file.name} is larger than 200 MB.`);
          if (kind === 'audio' && file.size > 25 * 1024 * 1024) throw new Error(`${file.name} is larger than 25 MB.`);
          if (!prepared) {
            target.push({ name: file.name, text: '', pending: file });
            continue;
          }
          toast(`Reading ${file.name}…`);
          const data = await blobToBase64(file);
          const approved = await authorizeSpeech(
            current,
            async () => (await audioApi.get(speechPlace(this))).attachmentDestination,
            (recipient) => confirmDialog('Allow remote transcription?', [file.name, 'The audio will be sent for transcription to:', recipient], 'Transcribe and send', false)
          );
          if (approved === null || !current()) return;
          if (kind === 'audio') {
            toast(`Transcribing ${file.name}…`);
            const text = await invoke<string>('chat_transcribe', { audio: data, mime: file.type || 'audio/mpeg', approved, place: speechPlace(this) });
            target.push({ name: `${file.name} (transcript)`, text, file: true });
            continue;
          }
          const v = await invoke<{ seconds: number; frames: { at: number; data: string }[]; transcript: string | null; note: string | null }>('chat_read_video', { name: file.name, data, approved, place: speechPlace(this) });
          const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
          for (const f of v.frames) target.push({ name: `${file.name} · ${clock(f.at)}`, text: '', image: { mediaType: 'image/jpeg', data: f.data }, file: true });
          const about = `Video ${file.name}, ${clock(v.seconds)} long: ${v.frames.length} frames are attached as images, taken at ${v.frames.map((f) => clock(f.at)).join(', ')}.`;
          target.push({ name: `${file.name} (${v.transcript ? 'transcript' : 'about'})`, text: v.transcript ? `${about}\n\nWhat is said in it:\n${v.transcript}` : `${about} ${v.note ?? ''}`, file: true });
          if (v.note) toast(`${file.name}: ${v.note}`);
        } catch (e) {
          toast(`${file.name}: ${staysSentence(e) ?? String(e)}`, 'error');
          if (staysSentence(e)) offerModel(this);
        }
        continue;
      }
      // A Word, PowerPoint or Excel file can instead become an artifact of this chat (R4.7).
      if (!prepared && isOfficeFile(file.name)) {
        const choice = await askImport(file.name);
        if (target !== this.attachments || this.conversationId !== chat) return;
        if (choice === null) continue;
        if (choice === 'import') {
          const done = await importOffice(file, chat);
          if (done && chat && target === this.attachments) void openArtifact(done.id);
          continue;
        }
      }
      // PDFs, Office documents and ZIP archives are read into text, as libraries read them.
      if (/\.(pdf|docx|pptx|odt|odp|zip)$/i.test(file.name)) {
        try {
          const data = await blobToBase64(file);
          const text = await invoke<string>('chat_read_document', { name: file.name, data });
          target.push(extracted(file.name, text, '… (cut; add the file to a library to search all of it)'));
        } catch (e) {
          toast(`${file.name}: ${translateFailure(String(e))}`, 'error');
        }
        continue;
      }
      // Workbooks are read into CSV, one block per sheet.
      if (/\.(xlsx|xlsm|xlsb|xls|ods)$/i.test(file.name)) {
        try {
          const data = await blobToBase64(file);
          target.push(workbook(file.name, await invoke<[string, string, string | null][]>('chat_read_spreadsheet', { data })));
        } catch (e) {
          toast(`${file.name}: ${translateFailure(String(e))}`, 'error');
        }
        continue;
      }
      if (file.size > 512 * 1024) {
        toast(`${file.name} is larger than 512 KB.`, 'error');
        continue;
      }
      const text = await file.text();
      if (text.includes('\u0000')) {
        toast(`${file.name} is not a text file.`, 'error');
        continue;
      }
      target.push({ name: file.name, text, file: true });
    }
    if (!prepared && target === this.attachments) {
      this.renderChips();
      this.renderBar();
    }
    await Promise.all(images);
  },

  /** Attaches a block of text (forwarded messages and the like) to the next message. `from`: where the text comes from. */
  attachText(this: Composer, name: string, text: string, from: Source) {
    this.addAttachments([{ name, text, from }]);
  },

  addAttachments(this: Composer, files: Attachment[]) {
    for (const file of files) attachOnce(this.attachments, file);
    this.renderChips();
    this.renderBar();
  },
};

type Methods = typeof methods;

declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
