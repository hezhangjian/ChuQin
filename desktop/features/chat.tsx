import {Clipboard, List, Scroll, signal, Text, View, type InputRef} from 'nsh';
import {
  act,
  activeModal,
  agentKindLabel,
  chatFilter,
  chooseWorkingFolder,
  currentSession,
  draftSignal,
  exportSessionMarkdown,
  native,
  openCaptureFromChat,
  openPathInSystem,
  openWritebackToTodo,
  searchQuery,
  section,
  selectedTodoId,
  sendChat,
  shortPath,
  snapshot,
  updateDraft,
  type AgentKind,
  type ChatSession,
} from '../state/store';
import {ActionMenu, Button, Choice, ComposerInput, Hint, Markdown, Row, Suggestion} from '../ui/controls';
import {Icon} from '../ui/icons';

let composerRef: InputRef | undefined;
const expandedTools = signal<Record<string, boolean>>({});

export function focusComposer() {
  composerRef?.focus();
}

export function startNewChat() {
  if (act(() => native.chatSelect(null), true)) {
    composerRef?.focus();
  }
}

function prepareStarter(text: string) {
  updateDraft(text);
  composerRef?.focus();
}

function visibleSessions(): ChatSession[] {
  const showArchived = chatFilter() === 'archived';
  const q = searchQuery().trim().toLowerCase();
  return snapshot()
    .chat.state.sessions.filter((s) => {
      if (s.archived !== showArchived) return false;
      if (!q) return true;
      return (
        s.title.toLowerCase().includes(q) ||
        s.directory.toLowerCase().includes(q) ||
        s.entries.some((e) => e.text.toLowerCase().includes(q))
      );
    })
    .sort((a, b) => {
      if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
      return b.updated_at - a.updated_at;
    });
}

function agentLabel(kind: AgentKind): string {
  return agentKindLabel(kind);
}

function quickAgentItems() {
  const state = snapshot().chat.state;
  const detected = snapshot().chat.available_agents;
  const items: {title: string; value: string}[] = [
    {title: `默认 (${agentKindLabel(state.agent.kind)})`, value: '__default__'},
  ];
  for (const agent of detected) {
    const suffix = agent.installed ? ' ✓' : '';
    items.push({title: `${agentKindLabel(agent.kind)}${suffix}`, value: agent.kind});
  }
  return items;
}

function switchNewChatAgent(selected: string | null) {
  if (!selected || selected === '__default__') {
    act(() => native.chatSetAgent(null));
    return;
  }
  const detected = snapshot().chat.available_agents.find((a) => a.kind === selected);
  if (!detected) return;
  const payload = {
    arguments: detected.default_arguments,
    executable: detected.resolved_path ?? detected.default_executable,
    kind: detected.kind,
    model: '',
  };
  act(() => native.chatSetAgent(JSON.stringify(payload)));
}

export function ChatNavigator() {
  const runningIds = () => snapshot().chat.running;

  return (
    <View class="flex-1 py-3 gap-3">
      <View class="flex-row items-center px-4 gap-2">
        <Text class="flex-1 text-[13px] font-semibold text-foreground">聊天</Text>
        <Button icon="plus" label="新对话" onPress={startNewChat} variant="primary" />
      </View>

      <View class="flex-row px-3 gap-1">
        <Button label="活跃对话" selected={chatFilter() === 'active'} onPress={() => chatFilter.set('active')} />
        <Button label="已归档" selected={chatFilter() === 'archived'} onPress={() => chatFilter.set('archived')} />
      </View>

      <Scroll class="flex-1" contentClass="px-3 gap-1">
        <If
          when={visibleSessions().length > 0}
          else={
            <View class="px-2 py-6">
              <Text class="text-xs text-muted-foreground">
                {chatFilter() === 'archived' ? '暂无已归档对话' : '还没有对话，点击右上角开始。'}
              </Text>
            </View>
          }
        >
          <Each of={visibleSessions()} key={(s) => s.id}>
            {(sess) => (
              <Row
                icon="chats"
                testID={`session:${sess().id}`}
                label={sess().pinned ? `★ ${sess().title}` : sess().title}
                subtitle={
                  runningIds().includes(sess().id)
                    ? `执行中 · ${shortPath(sess().directory)}`
                    : shortPath(sess().directory)
                }
                selected={snapshot().chat.state.selected_session_id === sess().id}
                onPress={() => act(() => native.chatSelect(sess().id), true)}
              />
            )}
          </Each>
        </If>
      </Scroll>
    </View>
  );
}

