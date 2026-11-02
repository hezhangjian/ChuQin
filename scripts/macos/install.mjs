import {spawnSync} from 'node:child_process';
import {mkdtempSync, readFileSync, rmSync} from 'node:fs';
import {homedir, tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(scriptDirectory, '../..');
const options = new Set(process.argv.slice(2));
const supportedOptions = new Set(['--dry-run', '--help', '--no-open', '--skip-build']);

function run(command, args, {capture = false, ...options} = {}) {
  const result = spawnSync(command, args, {
    cwd: projectRoot,
    encoding: 'utf8',
    stdio: capture ? ['ignore', 'pipe', 'inherit'] : 'inherit',
    ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    const error = new Error(
      command +
        (result.signal ? ' was interrupted by ' + result.signal + '.' : ' exited with status ' + result.status + '.')
    );
    error.status = result.status;
    throw error;
  }
  return result.stdout?.trim();
}

function install() {
  for (const option of options) {
    if (!supportedOptions.has(option)) {
      throw new Error('Unknown option: ' + option + '. Use --help for usage.');
    }
  }
  if (options.has('--help')) {
    console.log(
      [
        'Usage: pnpm macos:install [options]',
        '',
        'Build and install ChuQin to ~/Applications/ChuQin.app, refresh its Dock',
        'bookmark in place, and open the installed app. Existing Launcher entries',
        'are migrated automatically. Run as your normal logged-in macOS user.',
        '',
        'Options:',
        '  --dry-run     Show the install and Dock plan without building or changing them.',
        '  --help        Show this help.',
        '  --no-open     Install and refresh the Dock without opening ChuQin.',
        '  --skip-build  Install the native release bundle from a previous build by this command.',
      ].join('\n')
    );
    return;
  }
  if (process.platform !== 'darwin') {
    throw new Error('macos:install only supports macOS.');
  }
  if (process.getuid() === 0) {
    throw new Error('Run macos:install as your logged-in user, without sudo.');
  }

  const config = JSON.parse(readFileSync(join(projectRoot, 'desktop/tauri.conf.json'), 'utf8'));
  const metadata = JSON.parse(
    run('cargo', ['metadata', '--no-deps', '--format-version', '1'], {
      capture: true,
    })
  );
  const host = run('rustc', ['-vV'], {capture: true}).match(/^host: (.+)$/m)?.[1];
  if (!host?.endsWith('-apple-darwin')) {
    throw new Error('Could not determine the native macOS Rust target.');
  }
  const source = join(metadata.target_directory, host, 'release/bundle/macos', config.productName + '.app');
  const destination = join(homedir(), 'Applications/ChuQin.app');
  const temporaryDirectory = mkdtempSync(join(tmpdir(), 'chuqin-macos-install-'));
  let preserveRecoveryFiles = false;

  try {
    const helper = join(temporaryDirectory, 'macos-install');
    run('swiftc', [
      '-module-cache-path',
      join(temporaryDirectory, 'swift-cache'),
      join(scriptDirectory, 'Integration.swift'),
      join(scriptDirectory, 'main.swift'),
      '-o',
      helper,
    ]);

    console.log('Build source: ' + source);
    console.log('Install destination: ' + destination);
    run(helper, ['plan', destination, config.identifier]);
    if (options.has('--dry-run')) return;

    if (!options.has('--skip-build')) {
      console.log('\nBuilding the native macOS app...');
      run(
        'pnpm',
        [
          'tauri',
          'build',
          '--bundles',
          'app',
          '--target',
          host,
          '--config',
          JSON.stringify({
            bundle: {
              createUpdaterArtifacts: false,
              macOS: {signingIdentity: '-'},
            },
          }),
        ],
        {env: {...process.env, APPLE_SIGNING_IDENTITY: '-'}}
      );
    }

    run(helper, ['validate', source, config.identifier]);
    const staged = join(temporaryDirectory, 'ChuQin.app');
    run('/usr/bin/ditto', [source, staged]);
    run('/usr/bin/codesign', ['--verify', '--deep', '--strict', staged]);
    try {
      run(helper, ['install', staged, destination, config.identifier]);
    } catch (error) {
      preserveRecoveryFiles = error.status === 2;
      throw error;
    }
    console.log('Installed: ' + destination);

    if (!options.has('--no-open')) {
      run('/usr/bin/open', [destination]);
    }
  } finally {
    if (preserveRecoveryFiles) {
      console.error('Recovery files retained at: ' + temporaryDirectory);
    } else {
      rmSync(temporaryDirectory, {recursive: true, force: true});
    }
  }
}

try {
  install();
} catch (error) {
  console.error('macos:install: ' + error.message);
  process.exitCode = 1;
}
