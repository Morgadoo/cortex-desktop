/**
 * The Email connector's setup dialog: which IMAP and SMTP servers to use, and the account to sign
 * in with. Gmail, Outlook and iCloud are one button each and fill in their servers; Other opens the
 * list of other servers, or a blank form. The password goes to the system keychain; the rest to the account's settings. Saving
 * tests both servers first, and the test can be cancelled.
 */
import { api, newId, type ConnectorManifest } from '../core/api';
import { EMAIL_PRESETS, keepsPassword, OTHER_SERVER, type Preset, presetFor, PROVIDER_BUTTONS, type Security } from './email-presets';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { dialogActions, field, modalHeader } from '../ui/ui';

/** One server's host, port and encryption. */
function serverFields(label: string) {
  const host = h('input', { class: 'input', dir: 'ltr', placeholder: 'mail.example.org', autocomplete: 'off', spellcheck: 'false' });
  const port = h('input', { class: 'input', type: 'number', min: '1', max: '65535' });
  const security = h('select', { class: 'input' }, h('option', { value: 'tls' }, 'TLS'), h('option', { value: 'start_tls' }, 'STARTTLS'));
  const set = ([hostValue, portValue, securityValue]: [string, number, Security]) => {
    host.value = hostValue;
    port.value = String(portValue);
    security.value = securityValue;
  };
  const el = h('div', { class: 'mail-server' }, field(`${label} server`, host), field('Port', port), field('Encryption', security));
  return { el, host, port, security, set };
}

/** Opens the dialog; resolves once it is closed, after a successful save or not. */
export function openEmailSetup(manifest: ConnectorManifest): Promise<void> {
  const saved = manifest.auth?.type === 'email' ? manifest.auth.config : undefined;
  let attempt: string | null = null;
  return modal((close) => {
    const preset = h(
      'select',
      { class: 'input', 'aria-label': 'Other servers' },
      EMAIL_PRESETS.map((p) => h('option', { value: p.id }, p.label))
    );
    const hint = h('small', { class: 'field-hint' });
    const imap = serverFields('IMAP');
    const smtp = serverFields('SMTP');
    const username = h('input', { class: 'input', autocomplete: 'username', spellcheck: 'false', value: saved?.username ?? '' });
    const password = h('input', { class: 'input', type: 'password', autocomplete: 'current-password', placeholder: saved ? 'Stored; leave blank to keep it' : '' });
    const address = h('input', { class: 'input', type: 'email', spellcheck: 'false', placeholder: 'Only if the username is not your address', value: saved?.address ?? '' });
    const status = h('p', { class: 'muted', role: 'status' });
    const login = field('Username', username);
    const credential = field('Password', password, 'Kept in the system keychain.');
    const help = h('a', { target: '_blank', rel: 'noopener noreferrer' }, 'How to get an app password');
    const advanced = h('details', {}, h('summary', {}, 'Advanced'), imap.el, smtp.el, field('Sender address', address));

    // Choosing a provider always refills the servers: picking one asks for its servers. The account
    // fields are never touched.
    const choose = (p: Preset, fill: boolean) => {
      const button = PROVIDER_BUTTONS.includes(p) ? p : null;
      for (const [id, el] of buttons) {
        const on = id === (button?.id ?? OTHER_SERVER.id);
        el.classList.toggle('active', on);
        el.setAttribute('aria-pressed', String(on));
      }
      preset.hidden = button !== null;
      advanced.open = !button || !!address.value;
      login.querySelector('label')!.textContent = button ? 'Email address' : 'Username';
      username.type = button ? 'email' : 'text';
      credential.querySelector('label')!.textContent = button ? 'App password' : 'Password';
      help.hidden = !p.help;
      if (p.help) help.href = p.help;
      if (!button) preset.value = p.id;
      hint.textContent = p.hint;
      if (fill) {
        imap.set(p.imap);
        smtp.set(p.smtp);
      }
    };
    const providerButton = (label: string, pick: () => Preset) => h('button', { type: 'button', class: 'seg', 'aria-pressed': 'false', on: { click: () => choose(pick(), true) } }, label);
    const buttons = new Map<string, HTMLButtonElement>([
      ...PROVIDER_BUTTONS.map((p) => [p.id, providerButton(p.label, () => p)] as [string, HTMLButtonElement]),
      // Other opens the list on its blank entry, today's form for a new setup.
      [OTHER_SERVER.id, providerButton('Other server', () => OTHER_SERVER)],
    ]);
    preset.addEventListener('change', () => choose(EMAIL_PRESETS.find((p) => p.id === preset.value) ?? OTHER_SERVER, true));
    const initial = presetFor(saved);
    choose(initial, true);
    if (saved) {
      imap.set([saved.imap_host, saved.imap_port, saved.imap_security]);
      smtp.set([saved.smtp_host, saved.smtp_port, saved.smtp_security]);
    }
    const providers = h('div', { class: 'mail-providers' }, h('div', { class: 'segmented', role: 'group', 'aria-label': 'Provider' }, [...buttons.values()]), preset);

    const cancel = h('button', { class: 'btn btn-secondary' }, 'Cancel');
    const save = h('button', { class: 'btn btn-primary' }, saved ? 'Save and test' : 'Connect');
    cancel.addEventListener('click', () => {
      // Stops the server test in progress; the dialog stays open to fix the settings.
      if (attempt) void api.cancelConnection(manifest.id, attempt).catch(() => undefined);
      else close();
    });
    save.addEventListener('click', async () => {
      if (username.type === 'email') {
        username.required = true;
        if (!username.reportValidity()) return;
      }
      const imapPort = Number(imap.port.value);
      const smtpPort = Number(smtp.port.value);
      const entered = {
        imap_host: imap.host.value.trim(),
        imap_port: imapPort,
        imap_security: imap.security.value as Security,
        smtp_host: smtp.host.value.trim(),
        smtp_port: smtpPort,
        smtp_security: smtp.security.value as Security,
        username: username.value.trim(),
      };
      const valid = (port: number) => Number.isInteger(port) && port >= 1 && port <= 65535;
      if (!imap.host.value.trim() || !smtp.host.value.trim() || !username.value.trim() || !valid(imapPort) || !valid(smtpPort)) {
        status.textContent = 'Enter both servers, valid ports and a username.';
        return;
      }
      if (!saved && !password.value) {
        status.textContent = 'Enter the password.';
        return;
      }
      if (saved && !password.value && !keepsPassword(saved, entered)) {
        status.textContent = 'Enter the password again: the server or the username changed.';
        password.focus();
        return;
      }
      attempt = newId();
      save.disabled = true;
      cancel.textContent = 'Stop test';
      status.textContent = 'Testing the IMAP and SMTP servers…';
      try {
        await api.connectConnector(manifest.id, attempt, { ...entered, address: address.value.trim() || null, password: password.value });
        close();
      } catch (e) {
        status.textContent = String(e);
      } finally {
        attempt = null;
        save.disabled = false;
        cancel.textContent = 'Cancel';
      }
    });

    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Email account', close, { flush: true }),
      h('p', { class: 'muted' }, 'Lets the assistant list, search and read your mail over IMAP and send mail over SMTP. Sending asks you first unless you allow it.'),
      field('Provider', providers, hint),
      login,
      credential,
      help,
      advanced,
      status,
      dialogActions(cancel, save)
    );
  }, true);
}
