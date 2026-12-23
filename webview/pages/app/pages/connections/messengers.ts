/**
 * Ligações → Messengers: talk to your assistant or an agent from Telegram, Slack or Discord,
 * through a bot of your own. Moved from Settings (R2.8); one row each until opened (`row.ts`).
 */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { toast } from '../../ui/overlay';
import { state } from '../../core/state';
import { showAdvanced } from '../../core/prefs';
import { button, switchInput } from '../../ui/ui';
import { call, invoke } from '../../core/call';
import { actOutsideRow } from '../../settings/act-outside';
import { connectionRow } from './row';

interface TelegramSettings {
  enabled: boolean;
  agentId: string | null;
  paired: number[];
  pairedNames: string[];
  pairingCode: string | null;
  allowChanges: boolean;
  actOutside: boolean;
  /** Send approval cards to the paired accounts (R6.21). */
  approvals: boolean;
  /** Let irreversible calls be approved from the phone too. */
  approveIrreversible: boolean;
  botName?: string | null;
  hasToken: boolean;
}

type TelegramPatch = Partial<{ enabled: boolean; agentId: string | null; allowChanges: boolean; actOutside: boolean; approvals: boolean; approveIrreversible: boolean; openPairing: boolean; unpair: number }>;

/**
 * Advanced: approve or refuse an agent's request from the phone (R6.21). Off by default; irreversible
 * calls stay in the app unless the second switch, with its warning, is on.
 */
function approvalRows(s: TelegramSettings, update: (patch: TelegramPatch) => void): HTMLElement[] {
  const rows = [
    h(
      'div',
      { class: 'setting-row' },
      h(
        'div',
        {},
        h('strong', {}, 'Ask for approval through the messenger'),
        h(
          'small',
          { class: 'muted' },
          'When a step in the app waits for your approval (an agent at work, a paused routine), your bot sends you a message with Approve and Refuse. It names the agent, the task and the tool, never what the tool would receive; for confidential chats and with Private on, only the agent. Chats you start from Telegram follow their own two switches instead.'
        )
      ),
      switchInput(s.approvals, (v) => update({ approvals: v }))
    ),
  ];
  if (s.approvals) {
    rows.push(
      h(
        'div',
        { class: 'setting-row' },
        h(
          'div',
          {},
          h('strong', {}, 'Allow irreversible actions from the messenger'),
          h(
            'small',
            { class: 'muted' },
            'Off: deleting, sending, paying, submitting and running commands on your computer are approved in the app only. On: a chat you start from Telegram also asks you there, and shows all that the step would send or do.'
          ),
          s.approveIrreversible ? h('small', { class: 'warn-text', role: 'alert' }, 'Anyone holding your unlocked phone could approve an action that cannot be undone.') : null
        ),
        switchInput(s.approveIrreversible, (v) => update({ approveIrreversible: v }))
      )
    );
  }
  return rows;
}

