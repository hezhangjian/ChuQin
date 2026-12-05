use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Parser, Subcommand};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(name = "xtask", about = "Developer tasks for ChuQin")]
struct Cli {
    #[command(subcommand)]
    command: TaskCommand,
}

#[derive(Subcommand, Debug)]
enum TaskCommand {
    /// Bundle desktop TSX into NSH QuickJS bytecode.
    Build,
    /// Run rustfmt check, clippy, and NSH TypeScript checks.
    Check,
    /// Launch ChuQin desktop in NSH hot-reload host.
    Dev(DevArgs),
    /// Package ChuQin for macOS, install to ~/Applications, and refresh Dock in place.
    MacosInstall(MacosInstallArgs),
    /// Package ChuQin desktop into target/nsh for the given target OS.
    Package(PackageArgs),
    /// Run isolated end-to-end NSH desktop UI tests.
    TestUi(TestUiArgs),
}

#[derive(Args, Debug)]
struct DevArgs {
    #[arg(long)]
    target: Option<String>,
}

#[derive(Args, Debug)]
struct MacosInstallArgs {
    /// Show the install and Dock plan without building or changing anything.
    #[arg(long)]
    dry_run: bool,
    /// Install and refresh the Dock without opening ChuQin afterwards.
    #[arg(long)]
    no_open: bool,
    /// Install the NSH bundle from a previous package build.
    #[arg(long)]
    skip_build: bool,
}

#[derive(Args, Debug)]
struct PackageArgs {
    #[arg(long)]
    target: String,
}

#[derive(Args, Debug)]
struct TestUiArgs {
    /// Run against the native macOS AppKit host and capture screenshots.
    #[arg(long)]
    macos: bool,
    /// Optional explicit NSH target passed through to `nsh test`.
    #[arg(long)]
    target: Option<String>,
}

#[derive(Deserialize)]
struct NshManifest {
    id: String,
    name: String,
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = dispatch(cli.command) {
        eprintln!("xtask error: {err:#}");
        std::process::exit(1);
    }
}

fn dispatch(command: TaskCommand) -> Result<()> {
    let root = workspace_root()?;
    match command {
        TaskCommand::Build => run_cmd(&root, "nsh", ["build", "desktop"]),
        TaskCommand::Check => {
            run_cmd(&root, "cargo", ["fmt", "--all", "--", "--check"])?;
            run_cmd(&root, "cargo", ["clippy", "--workspace", "--", "-D", "warnings"])?;
            run_cmd(&root, "nsh", ["check", "desktop"])
        }
        TaskCommand::Dev(args) => {
            let target = args.target.unwrap_or_else(default_nsh_target);
            run_cmd(&root, "nsh", ["run", "desktop", "--target", &target])
        }
        TaskCommand::MacosInstall(args) => macos_install(&root, &args),
        TaskCommand::Package(args) => run_cmd(
            &root,
            "nsh",
            ["package", "desktop", "--target", &args.target, "--out", "target/nsh"],
        ),
        TaskCommand::TestUi(args) => test_ui(&root, &args),
    }
}

fn workspace_root() -> Result<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .context("unable to resolve workspace root from xtask")
}

fn default_nsh_target() -> String {
    if cfg!(target_os = "macos") {
        "macos".into()
    } else if cfg!(target_os = "windows") {
        "windows".into()
    } else {
        "linux".into()
    }
}

fn run_cmd<I, S>(cwd: &Path, program: &str, args: I) -> Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("failed to spawn `{program}`"))?;
    ensure!(status.success(), "`{program}` exited with status {status}");
    Ok(())
}

