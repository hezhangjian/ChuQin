import {AppBackend, SystemDialogs} from 'chuqin/native';
import {cleanup, signal} from 'nsh';

export type TodoScope = 'my_day' | 'inbox' | 'important' | 'planned' | 'waiting' | 'all' | 'completed';

export type TodoStatus = 'active' | 'waiting' | 'paused' | 'cancelled' | 'done';

export interface TodoItem {
  chat_session_id: string | null;
  completed: boolean;
  completed_date: string | null;
  directory: string | null;
  due_date: string | null;
  id: string;
  important: boolean;
  list_id: string;
  list_title: string;
  my_day: boolean;
  notes: string;
  status: TodoStatus;
  title: string;
}

export interface TodoListSummary {
  active_count: number;
  completed_count: number;
  id: string;
  is_inbox: boolean;
  title: string;
}

export interface TodoSnapshot {
  items: TodoItem[];
  lists: TodoListSummary[];
  today: string;
  todo_dir: string;
}

export type AgentKind = 'acp' | 'antigravity' | 'claude_code' | 'codex' | 'custom' | 'gemini_cli' | 'open_code';

export interface AgentConfig {
  arguments: string[];
  executable: string;
  kind: AgentKind;
  model: string;
}

export interface DetectedAgent {
  default_arguments: string[];
  default_executable: string;
  installed: boolean;
  kind: AgentKind;
  label: string;
  resolved_path: string | null;
}

export interface RetentionPolicy {
  auto_prune_on_startup: boolean;
  clean_remote_sessions: boolean;
  keep_recent: number;
  max_age_days: number;
  prune_archived_only: boolean;
}

export interface StorageStats {
  active_sessions: number;
  archived_sessions: number;
  chats_bytes: number;
  pinned_sessions: number;
  prunable_sessions: number;
  reclaimable_bytes: number;
  total_sessions: number;
}

export interface PruneReport {
  dry_run: boolean;
  matched_ids: string[];
  matched_sessions: number;
  reclaimable_bytes: number;
  remote_cleaned: number;
}

export type EntryKind = 'user' | 'assistant' | 'tool' | 'notice' | 'error';

export interface ChatEntry {
  details: string;
  failed: boolean;
  id: string;
  kind: EntryKind;
  text: string;
}

export interface ChatSession {
  agent: AgentConfig;
  archived: boolean;
  created_at: number;
  directory: string;
  draft: string;
  entries: ChatEntry[];
  id: string;
  linked_todo_id: string | null;
  pinned: boolean;
  remote_session_id: string | null;
  status: 'idle' | 'running' | 'failed' | 'interrupted';
  title: string;
  updated_at: number;
}

export interface ChatStoreState {
  agent: AgentConfig;
  default_directory: string;
  new_agent: AgentConfig | null;
  new_directory: string | null;
  new_draft: string;
  pending_todo_id: string | null;
  recent_directories: string[];
  retention: RetentionPolicy;
  selected_session_id: string | null;
  sessions: ChatSession[];
  version: number;
}

export interface ControllerSnapshot {
  available_agents: DetectedAgent[];
  blocked: boolean;
  running: string[];
  state: ChatStoreState;
  stopping: string[];
  storage_error: string | null;
  storage_stats: StorageStats;
}

export interface AppSnapshot {
  chat: ControllerSnapshot;
  root_dir: string;
  todos: TodoSnapshot;
}

export type ModalKind =
  | null
  | 'settings'
  | 'new-list'
  | 'rename-list'
  | 'capture-todo'
  | 'writeback-todo'
  | 'rename-chat';

export const native = new AppBackend();
export const snapshot = signal<AppSnapshot>(JSON.parse(native.snapshot()) as AppSnapshot);

export const section = signal<'todo' | 'chat'>('todo');
export const navigatorVisible = signal(true);
export const searchQuery = signal('');
export const notice = signal('');
export const activeModal = signal<ModalKind>(null);

export const todoScope = signal<TodoScope>('my_day');
export const todoListId = signal<string | null>(null);
export const selectedTodoId = signal<string | null>(null);

export const chatFilter = signal<'active' | 'archived'>('active');
export const draftSignal = signal<string>(currentDraftFrom(snapshot()));

export interface CaptureTodoPreset {
  chatSessionId: string | null;
  directory: string | null;
  notes: string;
  title: string;
}

export const capturePreset = signal<CaptureTodoPreset>({
  chatSessionId: null,
  directory: null,
  notes: '',
  title: '',
});

export interface WritebackTodoPreset {
  chatSessionId: string;
  note: string;
  todoId: string;
}

export const writebackPreset = signal<WritebackTodoPreset | null>(null);
export const renameListTarget = signal<{id: string; title: string} | null>(null);