/** Talk to your assistant or an agent from Telegram on your phone, through a bot of your own. */
export async function telegramRow(): Promise<HTMLElement> {
  const body = h('div', {});
  let s = await invoke<TelegramSettings>('chat_telegram');
  const update = async (patch: TelegramPatch) => {
    try {
      s = await call<TelegramSettings>('chat_save_telegram', {
        enabled: patch.enabled ?? s.enabled,
        agentId: patch.agentId !== undefined ? patch.agentId : s.agentId,
        allowChanges: patch.allowChanges ?? s.allowChanges,
        actOutside: patch.actOutside ?? s.actOutside,
        approvals: patch.approvals ?? s.approvals,
        approveIrreversible: patch.approveIrreversible ?? s.approveIrreversible,
        openPairing: patch.openPairing ?? false,
        unpair: patch.unpair ?? null,
      });
      draw();
    } catch {
      // Already shown.
    }
  };
  const shown = connectionRow(
    'telegram',
    { icon: 'telegram', name: 'Telegram', purpose: 'Ask your assistant from Telegram, on your phone.' },
    h(
      'div',
      {},
      h('p', { class: 'muted' }, 'Ask your assistant or one of your agents from your phone. Cortex fetches the messages from Telegram itself, so nothing reaches this computer from outside; each Telegram chat becomes a chat here.'),
      body
    )
  );
  const draw = () => {
    shown.show({ connected: s.hasToken ? [s.botName ? `Connected as @${s.botName}` : 'Connected'] : null, paused: s.hasToken && !s.enabled ? 'Not answering' : undefined });
    const token = h('input', { class: 'input mono', type: 'password', placeholder: s.hasToken ? 'Saved in the keychain; paste a new one to change' : '123456789:AA… from @BotFather', autocomplete: 'off' });
    const saveToken = button({
      variant: 'secondary',
      label: s.hasToken ? 'Replace' : 'Connect',
      onClick: async () => {
        try {
          s = await call<TelegramSettings>('chat_set_telegram_token', { token: token.value });
          toast(s.botName ? `Connected to @${s.botName}.` : 'Token removed.');
          draw();
        } catch {
          // Already shown.
        }
      },
    });
    const agent = h(
      'select',
      { class: 'input', 'aria-label': 'Who answers' },
      h('option', { value: '' }, 'The assistant'),
      state.agents.map((a) => h('option', { value: a.id, selected: a.id === s.agentId }, a.name))
    );
    agent.addEventListener('change', () => void update({ agentId: agent.value || null }));
    clear(
      body,
      h('label', { class: 'field-label' }, 'Bot token'),
      h('div', { class: 'row-inline' }, h('div', { class: 'grow' }, token), saveToken),
      h('small', { class: 'muted' }, s.botName ? `Bot: @${s.botName}` : 'In Telegram, message @BotFather, send /newbot, and paste the token it gives you.'),
      s.hasToken
        ? [
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, 'Answer messages'), h('small', { class: 'muted' }, 'While Cortex runs, messages to your bot are answered here and the answer sent back.')),
              switchInput(s.enabled, (v) => void update({ enabled: v }))
            ),
            h('label', { class: 'field-label' }, 'Who answers'),
            agent,
            h(
              'div',
              { class: 'setting-row' },
              h(
                'div',
                {},
                h('strong', {}, 'Allow changes'),
                h(
                  'small',
                  { class: 'muted' },
                  'Off: in chats you start from Telegram it reads and searches, and it does not write, delete or run anything, since nobody is at the app to approve it there. Steps waiting in the app can still ask you through the bot (Ask for approval through the messenger, in advanced options).'
                )
              ),
              switchInput(s.allowChanges, (v) => void update({ allowChanges: v }))
            ),
            actOutsideRow(s.actOutside, 'messenger', (actOutside) => void update({ actOutside })).el,
            h('label', { class: 'field-label' }, 'Paired accounts'),
            s.paired.length
              ? h(
                  'div',
                  { class: 'hook-list' },
                  s.paired.map((id, i) =>
                    h('div', { class: 'hook-row' }, icon('user', 15), h('span', { class: 'grow' }, s.pairedNames[i] ?? String(id)), h('button', { class: 'link-btn', on: { click: () => void update({ unpair: id }) } }, 'Unpair'))
                  )
                )
              : h('p', { class: 'muted small' }, 'Nobody yet. Only paired accounts are answered.'),
            s.pairingCode
              ? h('p', {}, 'Send this to your bot from your phone: ', h('code', { class: 'pair-code' }, `/pair ${s.pairingCode}`))
              : button({ variant: 'secondary', icon: 'plus', label: 'Pair my phone', onClick: () => void update({ openPairing: true }) }),
            ...(showAdvanced.get() ? approvalRows(s, (patch) => void update(patch)) : []),
          ]
        : null
    );
  };
  draw();
  return shown.el;
}

interface SlackSettings {
  enabled: boolean;
  agentId: string | null;
  paired: string[];
  pairingCode: string | null;
  allowChanges: boolean;
  actOutside: boolean;
  team?: string | null;
  hasTokens: boolean;
}

