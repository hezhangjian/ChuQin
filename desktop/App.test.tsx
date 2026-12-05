import {expect, open, test, type OpenOptions} from 'nsh/test';

const fixtureRoot = '__CHUQIN_TEST_ROOT__';
const screenshots = '__CHUQIN_TEST_SCREENSHOTS__';

async function openApp(options: OpenOptions) {
  const app = await open('./App.tsx', options);
  if (!screenshots) return app;
  await app.wait(250);
  const paced = new Set(['clear', 'press', 'setViewport', 'type']);
  return new Proxy(app, {
    get(target, key) {
      const value = Reflect.get(target, key, target);
      if (typeof value !== 'function') return value;
      if (!paced.has(String(key))) return value.bind(target);
      return async (...args: unknown[]) => {
        await value.apply(target, args);
        await target.wait(250);
      };
    },
  });
}

test('todo markdown lifecycle and bidirectional chat handoff', async () => {
  if (fixtureRoot.startsWith('__CHUQIN_')) {
    throw new Error('Run cargo test-ui so test state is isolated in a temporary directory');
  }

  const app = await openApp({height: 840, platform: 'macos', width: 1280});
  const capture = async (name: string) => {
    if (!screenshots) return;
    await app.wait(250);
    await app.screenshot(`${screenshots}/${name}.png`);
  };

  // 1. Opens directly into ToDo ("我的一天").
  await app.waitFor('我的一天');
  await app.waitFor('稳稳承托，今日清爽');
  await capture('todo-empty');

  // 2. Quick-add a task with inline shorthand (`!`) into My Day.
  await app.type('label:快速添加待办', '梳理 Ontology 评估基线 !');
  await app.press('添加');
  await app.waitFor('梳理 Ontology 评估基线');
  await capture('todo-added');

  // 3. Open detail panel, add notes, and hand off to Chat.
  await app.press('text:梳理 Ontology 评估基线');
  await app.waitFor('待办详情');
  await app.type('label:备注说明', '先整理核心评测指标');
  await app.press('交给聊天推进');

  // 4. Verify Chat surface opened with pre-filled draft (not auto-sent).
  await app.waitFor('今天，想推进什么？');
  expect(app.value('label:消息')).toContain('梳理 Ontology 评估基线');
  expect(app.value('label:消息')).toContain('先整理核心评测指标');
  await capture('chat-prepared');

  // 5. Send to offline mock CLI Agent and receive streaming reply.
  await app.press('发送');
  await app.waitFor('已结合目录完成初步梳理', {timeout: 15000});
  await capture('chat-replied');

  // 6. Write back conclusion directly to the linked source ToDo.
  await app.press('写回此条…');
  await app.waitFor('写回来源待办');
  await app.press('写回待办');
  await app.waitFor('待办详情');
  await app.press('打开关联对话');
  await app.waitFor('已结合目录完成初步梳理');

  // 7. Capture follow-up from Assistant reply back into ToDo.
  await app.press('收进待办…');
  await app.waitFor('收进待办');
  await app.clear('label:待办标题');
  await app.type('label:待办标题', '补充异常样本评测集');
  await app.press('保存待办');

  // 8. Back in ToDo: both tasks are visible; complete and archive one.
  await app.waitFor('补充异常样本评测集');
  expect(app.texts().some((t) => t.includes('已关联对话'))).toBe(true);
  await app.press('label:完成 补充异常样本评测集');
  await app.waitFor('归档已完成 (1)');
  await app.press('归档已完成 (1)');
  await app.waitUntil(() => !app.shows('补充异常样本评测集'));
  await capture('todo-archived');

  // 9. Open Settings and verify storage stats & aging dry-run preview.
  await app.press('label:设置');
  await app.waitFor('存储与会话老化（GC）');
  await app.press('预览可清理');
  await app.waitFor('当前没有符合老化条件的旧对话。');
  await app.press('取消');
});