function currentDraftFrom(snap: AppSnapshot): string {
  const selectedId = snap.chat.state.selected_session_id;
  if (!selectedId) return snap.chat.state.new_draft;
  const sess = snap.chat.state.sessions.find((s) => s.id === selectedId);
  return sess ? sess.draft : '';
}

export function applySnapshot(raw: string, syncDraft = false) {
  const parsed = JSON.parse(raw) as AppSnapshot;
  snapshot.set(parsed);
  if (syncDraft) {
    draftSignal.set(currentDraftFrom(parsed));
  }
}

export function act(fn: () => string, syncDraft = false): boolean {
  try {
    const raw = fn();
    applySnapshot(raw, syncDraft);
    notice.set('');
    return true;
  } catch (err) {
    notice.set(err instanceof Error ? err.message : String(err));
    return false;
  }
}

export function startPolling() {
  const timer = setInterval(() => {
    const updated = native.poll();
    if (updated) {
      applySnapshot(updated, false);
    }
  }, 150);
  cleanup(() => clearInterval(timer));
}

export function currentSession(): ChatSession | undefined {
  const state = snapshot().chat.state;
  if (!state.selected_session_id) return undefined;
  return state.sessions.find((s) => s.id === state.selected_session_id);
}

export function updateDraft(text: string) {
  draftSignal.set(text);
  native.chatDraft(text);
}

export function sendChat(explicitPrompt?: string) {
  const ok = act(() => native.chatSend(explicitPrompt ?? null), true);
  if (ok) {
    draftSignal.set('');
  }
}

export function handoffTodoToChat(todoId: string) {
  if (act(() => native.chatFromTodo(todoId), true)) {
    section.set('chat');
  }
}

export function openCaptureFromChat(session: ChatSession, entryText?: string) {
  const lines = (entryText ?? session.title)
    .split('\n')
    .map((l) => l.replace(/^[#>*\-\s]+/, '').trim())
    .filter(Boolean);
  const suggestedTitle = (lines[0] ?? session.title).slice(0, 80);
  capturePreset.set({
    chatSessionId: session.id,
    directory: session.directory,
    notes: entryText ? entryText.slice(0, 1200) : '',
    title: suggestedTitle,
  });
  activeModal.set('capture-todo');
}

export function openWritebackToTodo(session: ChatSession, entryText?: string) {
  if (!session.linked_todo_id) return;
  writebackPreset.set({
    chatSessionId: session.id,
    note: (entryText ?? '').trim().slice(0, 1200),
    todoId: session.linked_todo_id,
  });
  activeModal.set('writeback-todo');
}

export function openRenameList(id: string, title: string) {
  renameListTarget.set({id, title});
  activeModal.set('rename-list');
}

export function agentKindLabel(kind: AgentKind): string {
  switch (kind) {
    case 'acp':
      return 'ACP';
    case 'antigravity':
      return 'Antigravity';
    case 'claude_code':
      return 'Claude Code';
    case 'codex':
      return 'Codex CLI';
    case 'custom':
      return '自定义 Agent';
    case 'gemini_cli':
      return 'Gemini CLI';
    default:
      return 'OpenCode';
  }
}

export function todoStatusLabel(status: TodoStatus): string {
  switch (status) {
    case 'waiting':
      return '等待外部';
    case 'paused':
      return '已暂缓';
    case 'cancelled':
      return '已取消';
    case 'done':
      return '已完成';
    default:
      return '进行中';
  }
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export async function chooseWorkingFolder(onPicked: (folder: string) => void) {
  const picked = await SystemDialogs.chooseFolder();
  if (picked) {
    onPicked(picked);
  }
}

export async function openPathInSystem(path: string) {
  try {
    await SystemDialogs.openPath(path);
  } catch (err) {
    notice.set(err instanceof Error ? err.message : String(err));
  }
}

export async function exportSessionMarkdown(sessionId: string) {
  try {
    const exported = JSON.parse(native.chatExport(sessionId)) as {filename: string; markdown: string};
    const saved = await SystemDialogs.saveMarkdown(exported.filename, exported.markdown);
    if (saved) {
      notice.set(`已导出至 ${saved}`);
    }
  } catch (err) {
    notice.set(err instanceof Error ? err.message : String(err));
  }
}

export function shortPath(fullPath: string): string {
  const root = snapshot().root_dir;
  if (fullPath === root) return '$CHUQIN_DIR';
  if (fullPath.startsWith(root + '/')) {
    return fullPath.slice(root.length + 1);
  }
  const parts = fullPath.split(/[/\\]/).filter(Boolean);
  if (parts.length <= 2) return fullPath;
  return `…/${parts.slice(-2).join('/')}`;
}