function ChatComposerBox() {
  const sess = () => currentSession();
  const isRunning = () => !!sess() && snapshot().chat.running.includes(sess()!.id);
  const isStopping = () => !!sess() && snapshot().chat.stopping.includes(sess()!.id);
  const activeDir = () =>
    sess()?.directory ?? snapshot().chat.state.new_directory ?? snapshot().chat.state.default_directory;
  const activeAgentKind = () =>
    (sess()?.agent ?? snapshot().chat.state.new_agent ?? snapshot().chat.state.agent).kind;
  const selectedNewAgentKey = () => snapshot().chat.state.new_agent?.kind ?? '__default__';

  return (
    <View class="gap-2">
      <If when={isRunning()}>
        <View class="flex-row items-center gap-2 px-1">
          <View class="w-2 h-2 rounded-full bg-primary" />
          <Text class="flex-1 text-xs text-primary">
            {isStopping() ? '正在停止执行…' : 'Agent 正在工作目录中执行任务…'}
          </Text>
        </View>
      </If>

      <View class="rounded-xl border border-input bg-card p-3 gap-2 shadow-sm">
        <If
          when={sess()?.archived}
          else={
            <>
              <ComposerInput
                ref={(r) => (composerRef = r)}
                value={draftSignal()}
                onChange={updateDraft}
                send={() => {
                  if (!isRunning()) sendChat();
                }}
              />
              <View class="flex-row items-center gap-2">
                <If
                  when={!sess()}
                  else={
                    <Button
                      icon="settings"
                      label={agentLabel(activeAgentKind())}
                      onPress={() => activeModal.set('settings')}
                    />
                  }
                >
                  <View class="w-44">
                    <Choice
                      compact
                      label="选择 Agent 引擎"
                      value={selectedNewAgentKey()}
                      items={quickAgentItems()}
                      onChange={switchNewChatAgent}
                    />
                  </View>
                  <Button icon="settings" iconOnly label="Agent 与老化设置" onPress={() => activeModal.set('settings')} />
                </If>
                <View class="flex-1" />
                <If when={(sess()?.status === 'failed' || sess()?.status === 'interrupted') && !!sess()?.remote_session_id}>
                  <Button
                    icon="refresh"
                    label="重建上下文续聊"
                    onPress={() => act(() => native.chatResetRemote(sess()!.id), true)}
                  />
                </If>
                <If when={sess()?.status === 'failed' || sess()?.status === 'interrupted'}>
                  <Button
                    label="编辑后重试"
                    disabled={!!draftSignal().trim()}
                    onPress={() => act(() => native.chatRetry(), true)}
                  />
                </If>
                <If
                  when={isRunning()}
                  else={
                    <Button
                      icon="send"
                      label="发送"
                      variant="primary"
                      disabled={!draftSignal().trim() || snapshot().chat.blocked}
                      onPress={() => sendChat()}
                    />
                  }
                >
                  <Button
                    icon="stop"
                    label="停止"
                    variant="outline"
                    disabled={isStopping()}
                    onPress={() => act(() => native.chatStop(sess()!.id))}
                  />
                </If>
              </View>
            </>
          }
        >
          <View class="p-2 gap-2">
            <Text class="text-[13px] text-muted-foreground">此对话已归档，恢复后可继续交流。</Text>
            <Button icon="archive" label="恢复对话" onPress={() => act(() => native.chatArchive(sess()!.id, false))} />
          </View>
        </If>
      </View>

      <View class="flex-row items-center gap-2 px-1">
        <Icon name="folder" size={14} />
        <If
          when={!sess()}
          else={
            <View class="flex-1" tooltip={<Hint text={activeDir()} />}>
              <Text class="text-xs text-muted-foreground" style={{numberOfLines: 1}}>
                {activeDir()}
              </Text>
            </View>
          }
        >
          <View class="w-56">
            <Choice
              compact
              label="选择工作目录"
              value={activeDir()}
              items={snapshot().chat.state.recent_directories.map((dir) => ({
                title: shortPath(dir),
                value: dir,
              }))}
              onChange={(val) => {
                if (val) act(() => native.chatSetDirectory(val));
              }}
            />
          </View>
          <Button
            label="浏览文件夹…"
            onPress={() =>
              void chooseWorkingFolder((picked) => {
                act(() => native.chatSetDirectory(picked));
              })
            }
          />
          <View class="flex-1" />
        </If>
        <Text class="text-[11px] text-muted-foreground">Enter 发送 · Shift+Enter 换行</Text>
      </View>
    </View>
  );
}

