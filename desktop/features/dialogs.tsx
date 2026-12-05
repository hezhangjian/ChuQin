import {Scroll, signal, Text, View} from 'nsh';
import {
  act,
  activeModal,
  capturePreset,
  chooseWorkingFolder,
  currentSession,
  formatBytes,
  native,
  renameListTarget,
  section,
  selectedTodoId,
  snapshot,
  todoListId,
  writebackPreset,
  type AgentKind,
  type PruneReport,
  type TodoStatus,
} from '../state/store';
import {Button, CheckControl, Choice, Field, Modal} from '../ui/controls';

const defaultPresetByKind: Record<AgentKind, {arguments: string[]; executable: string}> = {
  acp: {arguments: ['acp'], executable: 'agy'},
  antigravity: {arguments: [], executable: 'agy'},
  claude_code: {arguments: [], executable: 'claude'},
  codex: {arguments: [], executable: 'codex'},
  custom: {arguments: [], executable: ''},
  gemini_cli: {arguments: [], executable: 'gemini'},
  open_code: {arguments: [], executable: 'opencode'},
};

const knownDefaultExecutables = new Set(['', 'agy', 'claude', 'codex', 'gemini', 'opencode']);

function SettingsModal() {
  const initial = snapshot().chat.state;
  const kind = signal<AgentKind>(initial.agent.kind);
  const executable = signal(initial.agent.executable);
  const argsText = signal(initial.agent.arguments.join(' '));
  const model = signal(initial.agent.model);
  const defaultDir = signal(initial.default_directory);

  const maxAgeDays = signal(String(initial.retention.max_age_days));
  const keepRecent = signal(String(initial.retention.keep_recent));
  const pruneArchivedOnly = signal(initial.retention.prune_archived_only);
  const cleanRemote = signal(initial.retention.clean_remote_sessions);
  const autoPrune = signal(initial.retention.auto_prune_on_startup);
  const pruneMessage = signal('');
  const error = signal('');

  const buildRetention = () => {
    const days = Math.max(1, Number.parseInt(maxAgeDays(), 10) || 30);
    const recent = Math.max(0, Number.parseInt(keepRecent(), 10) || 0);
    return {
      auto_prune_on_startup: autoPrune(),
      clean_remote_sessions: cleanRemote(),
      keep_recent: recent,
      max_age_days: days,
      prune_archived_only: pruneArchivedOnly(),
    };
  };

  const onKindChange = (next: string | null) => {
    if (!next) return;
    const nextKind = next as AgentKind;
    const prevKind = kind();
    kind.set(nextKind);
    const preset = defaultPresetByKind[nextKind];
    const detected = snapshot().chat.available_agents.find((a) => a.kind === nextKind);
    if (knownDefaultExecutables.has(executable().trim()) || executable().trim().startsWith('/')) {
      if (nextKind !== 'custom') {
        executable.set(detected?.resolved_path ?? preset.executable);
      }
    }
    if (prevKind === 'acp' && argsText().trim() === 'acp' && nextKind !== 'acp') {
      argsText.set('');
    } else if (nextKind === 'acp' && !argsText().trim()) {
      argsText.set('acp');
    }
  };

  const runPrune = (dryRun: boolean) => {
    try {
      const res = JSON.parse(
        native.chatPrune(
          JSON.stringify({
            dry_run: dryRun,
            policy: buildRetention(),
          })
        )
      ) as {report: PruneReport; snapshot: ReturnType<typeof snapshot>};
      snapshot.set(res.snapshot);
      if (dryRun) {
        pruneMessage.set(
          res.report.matched_sessions === 0
            ? '当前没有符合老化条件的旧对话。'
            : `演练结果：将清理 ${res.report.matched_sessions} 个对话，预计释放 ${formatBytes(res.report.reclaimable_bytes)}。`
        );
      } else {
        pruneMessage.set(
          `已清理 ${res.report.matched_sessions} 个对话，释放约 ${formatBytes(res.report.reclaimable_bytes)}（远端清理 ${res.report.remote_cleaned} 个）。`
        );
      }
      error.set('');
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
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
        retention: buildRetention(),
      };
      const raw = native.saveSettings(JSON.stringify(payload));
      snapshot.set(JSON.parse(raw));
      activeModal.set(null);
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  const stats = () => snapshot().chat.storage_stats;
  const installedSummary = () => {
    const installed = snapshot()
      .chat.available_agents.filter((a) => a.installed)
      .map((a) => a.default_executable);
    const unique = [...new Set(installed)];
    return unique.length > 0 ? `本机已检测：${unique.join('、')}` : '本机暂未在默认 PATH 检测到内置 CLI';
  };

  return (
    <Modal title="ChuQin 设置" close={() => activeModal.set(null)}>
      <Scroll class="max-h-[560px]" contentClass="gap-3.5 pr-1">
        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">默认本地 CLI Agent 引擎</Text>
          <Choice
            label="本地 CLI Agent 类型"
            value={kind()}
            items={[
              {title: 'ACP (Agent Client Protocol, 如 agy acp / opencode acp)', value: 'acp'},
              {title: 'Antigravity CLI (agy -p --output-format stream-json)', value: 'antigravity'},
              {title: 'Claude Code (claude -p --output-format stream-json)', value: 'claude_code'},
              {title: 'Codex CLI (codex exec --json)', value: 'codex'},
              {title: 'Gemini CLI (gemini -p --output-format stream-json)', value: 'gemini_cli'},
              {title: 'OpenCode (opencode run --format json)', value: 'open_code'},
              {title: '自定义命令 (stdin JSON -> stdout JSONL)', value: 'custom'},
            ]}
            onChange={onKindChange}
          />
          <Text class="text-[11px] text-muted-foreground">{installedSummary()}</Text>
        </View>

        <Field
          label="Agent 可执行文件"
          placeholder="例如 opencode、agy、codex、gemini、claude 或绝对路径"
          value={executable()}
          onChange={(v) => executable.set(v)}
        />

        <Field
          label="附加启动参数（可选，空格分隔）"
          placeholder="ACP 默认填 acp；或填 --full-auto 等参数"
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

        <View class="h-[1px] bg-border my-1" />

        <View class="gap-2">
          <Text class="text-xs font-medium text-foreground">存储与会话老化（GC）</Text>
          <Text class="text-[11px] text-muted-foreground">
            共 {stats().total_sessions} 个对话（活跃 {stats().active_sessions} / 归档 {stats().archived_sessions} / 置顶{' '}
            {stats().pinned_sessions}）· 磁盘占用 {formatBytes(stats().chats_bytes)}
          </Text>

          <View class="flex-row gap-3">
            <View class="flex-1">
              <Field label="老化天数阈值" value={maxAgeDays()} onChange={(v) => maxAgeDays.set(v)} />
            </View>
            <View class="flex-1">
              <Field label="至少保留最近条数" value={keepRecent()} onChange={(v) => keepRecent.set(v)} />
            </View>
          </View>

          <View class="flex-row items-center gap-2">
            <CheckControl
              label="仅清理已归档对话"
              checked={pruneArchivedOnly()}
              onChange={(v) => pruneArchivedOnly.set(v)}
            />
            <Text class="text-xs text-foreground">仅清理已归档对话（置顶与执行中永不删除）</Text>
          </View>

          <View class="flex-row items-center gap-2">
            <CheckControl
              label="联动清理远端 CLI 会话"
              checked={cleanRemote()}
              onChange={(v) => cleanRemote.set(v)}
            />
            <Text class="text-xs text-foreground">联动清理远端会话（如 agy conversations clean）</Text>
          </View>

          <View class="flex-row items-center gap-2">
            <CheckControl
              label="启动时自动执行老化清理"
              checked={autoPrune()}
              onChange={(v) => autoPrune.set(v)}
            />
            <Text class="text-xs text-foreground">启动时自动按规则清理旧对话</Text>
          </View>

          <View class="flex-row items-center gap-2">
            <Button label="预览可清理" variant="outline" onPress={() => runPrune(true)} />
            <Button label="立即清理旧对话" variant="outline" onPress={() => runPrune(false)} />
          </View>

          <If when={!!pruneMessage()}>
            <Text class="text-xs text-primary">{pruneMessage()}</Text>
          </If>
        </View>

        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>

        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="保存设置" variant="primary" onPress={save} />
        </View>
      </Scroll>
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

function RenameListModal() {
  const target = renameListTarget();
  const title = signal(target?.title ?? '');
  const error = signal('');

  const save = () => {
    if (!target) return;
    try {
      const raw = native.todoRenameList(target.id, title());
      snapshot.set(JSON.parse(raw));
      activeModal.set(null);
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Modal title="重命名清单" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <Field label="清单名称" value={title()} onChange={(v) => title.set(v)} onSubmit={save} />
        <Text class="text-xs text-muted-foreground">
          仅更新 Markdown 顶部标题，不改文件名，避免破坏既有双链。
        </Text>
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

function WritebackTodoModal() {
  const preset = writebackPreset();
  const linkedItem = () => snapshot().todos.items.find((t) => t.id === preset?.todoId);
  const noteText = signal(preset?.note ?? '');
  const nextStatus = signal<string>('__keep__');
  const error = signal('');

  const save = () => {
    if (!preset) return;
    try {
      const payload = {
        chat_session_id: preset.chatSessionId,
        note: noteText(),
        status: nextStatus() === '__keep__' ? null : (nextStatus() as TodoStatus),
      };
      const raw = native.todoAppendNote(preset.todoId, JSON.stringify(payload));
      snapshot.set(JSON.parse(raw));
      activeModal.set(null);
      selectedTodoId.set(preset.todoId);
      section.set('todo');
    } catch (err) {
      error.set(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Modal title="写回来源待办" close={() => activeModal.set(null)}>
      <View class="gap-3.5">
        <Text class="text-xs text-muted-foreground">
          目标待办：{linkedItem()?.title ?? preset?.todoId ?? '未找到'}
        </Text>

        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">同步更新状态</Text>
          <Choice
            label="同步更新状态"
            value={nextStatus()}
            items={[
              {title: '保持原状态', value: '__keep__'},
              {title: '进行中', value: 'active'},
              {title: '等待外部 (@waiting)', value: 'waiting'},
              {title: '已暂缓 (@paused)', value: 'paused'},
              {title: '已取消 (- [-])', value: 'cancelled'},
              {title: '已完成', value: 'done'},
            ]}
            onChange={(v) => {
              if (v) nextStatus.set(v);
            }}
          />
        </View>

        <Field
          label="追加到待办备注的结论或下一步"
          multiline
          placeholder="记录关键决定、产物路径或下一步行动…"
          value={noteText()}
          onChange={(v) => noteText.set(v)}
        />

        <If when={!!error()}>
          <Text class="text-xs text-destructive">{error()}</Text>
        </If>

        <View class="flex-row justify-end gap-2 pt-2">
          <Button label="取消" onPress={() => activeModal.set(null)} />
          <Button label="写回待办" variant="primary" onPress={save} />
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
      <If when={activeModal() === 'rename-list'}>
        <RenameListModal />
      </If>
      <If when={activeModal() === 'capture-todo'}>
        <CaptureTodoModal />
      </If>
      <If when={activeModal() === 'writeback-todo'}>
        <WritebackTodoModal />
      </If>
      <If when={activeModal() === 'rename-chat'}>
        <RenameChatModal />
      </If>
    </>
  );
}
