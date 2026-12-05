import {List, Scroll, signal, Text, View, type InputRef} from 'nsh';
import {
  act,
  activeModal,
  chooseWorkingFolder,
  handoffTodoToChat,
  native,
  openPathInSystem,
  openRenameList,
  searchQuery,
  selectedTodoId,
  shortPath,
  snapshot,
  todoListId,
  todoScope,
  todoStatusLabel,
  type TodoItem,
  type TodoScope,
  type TodoStatus,
} from '../state/store';
import {ActionMenu, Button, CheckControl, Choice, Empty, Field, QuickAddInput, Row, StarControl} from '../ui/controls';
import {Icon, type IconName} from '../ui/icons';

const smartScopes: {icon: IconName; id: TodoScope; label: string}[] = [
  {icon: 'sun', id: 'my_day', label: '我的一天'},
  {icon: 'inbox', id: 'inbox', label: '收集箱'},
  {icon: 'star', id: 'important', label: '重要'},
  {icon: 'calendar', id: 'planned', label: '计划中'},
  {icon: 'clock', id: 'waiting', label: '等待/暂缓'},
  {icon: 'todos', id: 'all', label: '全部待办'},
  {icon: 'check', id: 'completed', label: '已完成'},
];

const statusOptions: {title: string; value: TodoStatus}[] = [
  {title: '进行中', value: 'active'},
  {title: '等待外部 (@waiting)', value: 'waiting'},
  {title: '已暂缓 (@paused)', value: 'paused'},
  {title: '已取消 (- [-])', value: 'cancelled'},
  {title: '已完成', value: 'done'},
];

let quickInputRef: InputRef | undefined;
const quickTitle = signal('');

export function focusQuickTodo() {
  quickInputRef?.focus();
}

function isClosed(item: TodoItem): boolean {
  return item.status === 'done' || item.status === 'cancelled' || item.completed;
}

function isDeferred(item: TodoItem): boolean {
  return item.status === 'waiting' || item.status === 'paused';
}

function matchesScope(item: TodoItem, scope: TodoScope, today: string): boolean {
  switch (scope) {
    case 'my_day':
      if (isClosed(item)) {
        return item.completed_date === today && (item.my_day || item.due_date === today);
      }
      return !isDeferred(item) && (item.my_day || (!!item.due_date && item.due_date <= today));
    case 'inbox':
      return item.list_id === 'Inbox' && !isClosed(item);
    case 'important':
      return item.important && !isClosed(item);
    case 'planned':
      return !!item.due_date && !isClosed(item);
    case 'waiting':
      return isDeferred(item);
    case 'all':
      return !isClosed(item);
    case 'completed':
      return isClosed(item);
  }
}

function matchesSearch(item: TodoItem, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return (
    item.title.toLowerCase().includes(q) ||
    item.notes.toLowerCase().includes(q) ||
    item.list_title.toLowerCase().includes(q)
  );
}

function visibleItems(): TodoItem[] {
  const snap = snapshot().todos;
  const listFilter = todoListId();
  const scope = todoScope();
  const query = searchQuery();

  const filtered = snap.items.filter((item) => {
    if (!matchesSearch(item, query)) return false;
    if (listFilter) return item.list_id === listFilter;
    return matchesScope(item, scope, snap.today);
  });

  return filtered.sort((a, b) => {
    if (isClosed(a) !== isClosed(b)) return isClosed(a) ? 1 : -1;
    if (scope === 'planned' && a.due_date !== b.due_date) {
      return (a.due_date ?? '9999').localeCompare(b.due_date ?? '9999');
    }
    if (a.important !== b.important) return a.important ? -1 : 1;
    if (a.due_date && b.due_date && a.due_date !== b.due_date) {
      return a.due_date.localeCompare(b.due_date);
    }
    if (a.due_date && !b.due_date) return -1;
    if (!a.due_date && b.due_date) return 1;
    return 0;
  });
}

function scopeCount(scope: TodoScope): number {
  const snap = snapshot().todos;
  return snap.items.filter((item) => matchesScope(item, scope, snap.today)).length;
}

function submitQuickAdd() {
  const raw = quickTitle().trim();
  if (!raw) return;

  const listFilter = todoListId();
  const scope = todoScope();

  if (
    act(() =>
      native.todoCreateQuick(
        raw,
        listFilter ?? 'Inbox',
        !listFilter && scope === 'my_day',
        !listFilter && scope === 'important',
        !listFilter && scope === 'planned'
      )
    )
  ) {
    quickTitle.set('');
  }
}

