/**
 * Typed wrappers over the chat commands in `src-tauri/src/chat/commands.rs`, and the events Rust
 * pushes back. The shapes mirror the Rust structs' camelCase serialization; those generated from
 * the Rust types themselves are in `generated/ipc.ts`.
 */
import { tauriInvoke } from '../../../shared/tauri';
import type { ChatAssignment, ChatGroups, FolderUse, FolderView, GroupEdit, PickedFolder, Shown, SkillImport } from './generated/ipc';
import { interfaceLanguage } from './i18n';

// Generated from the Rust types (scripts/generate-types.sh), so the two cannot drift.
import type {
  ActivityMonth,
  Agent,
  AgentNeeds,
  AgentSpend,
  ChatEvent,
  ChatParams,
  ContextBreakdown,
  ContextInUse,
  Conversation,
  ConversationSummary,
  DecisionAt,
  Decision,
  DecisionsView,
  Frequency,
  RunPolicy,
  Instructions,
  Memories,
  Memory,
  ModelView,
  DataLock,
  DataNotice,
  NotebookVersion,
  NotebookView,
  Part,
  ProfileSettings,
  ProfilesView,
  KeyCheck,
  Project,
  ProjectState,
  ProjectTask,
  TaskEdit,
  TaskList,
  TasksOverview,
  ProviderSettings,
  ProviderView,
  SearchHit,
  Skill,
  SkillOrigin,
  Speed,
  StorageHealth,
  Task,
  TaskStatus,
  TrashItem,
  Turn,
  UsageTotals,
  Workflow,
} from './generated/ipc';

export type {
  Agent,
  AgentNeeds,
  AgentSpend,
  ChatEvent,
  ChatParams,
  ContextBreakdown,
  ContextInUse,
  Conversation,
  ConversationSummary,
  DecisionAt,
  Decision,
  DecisionsView,
  Frequency,
  RunPolicy,
  Instructions,
  Memories,
  Memory,
  NotebookVersion,
  NotebookView,
  Part,
  Project,
  ProjectState,
  ProjectTask,
  TaskEdit,
  TaskList,
  TasksOverview,
  ProviderSettings,
  SearchHit,
  Skill,
  SkillOrigin,
  Speed,
  StorageHealth,
  Task,
  TaskStatus,
  TrashItem,
  Turn,
  UsageTotals,
  Workflow,
};
export type Provider = ProviderView;
export type Model = ModelView;

export type ApprovalMode = 'ask' | 'accept_edits' | 'plan' | 'auto';

/** The Decisor's risk levels (`cortex_kernel::approval::RiskLevel`). */
export type RiskLevel = 'routine' | 'beyond' | 'hard_to_undo' | 'destructive';

export interface ApprovalRequest {
  request_id: string;
  /** The conversation whose turn asked; null for a call outside any conversation. */
  conversation_id: string | null;
  connector_id: string | null;
  tool_name: string;
  input: unknown;
  /** `level` is the Decisor's when `kind` is `decisor`. */
  reason: { kind: string; sources: string[]; destination?: string; detail?: string; level?: RiskLevel } | null;
  /** What the untrusted-content gate would ask about the call, when a card of the chat's approval mode asks first. */
  untrusted?: { kind: string; sources: string[] } | null;
  /**
   * Irreversible or always asks (`remote_approval::irreversible`): the Activity list opens its
   * card instead of approving from the row (R6.18). Absent counts as irreversible.
   */
  irreversible?: boolean;
  /** The call asks every time, so the card offers no "Always allow" (`Why::once_only`). */
  once_only?: boolean;
  /** The other reasons the call asks, which the kernel lists (`Why::reasons`). */
  also?: string[];
  /** The question is whether the chat may work without isolation, and any yes covers it (`Why::chat`). */
  chat?: boolean;
  /** The websites that "Always allow" would let the chat use (`Why::sites`). */
  sites?: string[];
  /** Where the command pushes to; empty where Cortex cannot tell, null for what does not push (`Why::pushes`). */
  pushes?: string[] | null;
  /** The agent whose turn makes the call, by name (`Why::agent`): not always the chat's own. */
  agent?: string | null;
}

