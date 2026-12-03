import {AppBackend, SystemDialogs} from 'chuqin/native';
import {cleanup, signal} from 'nsh';

export type TodoScope = 'my_day' | 'inbox' | 'important' | 'planned' | 'all' | 'completed';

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

export type AgentKind = 'open_code' | 'claude_code' | 'custom';

export interface AgentConfig {
  arguments: string[];
  executable: string;
  kind: AgentKind;
  model: string;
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
  new_directory: string | null;
  new_draft: string;
  pending_todo_id: string | null;
  recent_directories: string[];
  selected_session_id: string | null;
  sessions: ChatSession[];
  version: number;
}

export interface ControllerSnapshot {
  blocked: boolean;
  running: string[];
  state: ChatStoreState;
  stopping: string[];
  storage_error: string | null;
}

export interface AppSnapshot {
  chat: ControllerSnapshot;
  root_dir: string;
  todos: TodoSnapshot;
}

export type ModalKind = null | 'settings' | 'new-list' | 'capture-todo' | 'rename-chat';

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