/** Talk to your assistant or an agent from Slack, through an app of your own in Socket Mode. */
export async function slackRow(): Promise<HTMLElement> {
  const body = h('div', {});
  let s = await invoke<SlackSettings>('chat_slack');
  const update = async (patch: Partial<{ enabled: boolean; agentId: string | null; allowChanges: boolean; actOutside: boolean; openPairing: boolean; unpair: string }>) => {
    try {
      s = await call<SlackSettings>('chat_save_slack', {
        enabled: patch.enabled ?? s.enabled,
        agentId: patch.agentId !== undefined ? patch.agentId : s.agentId,
        allowChanges: patch.allowChanges ?? s.allowChanges,
        actOutside: patch.actOutside ?? s.actOutside,
        openPairing: patch.openPairing ?? false,
        unpair: patch.unpair ?? null,
      });
      draw();
    } catch {
      // Already shown.
    }
  };
  const shown = connectionRow(
    'slack',
    { icon: 'slack', name: 'Slack', purpose: 'Ask your assistant from Slack, at work.' },
    h('div', {}, h('p', { class: 'muted' }, 'Ask your assistant or an agent from Slack. The app connects with Socket Mode, so Slack needs no address for this computer; each Slack thread becomes a chat here.'), body)
  );
  const draw = () => {
    shown.show({ connected: s.hasTokens ? [s.team ? `Connected to ${s.team}` : 'Connected'] : null, paused: s.hasTokens && !s.enabled ? 'Not answering' : undefined });
    const appToken = h('input', { class: 'input mono', type: 'password', placeholder: s.hasTokens ? 'Saved; paste to change' : 'xapp-… (App-Level Token, connections:write)', autocomplete: 'off' });
    const botToken = h('input', { class: 'input mono', type: 'password', placeholder: s.hasTokens ? 'Saved; paste to change' : 'xoxb-… (Bot User OAuth Token)', autocomplete: 'off' });
    const connect = button({
      variant: 'secondary',
      label: s.hasTokens ? 'Replace' : 'Connect',
      onClick: async () => {
        try {
          s = await call<SlackSettings>('chat_set_slack_tokens', { appToken: appToken.value, botToken: botToken.value });
          toast(s.team ? `Connected to ${s.team}.` : 'Tokens removed.');
          draw();
        } catch {
          // Already shown.
        }
      },
    });
    const agent = h(
      'select',
      { class: 'input', 'aria-label': 'Who answers' },
      h('option', { value: '' }, 'The assistant'),
      state.agents.map((a) => h('option', { value: a.id, selected: a.id === s.agentId }, a.name))
    );
    agent.addEventListener('change', () => void update({ agentId: agent.value || null }));
    clear(
      body,
      h('label', { class: 'field-label' }, 'App-level token'),
      appToken,
      h('label', { class: 'field-label' }, 'Bot token'),
      h('div', { class: 'row-inline' }, h('div', { class: 'grow' }, botToken), connect),
      h(
        'small',
        { class: 'muted' },
        s.team
          ? `Workspace: ${s.team}`
          : 'At api.slack.com/apps: create an app, turn on Socket Mode, add the bot scopes chat:write, im:history and app_mentions:read, subscribe to message.im and app_mention, install it, then paste both tokens.'
      ),
      s.hasTokens
        ? [
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, 'Answer messages'), h('small', { class: 'muted' }, 'Direct messages to the app, and mentions of it in channels (answered in a thread), while Cortex runs.')),
              switchInput(s.enabled, (v) => void update({ enabled: v }))
            ),
            h('label', { class: 'field-label' }, 'Who answers'),
            agent,
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, 'Allow changes'), h('small', { class: 'muted' }, 'Off: it reads and searches, and does not write, delete or run anything.')),
              switchInput(s.allowChanges, (v) => void update({ allowChanges: v }))
            ),
            actOutsideRow(s.actOutside, 'messenger', (actOutside) => void update({ actOutside })).el,
            h('label', { class: 'field-label' }, 'Paired members'),
            s.paired.length
              ? h(
                  'div',
                  { class: 'hook-list' },
                  s.paired.map((id) => h('div', { class: 'hook-row' }, icon('user', 15), h('span', { class: 'grow mono' }, id), h('button', { class: 'link-btn', on: { click: () => void update({ unpair: id }) } }, 'Unpair')))
                )
              : h('p', { class: 'muted small' }, 'Nobody yet. Only paired members are answered.'),
            s.pairingCode
              ? h('p', {}, 'Send this to the app in Slack: ', h('code', { class: 'pair-code' }, `pair ${s.pairingCode}`))
              : button({ variant: 'secondary', icon: 'plus', label: 'Pair my Slack account', onClick: () => void update({ openPairing: true }) }),
          ]
        : null
    );
  };
  draw();
  return shown.el;
}

interface DiscordSettings {
  enabled: boolean;
  agentId: string | null;
  paired: string[];
  pairingCode: string | null;
  allowChanges: boolean;
  actOutside: boolean;
  botName?: string | null;
  hasToken: boolean;
}