/** A connector as `get_tool_registry` reports it; only the fields the page reads. */
export interface ConnectorManifest {
  id: string;
  display_name: string;
  description?: string;
  icon: string | null;
  enabled: boolean;
  readiness: { state: string; reason?: string };
  /** `credentials`: there is something stored to sign out of (`disconnect_connector`). */
  capabilities?: { credentials: boolean; session: boolean };
  auth?: { type: 'email'; config?: EmailAccount } | { type: string; config?: undefined };
  tools: { name: string; title?: string; description: string; policy: 'auto_approve' | 'ask' | 'disable'; read_only?: boolean }[];
  /** Tools that run without asking even after outside content was read (`always_allow_tool`). */
  always_allowed?: string[];
}

/** The Email connector's saved settings, as `get_tool_registry` reports them; never the password. */
export interface EmailAccount {
  imap_host: string;
  imap_port: number;
  smtp_host: string;
  smtp_port: number;
  username: string;
  address?: string;
  imap_security: 'tls' | 'start_tls';
  smtp_security: 'tls' | 'start_tls';
}

const call = tauriInvoke;

export const api = {
  /** A notice about the data folder from start (a folder from before v1 set aside), or null. */
  dataFolderNotice: () => call<DataNotice | null>('data_folder_notice'),
  dismissDataFolderNotice: () => call<void>('dismiss_data_folder_notice'),
  /** Opens the folder the notice names; the page passes no path. */
  openOldDataFolder: () => call<void>('open_old_data_folder'),
  /** Why the data is locked, or null when it is open. */
  dataLock: () => call<DataLock | null>('chat_data_lock'),
  /** Asks the keychain again; with the key back Cortex starts again, else why it is still locked. */
  unlockData: () => call<DataLock | null>('chat_unlock_data'),
  /** The same without starting again, for when only the artifacts are locked. */
  retryStorage: () => call<void>('chat_retry_storage'),
  providers: () => call<Provider[]>('chat_list_providers'),
  saveProvider: (provider: { vendor: string; enabled: boolean; baseUrl?: string | null; customModels?: string[]; apiKey?: string; clearKey?: boolean; refreshModels?: boolean; useCheckedModels?: boolean }) =>
    call<Provider>('chat_save_provider', { provider }),
  models: () => call<{ models: Model[]; defaultModel: string | null }>('chat_list_models'),
  setDefaultModel: (reference: string) => call<void>('chat_set_default_model', { reference }),
  testModel: (reference: string) => call<string>('chat_test_model', { reference }),
  /** Asks a provider whether it accepts a key, without saving it or spending tokens. */
  checkProviderKey: (vendor: string, apiKey: string, baseUrl?: string | null) => call<KeyCheck>('chat_check_provider_key', { vendor, apiKey, baseUrl }),
  modelProfiles: () => call<ProfilesView>('chat_model_profiles'),
  /** The Private switch: changes nothing else, and answers once the sessions elsewhere are closed. */
  setPrivate: (on: boolean) => call<void>('chat_set_private', { on }),
  setModelProfiles: (settings: ProfileSettings) => call<void>('chat_set_model_profiles', { settings }),

  assignProject: (change: ChatAssignment) => call<void>('chat_assign_project', { change }),
  chatGroups: (edit: GroupEdit | null = null) => call<ChatGroups>('chat_groups', { edit }),
  conversations: () => call<ConversationSummary[]>('chat_list_conversations'),
  conversation: (id: string) => call<Conversation>('chat_get_conversation', { id }),
  historyPage: (id: string, before = 0) => call<Conversation>('chat_get_conversation', { id, before }),
  setParams: (id: string, params: ChatParams) => call<ChatParams>('chat_set_params', { id, params }),
  followUps: (id: string, model: string) => call<string[]>('chat_follow_ups', { id, model }),
  send: async (request: {
    conversationId: string;
    text: string;
    model: string;
    speed: Speed;
    approval: ApprovalMode;
    projectId?: string | null;
    workdir?: string | null;
    resume?: boolean;
    stopKey?: string;
    agentId?: string | null;
    projectTaskId?: string;
    projectReview?: [string, string];
    edited?: Shown;
    temporary?: boolean;
    images?: { mediaType: string; data: string }[];
    connectors?: string[] | null;
    /** Built-in tools turned off in the composer's Tools menu. */
    toolsOff?: string[];
    /** A new chat's folders added from the composer, readable in that chat only. */
    folders?: string[];
    /** The texts that the app's own buttons attached, each with where it comes from (`chat/carried.ts`). */
    carried?: { text: string; chats: string[]; outside: boolean }[];
    /** The person wrote it (`chat/own-words.ts`). */
    own?: boolean;
    // The interface language goes with every message, for the chat's title (R2.17).
  }) => {
    const send = (storageChecked: boolean) => call<void>('chat_send', { request: { ...request, uiLanguage: interfaceLanguage() }, edited: request.edited, storageChecked, own: request.own });
    try {
      await send(false);
    } catch (e) {
      if (e !== 'storage-locked') throw e;
      // The keychain gave no key earlier: try it once more, which may ask the person to unlock it.
      await api.retryStorage();
      await send(true);
    }
  },
  /** What a message being written will go with, for a model on this computer to read ahead. */
  readAhead: (request: { conversationId: string; model: string }) => call<void>('chat_read_ahead', { request: { ...request, uiLanguage: interfaceLanguage() } }),
  cancel: (conversationId: string) => call<boolean>('chat_cancel', { conversationId }),
  answer: (callId: string, answer: string) => call<boolean>('chat_answer', { callId, answer }),
  updateConversation: (update: { id: string; title?: string; pinned?: boolean; unread?: boolean; projectId?: string | null; rating?: [Shown, number]; archived?: boolean; tags?: string[]; shareWithProject?: boolean }) =>
    call<void>('chat_set_conversation', { update }),
  selectVersion: (id: string, from: number, index: number) => call<void>('chat_select_version', { id, from, index }),
  steer: (conversationId: string, text: string, own: boolean) => call<boolean>('chat_steer', { conversationId, text, own }),
  tryNow: (conversationId: string) => call<boolean>('chat_try_now', { conversationId }),
  commitChanges: (conversationId: string, message: string) => call<string>('chat_code_commit', { conversationId, message }),
  importConversations: () => call<{ imported: number; skipped: number; source: string } | null>('chat_import_conversations'),
  deleteConversation: (id: string) => call<void>('chat_delete_conversation', { id }),
  search: (query: string) => call<SearchHit[]>('chat_search', { query }),
  trash: () => call<TrashItem[]>('chat_trash'),
  restoreConversation: (id: string) => call<void>('chat_restore_conversation', { id }),
  deleteForever: (id: string | null) => call<void>('chat_delete_forever', { id }),
  storageHealth: () => call<StorageHealth>('chat_storage_health'),
  recoverConversation: (id: string) => call<string>('chat_recover_conversation', { id }),
  contextBreakdown: (id: string) => call<ContextBreakdown>('chat_context_breakdown', { id }),
  forkConversation: (id: string, upto: Shown | null = null, withoutFiles = false, agentId: string | null = null) => call<string>('chat_fork_conversation', { id, upto, withoutFiles, agentId }),
  keepConversation: (id: string) => call<void>('chat_keep_conversation', { id }),
  exportConversation: (id: string) => call<boolean>('chat_export_conversation', { id }),

  projects: () => call<Project[]>('chat_list_projects'),
  saveProject: (project: Project) => call<Project[]>('chat_save_project', { project }),
  deleteProject: (id: string) => call<Project[]>('chat_delete_project', { id }),
  projectNotebook: (projectId: string) => call<NotebookView | null>('chat_project_notebook', { projectId }),
  projectNotebookVersion: (projectId: string, number: number) => call<string>('chat_project_notebook_version', { projectId, number }),
  saveProjectNotebook: (projectId: string, markdown: string, expected: string | null) => call<NotebookView | null>('chat_save_project_notebook', { projectId, markdown, expected }),
  restoreProjectNotebook: (projectId: string, number: number, expected: string | null) => call<NotebookView | null>('chat_restore_project_notebook', { projectId, number, expected }),
  refreshProjectNotebook: (projectId: string) => call<NotebookView | null>('chat_refresh_project_notebook', { projectId }),
  checkRules: (projectId: string) => call<{ rule: string; note: string; explanation: string }[]>('chat_rules_check', { projectId }),
  decisionNote: (projectId: string, id: string, rule: string | null) => call<string>('chat_decision_note', { projectId, id, rule }),
  projectDecisions: (projectId: string) => call<DecisionsView>('chat_project_decisions', { projectId }),
  addDecision: (projectId: string, text: string, at: DecisionAt | null = null) => call<DecisionsView>('chat_add_decision', { projectId, text, at }),
  acceptDecision: (projectId: string, id: string, text: string | null = null) => call<DecisionsView>('chat_accept_decision', { projectId, id, text }),
  declineDecision: (projectId: string, id: string) => call<DecisionsView>('chat_decline_decision', { projectId, id }),
  replaceDecision: (projectId: string, id: string, text: string) => call<DecisionsView>('chat_replace_decision', { projectId, id, text }),
  withdrawDecision: (projectId: string, id: string) => call<DecisionsView>('chat_withdraw_decision', { projectId, id }),
  // A project's tasks; an empty `projectId` is the person's own list (R4.9).
  projectTasks: (projectId: string) => call<TaskList>('chat_tasks', { projectId }),
  addTask: (projectId: string, title: string, due: string | null = null, remindAt: string | null = null, decisionId?: string) => call<TaskList>('chat_add_task', { projectId, title, due, remindAt, decisionId }),
  editTask: (projectId: string, id: string, edit: TaskEdit) => call<TaskList>('chat_edit_task', { projectId, id, edit }),
  setTaskDone: (projectId: string, id: string, done: boolean) => call<TaskList>('chat_set_task_done', { projectId, id, done }),
  removeTask: (projectId: string, id: string) => call<TaskList>('chat_remove_task', { projectId, id }),
  restoreTask: (projectId: string, task: ProjectTask) => call<TaskList>('chat_restore_task', { projectId, task }),
  reviewTasks: (projectId: string, accept: string[], decline: string[]) => call<TaskList>('chat_review_tasks', { projectId, accept, decline }),
  setNextTask: (projectId: string, id: string | null) => call<TaskList>('chat_set_next_task', { projectId, id }),
  setProjectState: (projectId: string, state: ProjectState) => call<TaskList>('chat_set_project_state', { projectId, state }),
  activityMonth: (day: string | null, project: string | null, offset: number) => call<ActivityMonth>('chat_activity_month', { day, project, offset }),
  tasksOverview: () => call<TasksOverview>('chat_tasks_overview'),
  projectContext: (projectId: string, conversationId: string | null) => call<ContextInUse>('chat_project_context', { projectId, conversationId }),

  instructions: () => call<Instructions>('chat_get_instructions'),
  saveInstructions: (instructions: Instructions) => call<void>('chat_save_instructions', { instructions }),
  previewInstructions: (instructions: Instructions, model: string, prompt: string) => call<string>('chat_preview_instructions', { instructions, model, prompt }),

  memories: () => call<Memories>('chat_get_memories'),
  /** A fact the user typed: in project `projectId` only when given (its page's Memories tab). */
  addMemory: (text: string, projectId: string | null = null) => call<Memories>('chat_add_memory', { text, projectId }),
  updateMemory: (id: string, text: string) => call<Memories>('chat_set_memory', { id, text }),
  deleteMemory: (id: string | null) => call<Memories>('chat_delete_memory', { id }),
  setMemoryEnabled: (enabled: boolean) => call<Memories>('chat_set_memory_enabled', { enabled }),

  skills: () => call<Skill[]>('chat_list_skills'),
  saveSkill: (name: string, description: string, body: string) => call<Skill[]>('chat_save_skill', { name, description, body }),
  deleteSkill: (name: string) => call<Skill[]>('chat_delete_skill', { name }),
  skillOrigin: (name: string) => call<SkillOrigin | null>('chat_skill_origin', { name }),
  setSkillEnabled: (name: string, enabled: boolean) => call<Skill[]>('chat_set_skill_enabled', { name, enabled }),
  importSkill: () => call<SkillImport | null>('chat_import_skill'),

  agents: () => call<Agent[]>('chat_list_agents'),
  agentTemplates: () => call<Agent[]>('chat_agent_templates'),
  agentNotebook: (id: string) => call<string>('chat_agent_notebook', { id }),
  saveAgentNotebook: (id: string, text: string) => call<void>('chat_save_agent_notebook', { id, text }),
  agentSpend: () => call<Record<string, AgentSpend>>('chat_agent_spend'),
  /** Drafts an agent, or, with `current`, revises that draft as `description` asks. */
  draftAgent: (description: string, current: Agent | null = null) => call<Agent>('chat_draft_agent', { description, current, uiLanguage: interfaceLanguage() }),
  agentNeeds: (description: string, tools: string[], askLocal: boolean) => call<AgentNeeds>('chat_agent_needs', { description, tools, askLocal }),
  usageMonth: () => call<AgentSpend>('chat_usage_month'),
  subagentTranscript: (callId: string, index: number) => call<{ kind: string; tool: string; input: string; output: string; isError: boolean }[]>('chat_subagent_transcript', { callId, index }),
  saveAgent: (agent: Agent) => call<Agent[]>('chat_save_agent', { agent }),
  deleteAgent: (id: string, keepTasks = false) => call<Agent[]>('chat_delete_agent', { id, keepTasks }),

  tasks: () => call<Task[]>('chat_list_tasks'),
  saveTask: (task: Omit<Task, 'schedule' | 'needsYou' | 'needsChoice' | 'folderRefused'>) => call<Task[]>('chat_save_task', { task }),
  /** Only for the routine's editor, where the person sees the instructions that are saved. */
  saveEditedTask: (task: Omit<Task, 'schedule' | 'needsYou' | 'needsChoice' | 'folderRefused'>) => call<Task[]>('chat_save_task', { task, own: true }),
  deleteTask: (id: string) => call<Task[]>('chat_delete_task', { id }),
  runTask: (id: string) => call<void>('chat_run_task', { id }),

  /** Answers an approval from the view of `conversationId`; the backend refuses another conversation's request. */
  respondApproval: (requestId: string, conversationId: string | null, approved: boolean, always = false) => call<void>('respond_tool_approval', { requestId, conversationId, approved, always }),

  connectors: () => call<ConnectorManifest[]>('get_tool_registry', {}),
  setConnectorEnabled: (connectorId: string, enabled: boolean) => call<void>('set_connector_enabled', { connectorId, enabled }),
  setToolPolicy: (connectorId: string, toolName: string, policy: string) => call<void>('set_tool_policy', { connectorId, toolName, policy }),
  alwaysAllowTool: (connectorId: string, toolName: string) => call<void>('always_allow_tool', { connectorId, toolName }),
  /** Signs in or connects; `attemptId` lets `cancelConnection` stop it. */
  connectConnector: (connectorId: string, attemptId: string, credentials: Record<string, unknown> | null = null) => call<void>('connect_connector', { connectorId, attemptId, credentials }),
  cancelConnection: (connectorId: string, attemptId: string) => call<void>('cancel_connector_connection', { connectorId, attemptId }),
  /** Signs out: forgets the connector's stored credentials and settings. */
  disconnectConnector: (connectorId: string) => call<void>('disconnect_connector', { connectorId }),
  /** Removes an MCP server the user added, with its secrets and cached tools. */
  removeMcpServer: (serverId: string) => call<void>('remove_mcp_server', { serverId }),

  /** The folder the person chooses in the system's dialog, at its real place. */
  pickDirectory: () => call<PickedFolder | null>('pick_directory'),
  /** Approves a folder just chosen in the picker for Code chats; returns it as stored. */
  approveCodeFolder: (dir: string) => call<string>('chat_approve_code_folder', { dir }),
  /** Lets one chat read a folder just chosen in the picker; returns the chat's folders. */
  addChatFolder: (conversationId: string, dir: string) => call<string[]>('chat_add_chat_folder', { conversationId, dir }),
  removeChatFolder: (conversationId: string, dir: string) => call<string[]>('chat_remove_chat_folder', { conversationId, dir }),
  /** Lets every chat read a folder just chosen in the picker. This and the next two answer the settings as they are then. */
  allowFolder: (dir: string) => call<AppSettings>('allow_folder', { dir }),
  /** The person's answer about a folder that is off, shown to them as `path`. */
  confirmFolder: (folderUse: FolderUse, path: string, allow: boolean) => call<AppSettings>('confirm_folder', { folderUse, path, allow }),
  forgetFolder: (folderUse: FolderUse, path: string) => call<AppSettings>('forget_folder', { folderUse, path }),
  appSettings: () => call<AppSettings>('get_app_settings'),
  saveAppSettings: (settings: AppSettings) => call<void>('save_app_settings', { settings }),
};

export interface AppSettings {
  /** Empty turns quick ask off. */
  search_shortcut: string;
  launch_at_startup: boolean;
  /** The folders every chat can read now. Saving settings never changes it, nor the other two lists. */
  filesystem_allowed_roots: string[];
  filesystem_write_enabled: boolean;
  bash_enabled: boolean;
  /** The folders approved for Code chats that can be used now. */
  code_folders: string[];
  /** Every folder the person allowed, also the ones that are off, with its real place. */
  folders: FolderView[];
  /** Sending messages and paying ask in every approval mode, scheduled runs included. */
  always_ask_to_send: boolean;
  /** Every built-in tool with each request; off, the occasional ones load on demand (audit M4). */
  send_all_tools: boolean;
  /** Widgets in answers turned off: the `show` tool leaves every request. */
  answer_widgets_off?: boolean;
}

export function newId(): string {
  return crypto.randomUUID();
}
