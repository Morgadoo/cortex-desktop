import { toolOffered } from '../core/features';

/** Tools an agent can be given, by the name the engine matches; only those this build has. */
export const TOOL_CHOICES: { id: string; label: string }[] = [
  { id: 'email', label: 'Email' },
  { id: 'calendar_events', label: 'Calendar' },
  { id: 'web_search', label: 'Web search' },
  { id: 'browser', label: 'Read web pages' },
  { id: 'filesystem', label: 'Files' },
  { id: 'bash', label: 'Terminal' },
  { id: 'delegate', label: 'Sub-agents' },
  { id: 'update_plan', label: 'Plans' },
  { id: 'canvas', label: 'Canvas' },
  { id: 'schedule_task', label: 'Create routines' },
  { id: 'use_skill', label: 'Skills' },
  { id: 'video_evidence', label: 'Video analysis' },
  { id: 'remember', label: 'Knowledge' },
  { id: 'generate_image', label: 'Image generation' },
  { id: 'generate_video', label: 'Video generation' },
  { id: 'make_animation', label: 'Animations' },
  { id: 'run_code', label: 'Run code' },
  { id: 'browser_view', label: 'Real browser' },
  { id: 'browser_act', label: 'Use web pages' },
  { id: 'message_agent', label: 'Message agents' },
  { id: 'feeds_read', label: 'Feeds' },
].filter((t) => toolOffered(t.id));