/** Talk to your assistant or an agent from Discord, through a bot of your own. */
export async function discordRow(): Promise<HTMLElement> {
  const body = h('div', {});
  let s = await invoke<DiscordSettings>('chat_discord');
  const update = async (patch: Partial<{ enabled: boolean; agentId: string | null; allowChanges: boolean; actOutside: boolean; openPairing: boolean; unpair: string }>) => {
    try {
      s = await call<DiscordSettings>('chat_save_discord', {
        enabled: patch.enabled ?? s.enabled,
        agentId: patch.agentId !== undefined ? patch.agentId : s.agentId,
        allowChanges: patch.allowChanges ?? s.allowChanges,
        actOutside: patch.actOutside ?? s.actOutside,
        openPairing: patch.openPairing ?? false,
        unpair: patch.unpair ?? null,
      });
      draw();
    } catch {
      // Already shown.
    }
  };
  const shown = connectionRow(
    'discord',
    { icon: 'discord', name: 'Discord', purpose: 'Ask your assistant from Discord.' },
    h('div', {}, h('p', { class: 'muted' }, 'Ask your assistant or an agent from Discord. The bot connects out to Discord, so this computer needs no public address; each Discord channel or direct message becomes a chat here.'), body)
  );
  const draw = () => {
    shown.show({ connected: s.hasToken ? [s.botName ? `Connected as ${s.botName}` : 'Connected'] : null, paused: s.hasToken && !s.enabled ? 'Not answering' : undefined });
    const token = h('input', { class: 'input mono', type: 'password', placeholder: s.hasToken ? 'Saved; paste to change' : 'Bot token (Developer Portal → Bot → Reset Token)', autocomplete: 'off' });
    const connect = button({
      variant: 'secondary',
      label: s.hasToken ? 'Replace' : 'Connect',
      onClick: async () => {
        try {
          s = await call<DiscordSettings>('chat_set_discord_token', { token: token.value });
          toast(s.botName ? `Connected as ${s.botName}.` : 'Token removed.');
          draw();
        } catch {
          // Already shown.
        }
      },
    });
    const agent = h(
      'select',
      { class: 'input', 'aria-label': 'Who answers' },
      h('option', { value: '' }, 'The assistant'),
      state.agents.map((a) => h('option', { value: a.id, selected: a.id === s.agentId }, a.name))
    );
    agent.addEventListener('change', () => void update({ agentId: agent.value || null }));
    clear(
      body,
      h('label', { class: 'field-label' }, 'Bot token'),
      h('div', { class: 'row-inline' }, h('div', { class: 'grow' }, token), connect),
      h('small', { class: 'muted' }, s.botName ? `Bot: ${s.botName}` : 'At discord.com/developers: create an application, add a bot and copy its token; invite it to your server with the bot scope and the Send Messages permission.'),
      s.hasToken
        ? [
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, 'Answer messages'), h('small', { class: 'muted' }, 'Direct messages to the bot, and messages that mention it in a server, while Cortex runs.')),
              switchInput(s.enabled, (v) => void update({ enabled: v }))
            ),
            h('label', { class: 'field-label' }, 'Who answers'),
            agent,
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, 'Allow changes'), h('small', { class: 'muted' }, 'Off: it reads and searches, and does not write, delete or run anything.')),
              switchInput(s.allowChanges, (v) => void update({ allowChanges: v }))
            ),
            actOutsideRow(s.actOutside, 'messenger', (actOutside) => void update({ actOutside })).el,
            h('label', { class: 'field-label' }, 'Paired users'),
            s.paired.length
              ? h(
                  'div',
                  { class: 'hook-list' },
                  s.paired.map((id) => h('div', { class: 'hook-row' }, icon('user', 15), h('span', { class: 'grow mono' }, id), h('button', { class: 'link-btn', on: { click: () => void update({ unpair: id }) } }, 'Unpair')))
                )
              : h('p', { class: 'muted small' }, 'Nobody yet. Only paired users are answered.'),
            s.pairingCode
              ? h('p', {}, 'Send this to the bot in Discord: ', h('code', { class: 'pair-code' }, `pair ${s.pairingCode}`))
              : button({ variant: 'secondary', icon: 'plus', label: 'Pair my Discord account', onClick: () => void update({ openPairing: true }) }),
          ]
        : null
    );
  };
  draw();
  return shown.el;
}
