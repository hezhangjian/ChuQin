use anyhow::Result;
use chuqin_agent::{AgentController, RetentionPolicy, detect_available_agents};
use chuqin_core::AppContext;
use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct ChatCommand {
    #[command(subcommand)]
    pub command: Option<ChatSubcommand>,
}

#[derive(Subcommand, Debug)]
pub enum ChatSubcommand {
    Agents(JsonArgs),
    Clean(CleanArgs),
    List(ListArgs),
    Stats(JsonArgs),
}

#[derive(Args, Debug, Default)]
pub struct JsonArgs {
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(long)]
    pub archived: bool,
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct CleanArgs {
    /// Preview matching sessions without deleting anything.
    #[arg(long)]
    pub dry_run: bool,
    /// Include active (unarchived) sessions in aging cleanup.
    #[arg(long)]
    pub include_active: bool,
    /// Always preserve the N most recently updated non-pinned sessions.
    #[arg(long)]
    pub keep_recent: Option<usize>,
    /// Skip invoking remote CLI cleanup (such as `agy conversations clean`).
    #[arg(long)]
    pub no_remote_clean: bool,
    /// Match sessions older than this many days.
    #[arg(long)]
    pub older_than_days: Option<u64>,
}

pub fn run(ctx: &AppContext, command: ChatCommand) -> Result<()> {
    match command.command.unwrap_or(ChatSubcommand::Stats(JsonArgs::default())) {
        ChatSubcommand::Agents(args) => {
            let detected = detect_available_agents();
            if args.json {
                println!("{}", serde_json::to_string_pretty(&detected)?);
                return Ok(());
            }
            for item in detected {
                let status = item.resolved_path.as_deref().unwrap_or("not found");
                let mark = if item.installed { "OK" } else { "--" };
                println!("[{mark}] {:<28} {status}", item.label);
            }
        }
        ChatSubcommand::Clean(args) => {
            let mut controller = AgentController::open(ctx.data_dir.clone(), ctx.root_dir.clone());
            let base = controller.snapshot().state.retention;
            let policy = RetentionPolicy {
                auto_prune_on_startup: base.auto_prune_on_startup,
                clean_remote_sessions: !args.no_remote_clean && base.clean_remote_sessions,
                keep_recent: args.keep_recent.unwrap_or(base.keep_recent),
                max_age_days: args.older_than_days.unwrap_or(base.max_age_days),
                prune_archived_only: if args.include_active {
                    false
                } else {
                    base.prune_archived_only
                },
            };
            let report = controller.prune_sessions(Some(policy), args.dry_run)?;
            if args.dry_run {
                println!(
                    "Dry run: {} session(s) would be removed (~{} KB).",
                    report.matched_sessions,
                    report.reclaimable_bytes.div_ceil(1024)
                );
            } else {
                println!(
                    "Removed {} session(s) (~{} KB reclaimed, {} remote cleaned).",
                    report.matched_sessions,
                    report.reclaimable_bytes.div_ceil(1024),
                    report.remote_cleaned
                );
            }
        }
        ChatSubcommand::List(args) => {
            let controller = AgentController::open(ctx.data_dir.clone(), ctx.root_dir.clone());
            let snap = controller.snapshot();
            let sessions: Vec<_> = snap
                .state
                .sessions
                .into_iter()
                .filter(|s| s.archived == args.archived)
                .collect();
            if args.json {
                println!("{}", serde_json::to_string_pretty(&sessions)?);
                return Ok(());
            }
            if sessions.is_empty() {
                println!("No matching chat sessions.");
                return Ok(());
            }
            for s in sessions {
                let pin = if s.pinned { "★ " } else { "" };
                let remote = s.remote_session_id.as_deref().unwrap_or("-");
                println!(
                    "{:<8} {pin}{}  [{}]  (remote: {remote})",
                    &s.id[..s.id.len().min(8)],
                    s.title,
                    s.agent.label()
                );
            }
        }
        ChatSubcommand::Stats(args) => {
            let controller = AgentController::open(ctx.data_dir.clone(), ctx.root_dir.clone());
            let stats = controller.storage_stats();
            if args.json {
                println!("{}", serde_json::to_string_pretty(&stats)?);
                return Ok(());
            }
            println!(
                "Sessions: {} total ({} active, {} archived, {} pinned)",
                stats.total_sessions, stats.active_sessions, stats.archived_sessions, stats.pinned_sessions
            );
            println!("Disk footprint (chats.json): {} KB", stats.chats_bytes.div_ceil(1024));
            println!(
                "Eligible for aging cleanup: {} session(s) (~{} KB)",
                stats.prunable_sessions,
                stats.reclaimable_bytes.div_ceil(1024)
            );
        }
    }
    Ok(())
}