fn macos_install(root: &Path, args: &MacosInstallArgs) -> Result<()> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (root, args);
        bail!("macos-install is only supported on macOS");
    }

    #[cfg(target_os = "macos")]
    {
        ensure!(
            unsafe { libc::geteuid() } != 0,
            "run `cargo macos-install` as your logged-in user, without sudo"
        );

        let manifest: NshManifest = serde_json::from_str(
            &fs::read_to_string(root.join("desktop/nsh.json")).context("failed to read desktop/nsh.json")?,
        )?;
        let out_dir = root.join("target/nsh");
        let source = out_dir.join(format!("{}.app", manifest.name));
        let home = dirs::home_dir().context("unable to resolve home directory")?;
        let destination = home.join("Applications/ChuQin.app");

        let temp_dir = env::temp_dir().join(format!("chuqin-macos-install-{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir)?;
        let mut preserve_recovery = false;

        let result = (|| -> Result<()> {
            let helper = temp_dir.join("macos-install");
            let swift_dir = root.join("xtask/macos");
            run_cmd(
                root,
                "swiftc",
                [
                    "-module-cache-path",
                    &temp_dir.join("swift-cache").to_string_lossy(),
                    &swift_dir.join("Integration.swift").to_string_lossy(),
                    &swift_dir.join("main.swift").to_string_lossy(),
                    "-o",
                    &helper.to_string_lossy(),
                ],
            )?;

            println!("Build source: {}", source.display());
            println!("Install destination: {}", destination.display());
            run_cmd(
                root,
                &helper.to_string_lossy(),
                ["plan", &destination.to_string_lossy(), &manifest.id],
            )?;
            if args.dry_run {
                return Ok(());
            }

            if !args.skip_build {
                println!("\nPackaging native NSH macOS app...");
                run_cmd(
                    root,
                    "nsh",
                    [
                        "package",
                        "desktop",
                        "--target",
                        "macos",
                        "--out",
                        &out_dir.to_string_lossy(),
                    ],
                )?;
            }

            run_cmd(
                root,
                &helper.to_string_lossy(),
                ["validate", &source.to_string_lossy(), &manifest.id],
            )?;
            let staged = temp_dir.join("ChuQin.app");
            run_cmd(root, "/usr/bin/ditto", [&source, &staged])?;
            run_cmd(
                root,
                "/usr/bin/codesign",
                [
                    std::ffi::OsStr::new("--verify"),
                    std::ffi::OsStr::new("--deep"),
                    std::ffi::OsStr::new("--strict"),
                    staged.as_os_str(),
                ],
            )?;

            let install_status = Command::new(&helper)
                .args([
                    std::ffi::OsStr::new("install"),
                    staged.as_os_str(),
                    destination.as_os_str(),
                    std::ffi::OsStr::new(&manifest.id),
                ])
                .current_dir(root)
                .status()
                .context("failed to invoke macos-install helper")?;
            if !install_status.success() {
                if install_status.code() == Some(2) {
                    preserve_recovery = true;
                }
                bail!("macos-install helper exited with {install_status}");
            }

            println!("Installed: {}", destination.display());
            if !args.no_open {
                run_cmd(root, "/usr/bin/open", [&destination])?;
            }
            Ok(())
        })();

        if preserve_recovery {
            eprintln!("Recovery files retained at: {}", temp_dir.display());
        } else {
            let _ = fs::remove_dir_all(&temp_dir);
        }

        result
    }
}

fn test_ui(repo: &Path, args: &TestUiArgs) -> Result<()> {
    run_cmd(repo, "cargo", ["build", "-p", "xtask", "--bin", "mock_agent"])?;
    let exe_suffix = env::consts::EXE_SUFFIX;
    let mock_agent_bin = repo.join("target/debug").join(format!("mock_agent{exe_suffix}"));
    ensure!(
        mock_agent_bin.is_file(),
        "mock_agent binary missing at {}",
        mock_agent_bin.display()
    );

    let temp_root = env::temp_dir().join(format!("chuqin-nsh-v2-test-{}", Uuid::new_v4()));
    let build_cache = env::temp_dir().join("chuqin-nsh-v2-build-cache");
    fs::create_dir_all(&temp_root)?;
    fs::create_dir_all(&build_cache)?;
    link_directory(&build_cache, &temp_root.join("target"))?;

    let chuqin_dir = temp_root.join("ChuQinRoot");
    let data_dir = temp_root.join("DataDir");
    fs::create_dir_all(&chuqin_dir)?;
    fs::create_dir_all(&data_dir)?;

    let requests_log = temp_root.join("requests.jsonl");
    let chats_json = json!({
        "agent": {
            "arguments": [requests_log.to_string_lossy()],
            "executable": mock_agent_bin.to_string_lossy(),
            "kind": "custom",
            "model": ""
        },
        "default_directory": chuqin_dir.to_string_lossy(),
        "new_directory": chuqin_dir.to_string_lossy(),
        "new_draft": "",
        "pending_todo_id": null,
        "recent_directories": [chuqin_dir.to_string_lossy()],
        "selected_session_id": null,
        "sessions": [],
        "version": 1
    });
    fs::write(data_dir.join("chats.json"), serde_json::to_vec_pretty(&chats_json)?)?;

    let mut manifest: Value = serde_json::from_str(&fs::read_to_string(repo.join("desktop/nsh.json"))?)?;
    if let Some(obj) = manifest.as_object_mut() {
        obj.insert(
            "rust".into(),
            Value::String(repo.join("desktop").to_string_lossy().into_owned()),
        );
        obj.insert(
            "theme".into(),
            Value::String(repo.join("desktop/theme.json").to_string_lossy().into_owned()),
        );
        obj.insert(
            "icon".into(),
            Value::String(repo.join("desktop/icons/icon.png").to_string_lossy().into_owned()),
        );
    }
    fs::write(temp_root.join("nsh.json"), serde_json::to_vec_pretty(&manifest)?)?;

    let native_lock = repo.join("desktop/.nsh/rust/Cargo.lock");
    if native_lock.is_file() {
        let dest_nsh = temp_root.join(".nsh/rust");
        fs::create_dir_all(&dest_nsh)?;
        fs::copy(native_lock, dest_nsh.join("Cargo.lock"))?;
    }

    let app_entry = serde_json::to_string(&repo.join("desktop/App.tsx").to_string_lossy())?;
    fs::write(temp_root.join("App.tsx"), format!("import {app_entry};\n"))?;

    let target_opt = if args.macos {
        Some("macos".to_string())
    } else {
        args.target.clone()
    };
    let capture_screenshots = target_opt.is_some();

    let root_lit = serde_json::to_string(&temp_root.to_string_lossy())?;
    let shots_lit = if capture_screenshots {
        root_lit.clone()
    } else {
        "\"\"".to_string()
    };

    let test_src = fs::read_to_string(repo.join("desktop/App.test.tsx"))?
        .replace("'__CHUQIN_TEST_ROOT__'", &root_lit)
        .replace("'__CHUQIN_TEST_SCREENSHOTS__'", &shots_lit)
        .replace("'./App.tsx'", &app_entry);
    let test_path = temp_root.join("App.test.tsx");
    fs::write(&test_path, test_src)?;

    println!("Isolated test workspace: {}", temp_root.display());
    let mut cmd = Command::new("nsh");
    cmd.arg("test").arg(&test_path);
    if let Some(ref target) = target_opt {
        cmd.args(["--target", target]);
    }
    let status = cmd
        .current_dir(repo)
        .env("CHUQIN_DIR", &chuqin_dir)
        .env("CHUQIN_DATA_DIR", &data_dir)
        .status()
        .context("failed to execute `nsh test`")?;
    if !status.success() {
        bail!("`nsh test` failed with {status}");
    }

    let inbox_md =
        fs::read_to_string(chuqin_dir.join("Todo/Inbox.md")).context("expected Todo/Inbox.md to be created")?;
    ensure!(
        inbox_md.contains("梳理 Ontology 评估基线 ★")
            && inbox_md.contains("[chat:")
            && inbox_md.contains("已结合目录完成初步梳理"),
        "Inbox.md missing expected task, star flag, chat link, or writeback note:\n{inbox_md}"
    );

    let archive_entries: Vec<PathBuf> = fs::read_dir(chuqin_dir.join("Todo/Archive"))
        .context("expected Todo/Archive directory")?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .collect();
    ensure!(archive_entries.len() == 1, "expected 1 monthly archive Markdown file");
    let archive_md = fs::read_to_string(&archive_entries[0])?;
    ensure!(
        archive_md.contains("补充异常样本评测集"),
        "Archive file missing completed task:\n{archive_md}"
    );

    let req_lines: Vec<Value> = fs::read_to_string(&requests_log)
        .context("expected mock_agent requests.jsonl")?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()?;
    ensure!(req_lines.len() == 1, "expected 1 CLI Agent invocation");
    let recorded_cwd = fs::canonicalize(req_lines[0]["cwd"].as_str().unwrap_or_default())?;
    let expected_cwd = fs::canonicalize(&chuqin_dir)?;
    ensure!(
        recorded_cwd == expected_cwd,
        "mock_agent ran in wrong working directory"
    );

    println!("Verified Markdown Todo files, Archive output, and CLI Agent execution.");
    if !capture_screenshots {
        let _ = fs::remove_dir_all(&temp_root);
    } else {
        println!("Native screenshots saved in: {}", temp_root.display());
    }
    Ok(())
}

fn link_directory(original: &Path, link: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(original, link)
            .with_context(|| format!("failed to symlink {} -> {}", link.display(), original.display()))
    }
    #[cfg(windows)]
    {
        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link.to_string_lossy(),
                &original.to_string_lossy(),
            ])
            .status()
            .context("failed to create Windows directory junction")?;
        ensure!(status.success(), "mklink /J failed with {status}");
        Ok(())
    }
}
