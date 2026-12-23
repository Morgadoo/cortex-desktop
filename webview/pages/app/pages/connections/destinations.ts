/** The read-only summary Ligações shares with Privacy, without account details. */
import { api } from '../../core/api';
import { invoke } from '../../core/call';
import { remoteHost } from '../../core/remote-services';

export function connectionDestinations(add: (name: string | null, what: string) => void) {
  const tool = 'Tool requests and arguments';
  const words = 'Search terms';
  const mail = 'Mail requests and outgoing messages';
  const messages = 'Messages and replies';
  return [
    invoke<{ engine: string; baseUrl: string }>('chat_search_settings').then((s) => {
      if (s.engine !== 'auto') add(s.engine === 'searxng' ? remoteHost(s.baseUrl) : s.engine, words);
      add('Bing / DuckDuckGo', words);
      // With no service chosen, Wikipedia is asked when those pages do not answer.
      if (s.engine === 'auto') add('Wikipedia', words);
    }),
    api.connectors().then((list) => {
      for (const c of list) {
        if (!c.enabled || c.readiness.state !== 'ready') continue;
        if (c.id === 'email') add(c.display_name, mail);
        else if (c.id.startsWith('mcp-') || c.capabilities?.credentials) add(c.display_name, tool);
      }
    }),
    invoke<{ name: string; baseUrl: string; enabled: boolean }[]>('chat_openapi_servers').then((list) => {
      for (const s of list) if (s.enabled && remoteHost(s.baseUrl)) add(s.name, tool);
    }),
    invoke<{ feeds: { url: string }[] }>('chat_feeds').then((s) => {
      for (const feed of s.feeds) add(remoteHost(feed.url), 'Feed requests');
    }),
    invoke<{ calendars: { location: string }[]; contacts: { location: string }[] }>('chat_calendar_sources').then((s) => {
      for (const source of [...s.calendars, ...s.contacts]) add(remoteHost(source.location), 'Calendar and contact requests');
    }),
    ...(['chat_telegram', 'chat_slack', 'chat_discord'] as const).map((cmd) =>
      invoke<{ enabled: boolean; hasToken?: boolean; hasTokens?: boolean }>(cmd).then((s) => {
        if (s.enabled || s.hasToken || s.hasTokens) add(cmd === 'chat_telegram' ? 'Telegram' : cmd === 'chat_slack' ? 'Slack' : 'Discord', messages);
      })
    ),
  ];
}
