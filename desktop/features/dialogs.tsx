import {signal, Text, View} from 'nsh';
import {
  act,
  activeModal,
  capturePreset,
  chooseWorkingFolder,
  currentSession,
  native,
  section,
  snapshot,
  todoListId,
  type AgentKind,
} from '../state/store';
import {Button, Choice, Field, Modal} from '../ui/controls';

function SettingsModal() {
  const initial = snapshot().chat.state;
  const kind = signal<AgentKind>(initial.agent.kind);
  const executable = signal(initial.agent.executable);
  const argsText = signal(initial.agent.arguments.join(' '));
  const model = signal(initial.agent.model);
  const defaultDir = signal(initial.default_directory);
  const error = signal('');

  const onKindChange = (next: string | null) => {
    if (!next) return;
    const nextKind = next as AgentKind;
    kind.set(nextKind);
    if (nextKind === 'open_code' && (!executable().trim() || executable() === 'claude')) {
      executable.set('opencode');
    } else if (nextKind === 'claude_code' && (!executable().trim() || executable() === 'opencode')) {
      executable.set('claude');
    }
  };

  const save = () => {
    try {
      const payload = {
        agent: {
          arguments: argsText()
            .split(/\s+/)
            .map((s) => s.trim())
            .filter(Boolean),
          executable: executable().trim(),
          kind: kind(),
          model: model().trim(),
        },
        default_directory: defaultDir().trim(),
      };
      const raw = native.saveSettings(JSON.stringify(payload));
      snapshot.set(JSON.parse(raw));
      activeModal.set(null);
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Modal title="ChuQin 设置" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">本地 CLI Agent 类型</Text>
          <Choice
            label="本地 CLI Agent 类型"
            value={kind()}
            items={[
              {title: 'OpenCode (opencode run --format json)', value: 'open_code'},
              {title: 'Claude Code (claude -p --output-format stream-json)', value: 'claude_code'},
              {title: '自定义命令 (stdin JSON -> stdout JSONL)', value: 'custom'},
            ]}
            onChange={onKindChange}
          />
        </View>

        <Field
          label="Agent 可执行文件"
          placeholder="例如 opencode、claude 或绝对路径"
          value={executable()}
          onChange={(v) => executable.set(v)}
        />

        <Field
          label="附加启动参数（可选，空格分隔）"
          placeholder="例如 --dangerously-skip-permissions"
          value={argsText()}
          onChange={(v) => argsText.set(v)}
        />

        <Field
          label="指定模型（可选）"
          placeholder="留空则使用 CLI 默认模型"
          value={model()}
          onChange={(v) => model.set(v)}
        />

        <View class="gap-1.5">
          <Field label="聊天默认工作文件夹" value={defaultDir()} onChange={(v) => defaultDir.set(v)} />
          <View class="flex-row items-center gap-2">
            <Button
              icon="folder"
              label="选择文件夹…"
              onPress={() => void chooseWorkingFolder((picked) => defaultDir.set(picked))}
            />
            <Text class="flex-1 text-[11px] text-muted-foreground" style={{numberOfLines: 1}}>
              待办存储位置：{snapshot().todos.todo_dir}
            </Text>
          </View>
        </View>

        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>

        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="保存设置" variant="primary" onPress={save} />
        </View>
      </View>
    </Modal>
  );
}

function NewListModal() {
  const title = signal('');
  const error = signal('');

  const create = () => {
    try {
      const raw = native.todoCreateList(title());
      const next = JSON.parse(raw);
      snapshot.set(next);
      const created = next.todos.lists[next.todos.lists.length - 1];
      if (created) {
        todoListId.set(created.id);
      }
      activeModal.set(null);
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Modal title="新建待办清单" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <Field
          label="清单名称"
          placeholder="例如 工作、研发提效、家庭"
          value={title()}
          onChange={(v) => title.set(v)}
          onSubmit={create}
        />
        <Text class="text-xs text-muted-foreground">
          将在 {snapshot().todos.todo_dir} 下创建对应的独立 Markdown 文件。
        </Text>
        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>
        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="创建清单" variant="primary" disabled={!title().trim()} onPress={create} />
        </View>
      </View>
    </Modal>
  );
}

function CaptureTodoModal() {
  const preset = capturePreset();
  const title = signal(preset.title);
  const notes = signal(preset.notes);
  const listId = signal('Inbox');
  const dueDate = signal('');
  const myDay = signal(true);
  const important = signal(false);
  const error = signal('');

  const save = () => {
    try {
      const payload = {
        chat_session_id: preset.chatSessionId,
        directory: preset.directory,
        due_date: dueDate().trim() ? dueDate().trim() : null,
        important: important(),
        list_id: listId(),
        my_day: myDay(),
        notes: notes(),
        title: title(),
      };
      const raw = native.todoCreate(JSON.stringify(payload));
      snapshot.set(JSON.parse(raw));
      activeModal.set(null);
      section.set('todo');
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Modal title="收进待办" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <Field label="待办标题" value={title()} onChange={(v) => title.set(v)} onSubmit={save} />

        <View class="flex-row gap-2">
          <Button
            icon="sun"
            label={myDay() ? '已加入我的一天' : '加入我的一天'}
            selected={myDay()}
            variant="outline"
            onPress={() => myDay.set(!myDay())}
          />
          <Button
            icon="star"
            label={important() ? '已标重要' : '标记重要'}
            selected={important()}
            variant="outline"
            onPress={() => important.set(!important())}
          />
        </View>

        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">放入清单</Text>
          <Choice
            label="放入清单"
            value={listId()}
            items={snapshot().todos.lists.map((l) => ({title: l.title, value: l.id}))}
            onChange={(v) => {
              if (v) listId.set(v);
            }}
          />
        </View>

        <Field
          label="截止日期（可选 YYYY-MM-DD）"
          placeholder="例如 2026-12-05"
          value={dueDate()}
          onChange={(v) => dueDate.set(v)}
        />

        <Field label="备注说明" multiline value={notes()} onChange={(v) => notes.set(v)} />

        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>

        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="保存待办" variant="primary" disabled={!title().trim()} onPress={save} />
        </View>
      </View>
    </Modal>
  );
}

function RenameChatModal() {
  const sess = currentSession();
  const title = signal(sess?.title ?? '');
  const error = signal('');

  const save = () => {
    if (!sess) return;
    if (act(() => native.chatRename(sess.id, title()))) {
      activeModal.set(null);
    } else {
      error.set('请输入有效的对话标题');
    }
  };

  return (
    <Modal title="重命名对话" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <Field label="对话标题" value={title()} onChange={(v) => title.set(v)} onSubmit={save} />
        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>
        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="保存" variant="primary" disabled={!title().trim()} onPress={save} />
        </View>
      </View>
    </Modal>
  );
}

export function Dialogs() {
  return (
    <>
      <If when={activeModal() === 'settings'}>
        <SettingsModal />
      </If>
      <If when={activeModal() === 'new-list'}>
        <NewListModal />
      </If>
      <If when={activeModal() === 'capture-todo'}>
        <CaptureTodoModal />
      </If>
      <If when={activeModal() === 'rename-chat'}>
        <RenameChatModal />
      </If>
    </>
  );
}