function addDays(dateStr: string, days: number): string {
  const parts = dateStr.split('-').map(Number);
  if (parts.length !== 3) return dateStr;
  const dt = new Date(parts[0]!, parts[1]! - 1, parts[2]! + days);
  const y = dt.getFullYear();
  const m = String(dt.getMonth() + 1).padStart(2, '0');
  const d = String(dt.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function TodoNavigator() {
  const customLists = () => snapshot().todos.lists.filter((l) => !l.is_inbox);

  return (
    <View class="flex-1 py-3 gap-3">
      <View class="px-3 gap-0.5">
        <Each of={smartScopes} key={(s) => s.id}>
          {(scope) => (
            <Row
              icon={scope().icon}
              label={scope().label}
              selected={!todoListId() && todoScope() === scope().id}
              onPress={() => {
                todoListId.set(null);
                todoScope.set(scope().id);
                selectedTodoId.set(null);
              }}
              trailing={
                <If when={scopeCount(scope().id) > 0}>
                  <Text class="text-xs text-muted-foreground px-2">{scopeCount(scope().id)}</Text>
                </If>
              }
            />
          )}
        </Each>
      </View>

      <View class="h-[1px] bg-border mx-3" />

      <View class="flex-row items-center px-4">
        <Text class="flex-1 text-[11px] font-medium text-muted-foreground">我的清单</Text>
        <Button label="新建清单" icon="plus" iconOnly onPress={() => activeModal.set('new-list')} />
      </View>

      <Scroll class="flex-1" contentClass="px-3 gap-0.5">
        <Each of={customLists()} key={(l) => l.id}>
          {(list) => (
            <Row
              icon="folder"
              label={list().title}
              testID={`list:${list().id}`}
              selected={todoListId() === list().id}
              onPress={() => {
                todoListId.set(list().id);
                selectedTodoId.set(null);
              }}
              trailing={
                <View class="flex-row items-center gap-1">
                  <If when={list().active_count > 0}>
                    <Text class="text-xs text-muted-foreground px-1.5">{list().active_count}</Text>
                  </If>
                  <ActionMenu
                    label={`清单操作 ${list().title}`}
                    actions={[
                      {
                        icon: 'edit',
                        label: '重命名清单…',
                        run: () => openRenameList(list().id, list().title),
                      },
                      {
                        danger: true,
                        icon: 'trash',
                        label: '删除清单',
                        run: () => {
                          if (act(() => native.todoDeleteList(list().id))) {
                            if (todoListId() === list().id) {
                              todoListId.set(null);
                            }
                          }
                        },
                      },
                    ]}
                  />
                </View>
              }
            />
          )}
        </Each>
      </Scroll>

      <View class="px-3 pt-1">
        <Button
          align="start"
          icon="folder"
          label="打开 Todo 目录"
          onPress={() => void openPathInSystem(snapshot().todos.todo_dir)}
        />
      </View>
    </View>
  );
}

function TodoDetailPanel(props: {item: TodoItem}) {
  const editTitle = signal(props.item.title);
  const editNotes = signal(props.item.notes);
  const editDue = signal(props.item.due_date ?? '');
  const editDir = signal(props.item.directory ?? '');

  const current = () => snapshot().todos.items.find((t) => t.id === props.item.id) ?? props.item;
  const saveTextFields = () => {
    act(() =>
      native.todoUpdate(
        props.item.id,
        JSON.stringify({
          directory: editDir().trim() ? editDir().trim() : null,
          due_date: editDue().trim() ? editDue().trim() : null,
          notes: editNotes(),
          title: editTitle(),
        })
      )
    );
  };

  return (
    <View class="w-[332px] border-l border-border bg-sidebar">
      <View class="h-12 px-4 flex-row items-center border-b border-border gap-2">
        <Text class="flex-1 text-[13px] font-semibold text-foreground">待办详情</Text>
        <Button label="关闭详情" icon="close" iconOnly onPress={() => selectedTodoId.set(null)} />
      </View>

      <Scroll class="flex-1" contentClass="p-4 gap-4">
        <Field label="待办标题" value={editTitle()} onChange={(v) => editTitle.set(v)} onSubmit={saveTextFields} />

        <View class="flex-row gap-2">
          <Button
            icon="sun"
            label={current().my_day ? '已加入我的一天' : '加入我的一天'}
            selected={current().my_day}
            variant="outline"
            onPress={() => act(() => native.todoUpdate(props.item.id, JSON.stringify({my_day: !current().my_day})))}
          />
          <Button
            icon="star"
            label={current().important ? '已标重要' : '标记重要'}
            selected={current().important}
            variant="outline"
            onPress={() =>
              act(() => native.todoUpdate(props.item.id, JSON.stringify({important: !current().important})))
            }
          />
        </View>

        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">事项状态</Text>
          <Choice
            label="事项状态"
            value={current().status}
            items={statusOptions}
            onChange={(val) => {
              if (val) {
                act(() => native.todoUpdate(props.item.id, JSON.stringify({status: val})));
              }
            }}
          />
        </View>

        <View class="gap-1.5">
          <Text class="text-xs text-muted-foreground">所属清单</Text>
          <Choice
            label="所属清单"
            value={current().list_id}
            items={snapshot().todos.lists.map((l) => ({title: l.title, value: l.id}))}
            onChange={(val) => {
              if (val) {
                act(() => native.todoUpdate(props.item.id, JSON.stringify({list_id: val})));
              }
            }}
          />
        </View>

        <View class="gap-1.5">
          <Field
            label="截止日期 (YYYY-MM-DD)"
            placeholder="例如 2026-12-05"
            value={editDue()}
            onChange={(v) => editDue.set(v)}
            onSubmit={saveTextFields}
          />
          <View class="flex-row gap-1.5">
            <Button
              label="今天"
              onPress={() => {
                const d = snapshot().todos.today;
                editDue.set(d);
                act(() => native.todoUpdate(props.item.id, JSON.stringify({due_date: d})));
              }}
            />
            <Button
              label="明天"
              onPress={() => {
                const d = addDays(snapshot().todos.today, 1);
                editDue.set(d);
                act(() => native.todoUpdate(props.item.id, JSON.stringify({due_date: d})));
              }}
            />
            <If when={editDue() !== ''}>
              <Button
                label="清除"
                onPress={() => {
                  editDue.set('');
                  act(() => native.todoUpdate(props.item.id, JSON.stringify({due_date: null})));
                }}
              />
            </If>
          </View>
        </View>

        <View class="gap-1.5">
          <Field
            label="关联工作目录（可选）"
            placeholder="默认使用 $CHUQIN_DIR"
            value={editDir()}
            onChange={(v) => editDir.set(v)}
          />
          <View class="flex-row gap-1.5">
            <Button
              icon="folder"
              label="选择文件夹…"
              onPress={() =>
                void chooseWorkingFolder((picked) => {
                  editDir.set(picked);
                  act(() => native.todoUpdate(props.item.id, JSON.stringify({directory: picked})));
                })
              }
            />
            <If when={!!current().directory}>
              <Button label="打开目录" onPress={() => void openPathInSystem(current().directory!)} />
            </If>
          </View>
        </View>

        <Field
          label="备注说明"
          multiline
          placeholder="补充背景、验收点或参考链接…"
          value={editNotes()}
          onChange={(v) => editNotes.set(v)}
        />

        <View class="flex-row items-center gap-2 pt-1">
          <Button label="保存修改" variant="primary" onPress={saveTextFields} />
          <Button
            icon="chats"
            label={current().chat_session_id ? '打开关联对话' : '交给聊天推进'}
            variant="outline"
            onPress={() => {
              saveTextFields();
              handoffTodoToChat(props.item.id);
            }}
          />
        </View>

        <View class="h-[1px] bg-border my-1" />

        <Button
          icon="trash"
          label="删除待办"
          variant="danger"
          onPress={() => {
            if (act(() => native.todoDelete(props.item.id))) {
              selectedTodoId.set(null);
            }
          }}
        />
      </Scroll>
    </View>
  );
}

export function TodoSurface() {
  const headerTitle = () => {
    const listId = todoListId();
    if (listId) {
      return snapshot().todos.lists.find((l) => l.id === listId)?.title ?? listId;
    }
    return smartScopes.find((s) => s.id === todoScope())?.label ?? '待办';
  };

  const completedCount = () => snapshot().todos.items.filter((t) => isClosed(t)).length;
  const selectedItem = () => {
    const id = selectedTodoId();
    if (!id) return undefined;
    return snapshot().todos.items.find((t) => t.id === id);
  };

  return (
    <View class="flex-1 flex-row min-h-0 bg-background">
      <View class="flex-1 min-w-0">
        <View class="px-6 py-4 border-b border-border gap-1">
          <View class="flex-row items-center gap-3">
            <Text class="flex-1 text-xl font-semibold text-foreground">{headerTitle()}</Text>
            <If when={completedCount() > 0}>
              <Button
                icon="archive"
                label={`归档已完成 (${completedCount()})`}
                variant="outline"
                onPress={() => act(() => native.todoArchiveCompleted())}
              />
            </If>
          </View>
          <Text class="text-xs text-muted-foreground">
            {snapshot().todos.today} · {visibleItems().length} 项 · 纯文本保存于 {shortPath(snapshot().todos.todo_dir)}
          </Text>
        </View>

        <View class="px-6 pt-4 pb-2">
          <View class="flex-row items-center gap-2 px-3 rounded-lg border border-input bg-card shadow-xs">
            <Icon name="plus" size={16} active />
            <QuickAddInput
              ref={(r) => (quickInputRef = r)}
              value={quickTitle()}
              onChange={(v) => quickTitle.set(v)}
              onSubmit={submitQuickAdd}
              placeholder={`添加任务到「${headerTitle()}」（支持 ! @today @waiting due:YYYY-MM-DD）…`}
            />
            <Button label="添加" variant="primary" disabled={!quickTitle().trim()} onPress={submitQuickAdd} />
          </View>
        </View>

        <If
          when={visibleItems().length > 0}
          else={
            <Empty
              title={searchQuery() ? '没有匹配的待办' : '稳稳承托，今日清爽'}
              text={
                searchQuery()
                  ? '试试更换搜索词或切换左侧视图。'
                  : '在上方输入框随手记下一件事，所有待办自动同步为本地 Markdown。'
              }
            />
          }
        >
          <List
            class="flex-1"
            contentClass="px-6 py-2 gap-2"
            each={visibleItems()}
            keyExtractor={(t) => t.id}
            estimatedItemSize={64}
          >
            {(item) => (
              <View
                class={`flex-row items-center gap-2 px-3 py-2 rounded-lg border ${
                  selectedTodoId() === item().id ? 'border-primary bg-accent' : 'border-border bg-card'
                }`}
              >
                <CheckControl
                  testID={`todo-check:${item().id}`}
                  label={`完成 ${item().title}`}
                  checked={item().completed}
                  onChange={() => act(() => native.todoToggle(item().id))}
                />

                <View class="flex-1 min-w-0">
                  <Row
                    testID={`todo-row:${item().id}`}
                    label={item().title}
                    selected={selectedTodoId() === item().id}
                    onPress={() => selectedTodoId.set(selectedTodoId() === item().id ? null : item().id)}
                    subtitle={[
                      !todoListId() ? item().list_title : '',
                      item().status !== 'active' && item().status !== 'done' ? todoStatusLabel(item().status) : '',
                      item().my_day && todoScope() !== 'my_day' ? '☀ 我的一天' : '',
                      item().due_date
                        ? item().due_date! < snapshot().todos.today && !isClosed(item())
                          ? `逾期 ${item().due_date}`
                          : `截止 ${item().due_date}`
                        : '',
                      item().chat_session_id ? '已关联对话' : '',
                      item().notes ? '有备注' : '',
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  />
                </View>

                <Button
                  icon="chats"
                  iconOnly
                  label={item().chat_session_id ? `打开关联对话 ${item().title}` : `交给聊天推进 ${item().title}`}
                  onPress={() => handoffTodoToChat(item().id)}
                />

                <StarControl
                  testID={`todo-star:${item().id}`}
                  active={item().important}
                  label={item().important ? `取消重要 ${item().title}` : `标记重要 ${item().title}`}
                  onPress={() =>
                    act(() => native.todoUpdate(item().id, JSON.stringify({important: !item().important})))
                  }
                />
              </View>
            )}
          </List>
        </If>
      </View>

      <Each of={selectedItem() ? [selectedItem()!] : []} key={(t) => t.id}>
        {(item) => <TodoDetailPanel item={item()} />}
      </Each>
    </View>
  );
}