export function ChatSurface() {
  const sess = () => currentSession();
  const isRunning = () => !!sess() && snapshot().chat.running.includes(sess()!.id);

  return (
    <View class="flex-1 min-w-0 bg-background">
      <If
        when={sess()}
        else={
          <View class="flex-1 justify-center items-center px-10 py-8">
            <View class="w-full max-w-[780px] gap-6">
              <View class="gap-2 px-1">
                <Text class="text-xs text-muted-foreground">
                  当前目录：{shortPath(snapshot().chat.state.new_directory ?? snapshot().chat.state.default_directory)}
                </Text>
                <Text class="text-[26px] font-semibold text-foreground">今天，想推进什么？</Text>
                <Text class="text-sm text-muted-foreground">
                  在本地目录上下文中和 Agent 协作，讨论出的结论可随时一键收进待办。
                </Text>
              </View>

              <ChatComposerBox />

              <View class="flex-row gap-3">
                <Suggestion
                  icon="todos"
                  disabled={!!draftSignal().trim()}
                  title="梳理今日待办"
                  detail="查看 Todo 目录并规划优先级"
                  press={() =>
                    prepareStarter('读取当前工作区 Todo 目录中的未完成事项，帮我梳理今天最优先推进的三件事。')
                  }
                />
                <Suggestion
                  icon="folder"
                  disabled={!!draftSignal().trim()}
                  title="整理资料结构"
                  detail="理解当前目录内容并给出建议"
                  press={() =>
                    prepareStarter('查看当前目录结构与近期文稿，先给出清晰的整理或归档建议，暂不直接改动文件。')
                  }
                />
                <Suggestion
                  icon="edit"
                  disabled={!!draftSignal().trim()}
                  title="起草方案初稿"
                  detail="结合已有背景材料快速成稿"
                  press={() =>
                    prepareStarter('结合当前目录中的相关背景资料，先帮我对齐目标和关键边界，再起草方案提纲。')
                  }
                />
              </View>
            </View>
          </View>
        }
      >
        <View class="h-14 px-6 flex-row items-center gap-3 border-b border-border">
          <View class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[14px] font-semibold text-foreground" style={{numberOfLines: 1}}>
              {sess()?.title}
            </Text>
            <View class="flex-row items-center gap-2">
              <Text class="text-[11px] text-muted-foreground" style={{numberOfLines: 1}}>
                {sess()?.directory}
              </Text>
            </View>
          </View>

          <If when={!!sess()?.linked_todo_id}>
            <Button
              icon="edit"
              label="写回来源待办…"
              onPress={() => {
                const lastAssistant = [...(sess()?.entries ?? [])]
                  .reverse()
                  .find((e) => e.kind === 'assistant');
                openWritebackToTodo(sess()!, lastAssistant?.text);
              }}
            />
            <Button
              icon="todos"
              label="查看来源待办"
              onPress={() => {
                selectedTodoId.set(sess()!.linked_todo_id);
                section.set('todo');
              }}
            />
          </If>

          <Button
            icon="folder"
            iconOnly
            label="打开工作目录"
            onPress={() => void openPathInSystem(sess()!.directory)}
          />

          <Button
            icon="pin"
            iconOnly
            label={sess()?.pinned ? '取消置顶' : '置顶对话'}
            selected={sess()?.pinned}
            onPress={() => act(() => native.chatPin(sess()!.id, !sess()!.pinned))}
          />

          <ActionMenu
            label="会话操作"
            actions={[
              {
                icon: 'todos',
                label: '收进待办…',
                run: () => openCaptureFromChat(sess()!),
              },
              {
                icon: 'edit',
                label: '重命名对话…',
                run: () => activeModal.set('rename-chat'),
              },
              {
                icon: 'export',
                label: '导出 Markdown…',
                run: () => void exportSessionMarkdown(sess()!.id),
              },
              {
                disabled: isRunning(),
                icon: 'archive',
                label: sess()?.archived ? '恢复对话' : '归档对话',
                run: () => act(() => native.chatArchive(sess()!.id, !sess()!.archived)),
              },
              {
                danger: true,
                disabled: isRunning(),
                icon: 'trash',
                label: '删除对话',
                run: () => act(() => native.chatDelete(sess()!.id), true),
              },
            ]}
          />
        </View>

        <List
          class="flex-1"
          contentClass="px-8 py-6 gap-5"
          each={sess()?.entries ?? []}
          keyExtractor={(e) => e.id}
          estimatedItemSize={110}
        >
          {(entry) => (
            <View class="w-full max-w-[780px] self-center gap-2" selectable>
              <If
                when={entry().kind === 'user'}
                else={
                  <If
                    when={entry().kind === 'tool'}
                    else={
                      <View class="gap-1.5">
                        <View class="flex-row items-center gap-2">
                          <View class="w-6 h-6 rounded-md bg-accent items-center justify-center">
                            <Icon name="chats" size={14} active />
                          </View>
                          <Text class="flex-1 text-xs font-medium text-muted-foreground">
                            {entry().kind === 'assistant'
                              ? agentLabel(sess()!.agent.kind)
                              : entry().kind === 'error'
                                ? '执行错误'
                                : '提示'}
                          </Text>
                          <If when={entry().kind === 'assistant'}>
                            <If when={!!sess()?.linked_todo_id}>
                              <Button
                                icon="edit"
                                label="写回此条…"
                                onPress={() => openWritebackToTodo(sess()!, entry().text)}
                              />
                            </If>
                            <Button
                              icon="todos"
                              label="收进待办…"
                              onPress={() => openCaptureFromChat(sess()!, entry().text)}
                            />
                            <Button
                              icon="copy"
                              iconOnly
                              label="复制回复"
                              onPress={() => void Clipboard.writeText(entry().text)}
                            />
                          </If>
                        </View>
                        <View class="pl-8">
                          <If
                            when={entry().kind === 'assistant'}
                            else={
                              <View class="rounded-lg border border-border bg-muted p-3">
                                <Text
                                  class={
                                    entry().kind === 'error'
                                      ? 'text-[13px] text-destructive'
                                      : 'text-[13px] text-muted-foreground'
                                  }
                                >
                                  {entry().text}
                                </Text>
                              </View>
                            }
                          >
                            <Markdown text={entry().text} />
                          </If>
                        </View>
                      </View>
                    }
                  >
                    <View class="pl-8">
                      <View class="rounded-lg border border-border bg-sidebar px-3 py-2 gap-2">
                        <Row
                          icon="chevron"
                          label={entry().text}
                          subtitle={entry().failed ? '执行失败' : undefined}
                          onPress={() =>
                            expandedTools.set({
                              ...expandedTools(),
                              [entry().id]: !expandedTools()[entry().id],
                            })
                          }
                        />
                        <If when={!!expandedTools()[entry().id] && !!entry().details.trim()}>
                          <Text class="text-xs text-muted-foreground px-2 pb-1">{entry().details}</Text>
                        </If>
                      </View>
                    </View>
                  </If>
                }
              >
                <View class="self-end max-w-[640px] rounded-2xl bg-accent px-4 py-2.5">
                  <Text class="text-[13px] text-foreground">{entry().text}</Text>
                </View>
              </If>
            </View>
          )}
        </List>

        <View class="px-8 py-4 border-t border-border">
          <View class="w-full max-w-[780px] self-center">
            <ChatComposerBox />
          </View>
        </View>
      </If>
    </View>
  );
}
