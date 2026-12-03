import {keymap, mount, Text, View, type InputRef} from 'nsh';
import {Menu, titleBar, Window} from 'nsh/desktop';
import {ChatNavigator, ChatSurface, startNewChat} from './features/chat';
import {Dialogs} from './features/dialogs';
import {focusQuickTodo, TodoNavigator, TodoSurface} from './features/todo';
import {
  act,
  activeModal,
  native,
  navigatorVisible,
  notice,
  searchQuery,
  section,
  selectedTodoId,
  shortPath,
  snapshot,
  startPolling,
} from './state/store';
import {Button, NavButton, SearchInput} from './ui/controls';
import {Icon} from './ui/icons';

function App() {
  startPolling();
  let searchRef: InputRef | undefined;

  Window.setTitle('ChuQin');
  Window.setTitleBar({style: 'hidden', height: 44});
  Window.setFrame({size: {width: 1240, height: 820}});

  Menu.setApplicationMenu([
    {
      label: 'ChuQin',
      submenu: [
        {role: 'about'},
        {type: 'separator'},
        {label: '设置…', shortcut: 'mod+,', onSelect: () => activeModal.set('settings')},
        {role: 'quit'},
      ],
    },
    {
      label: '视图',
      submenu: [
        {label: '待办', shortcut: 'mod+1', onSelect: () => section.set('todo')},
        {label: '聊天', shortcut: 'mod+2', onSelect: () => section.set('chat')},
        {type: 'separator'},
        {
          label: '切换侧边栏',
          shortcut: 'mod+b',
          onSelect: () => navigatorVisible.set(!navigatorVisible()),
        },
      ],
    },
    {
      label: '编辑',
      submenu: [
        {role: 'undo'},
        {role: 'redo'},
        {type: 'separator'},
        {role: 'cut'},
        {role: 'copy'},
        {role: 'paste'},
        {role: 'selectAll'},
      ],
    },
  ]);

  keymap.bind('mod+1', () => section.set('todo'));
  keymap.bind('mod+2', () => section.set('chat'));
  keymap.bind('mod+b', () => navigatorVisible.set(!navigatorVisible()));
  keymap.bind('mod+n', () => {
    if (section() === 'todo') {
      focusQuickTodo();
    } else {
      startNewChat();
    }
  });
  keymap.bind('mod+k', () => {
    searchRef?.focus();
  });
  keymap.bind('mod+,', () => activeModal.set('settings'));
  keymap.bind('mod+w', () => {
    if (section() === 'todo' && selectedTodoId()) {
      selectedTodoId.set(null);
    }
  });

  return (
    <View class="flex-1 bg-background">
      <View
        desktop={{windowDrag: true}}
        class="flex-row items-center gap-3 bg-sidebar border-b border-border"
        style={{
          height: titleBar().height || 44,
          paddingLeft: titleBar().left + 12,
          paddingRight: titleBar().right + 12,
        }}
      >
        <Text class="text-[13px] font-semibold text-foreground">ChuQin</Text>
        <Button icon="panel" iconOnly label="切换导航栏" onPress={() => navigatorVisible.set(!navigatorVisible())} />

        <View class="flex-1" />

        <View class="w-72">
          <SearchInput
            ref={(r) => (searchRef = r)}
            label="搜索待办或对话"
            placeholder={section() === 'todo' ? '过滤待办事项   ⌘K' : '过滤聊天记录   ⌘K'}
            value={searchQuery()}
            onChange={(v) => searchQuery.set(v)}
          />
        </View>

        <View class="flex-1" />

        <View class="flex-row items-center gap-1.5 px-2">
          <View class="w-1.5 h-1.5 rounded-full bg-success" />
          <Text class="text-xs text-muted-foreground">{shortPath(snapshot().root_dir)}</Text>
        </View>
      </View>

      <View class="flex-1 flex-row min-h-0">
        <View class="w-16 bg-sidebar border-r border-border items-center py-3 gap-2">
          <NavButton icon="todos" label="待办" active={section() === 'todo'} onPress={() => section.set('todo')} />
          <NavButton icon="chats" label="聊天" active={section() === 'chat'} onPress={() => section.set('chat')} />
          <View class="flex-1" />
          <NavButton
            icon="settings"
            label="设置"
            active={activeModal() === 'settings'}
            onPress={() => activeModal.set('settings')}
          />
        </View>

        <If when={navigatorVisible()}>
          <View class="w-[228px] bg-sidebar border-r border-border">
            <If when={section() === 'todo'} else={<ChatNavigator />}>
              <TodoNavigator />
            </If>
          </View>
        </If>

        <View class="flex-1 min-w-0">
          <If when={section() === 'todo'} else={<ChatSurface />}>
            <TodoSurface />
          </If>
        </View>
      </View>

      <If when={!!(notice() || snapshot().chat.storage_error)}>
        <View class="flex-row items-center px-4 py-2 bg-muted border-t border-border gap-2">
          <Text class="flex-1 text-xs text-foreground">{snapshot().chat.storage_error ?? notice()}</Text>
          <If when={!!snapshot().chat.storage_error}>
            <Button label="重试保存" onPress={() => act(() => native.flush())} />
          </If>
          <Button icon="close" iconOnly label="关闭提示" onPress={() => notice.set('')} />
        </View>
      </If>

      <View class="h-6 px-4 flex-row items-center gap-2 border-t border-border bg-sidebar">
        <Icon name="check" size={12} />
        <Text class="flex-1 text-[11px] text-muted-foreground" style={{numberOfLines: 1}}>
          稳稳承托 · 待办文件：{snapshot().todos.todo_dir}
        </Text>
        <If when={snapshot().chat.running.length > 0}>
          <Text class="text-[11px] text-primary">{snapshot().chat.running.length} 个对话执行中</Text>
        </If>
      </View>

      <Dialogs />
    </View>
  );
}

mount(App);
