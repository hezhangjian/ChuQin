import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {spawnSync} from 'node:child_process';

const root = mkdtempSync(join(tmpdir(), 'chuqin-nsh-v2-test-'));
const buildCache = join(tmpdir(), 'chuqin-nsh-v2-build-cache');
mkdirSync(buildCache, {recursive: true});
symlinkSync(buildCache, join(root, 'target'), 'junction');

const chuqinDir = join(root, 'ChuQinRoot');
const dataDir = join(root, 'DataDir');
mkdirSync(chuqinDir, {recursive: true});
mkdirSync(dataDir, {recursive: true});

const mockAgent = join(root, 'mock-agent.mjs');
writeFileSync(
  mockAgent,
  `import { readFileSync, appendFileSync } from "node:fs";
const req = JSON.parse(readFileSync(0, "utf8"));
appendFileSync(${JSON.stringify(join(root, 'requests.jsonl'))}, JSON.stringify({ ...req, cwd: process.cwd() }) + "\\n");
function emit(ev) { process.stdout.write(JSON.stringify(ev) + "\\n"); }
emit({ type: "session", id: req.session_id || "mock-session-1" });
emit({ type: "tool", id: "t1", name: "扫描工作目录", details: process.cwd(), failed: false });
setTimeout(() => {
  emit({
    type: "text",
    id: "a1",
    text: "## 已结合目录完成初步梳理\\n\\n- 建议先固定评测基线指标\\n- 补充异常边界样本集"
  });
}, 40);
`
);

writeFileSync(
  join(dataDir, 'chats.json'),
  JSON.stringify({
    agent: {
      arguments: [mockAgent],
      executable: process.execPath,
      kind: 'custom',
      model: '',
    },
    default_directory: chuqinDir,
    new_directory: chuqinDir,
    new_draft: '',
    pending_todo_id: null,
    recent_directories: [chuqinDir],
    selected_session_id: null,
    sessions: [],
    version: 1,
  })
);

const repo = resolve(import.meta.dirname, '..');
const nativeTarget = process.argv.includes('--target');
const manifest = JSON.parse(readFileSync(join(repo, 'desktop/nsh.json'), 'utf8'));
manifest.rust = join(repo, 'desktop');
manifest.theme = join(repo, 'desktop/theme.json');
manifest.icon = join(repo, 'desktop/icons/icon.png');
writeFileSync(join(root, 'nsh.json'), JSON.stringify(manifest));

const nativeLock = join(repo, 'desktop/.nsh/rust/Cargo.lock');
if (existsSync(nativeLock)) {
  mkdirSync(join(root, '.nsh/rust'), {recursive: true});
  copyFileSync(nativeLock, join(root, '.nsh/rust/Cargo.lock'));
}

writeFileSync(join(root, 'App.tsx'), `import ${JSON.stringify(join(repo, 'desktop/App.tsx'))};\n`);
const testSource = readFileSync(join(repo, 'desktop/App.test.tsx'), 'utf8')
  .replace("'__CHUQIN_TEST_ROOT__'", JSON.stringify(root))
  .replace("'__CHUQIN_TEST_SCREENSHOTS__'", JSON.stringify(nativeTarget ? root : ''))
  .replaceAll("'./App.tsx'", JSON.stringify(join(repo, 'desktop/App.tsx')));
const testPath = join(root, 'App.test.tsx');
writeFileSync(testPath, testSource);

console.log(`Isolated test workspace: ${root}`);
const result = spawnSync('nsh', ['test', testPath, ...process.argv.slice(2)], {
  cwd: repo,
  env: {
    ...process.env,
    CHUQIN_DATA_DIR: dataDir,
    CHUQIN_DIR: chuqinDir,
  },
  stdio: 'inherit',
});

if ((result.status ?? 1) !== 0) {
  process.exit(result.status ?? 1);
}

// Verify real Markdown files were written into $CHUQIN_DIR/Todo/ and Archive/.
const inboxMd = readFileSync(join(chuqinDir, 'Todo', 'Inbox.md'), 'utf8');
if (!inboxMd.includes('梳理 Ontology 评估基线') || !inboxMd.includes('[chat:')) {
  throw new Error(`Expected Inbox.md to contain task and linked chat id, got:\n${inboxMd}`);
}
const archiveFiles = readdirSync(join(chuqinDir, 'Todo', 'Archive'));
if (archiveFiles.length !== 1) {
  throw new Error('Expected archived monthly Markdown file in Todo/Archive/');
}
const archiveMd = readFileSync(join(chuqinDir, 'Todo', 'Archive', archiveFiles[0]), 'utf8');
if (!archiveMd.includes('补充异常样本评测集')) {
  throw new Error(`Expected Archive Markdown to contain completed task, got:\n${archiveMd}`);
}
const requests = readFileSync(join(root, 'requests.jsonl'), 'utf8')
  .trim()
  .split('\n')
  .map((l) => JSON.parse(l));
if (requests.length !== 1 || realpathSync(requests[0].cwd) !== realpathSync(chuqinDir)) {
  throw new Error('Expected mock CLI Agent to execute inside $CHUQIN_DIR');
}
console.log('Verified Markdown Todo files, Archive output, and CLI Agent execution.');
