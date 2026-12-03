use anyhow::Result;
use chuqin_core::AppContext;
use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct OutlookCommand {
    #[command(subcommand)]
    pub command: OutlookSubcommand,
}

#[derive(Subcommand, Debug)]
pub enum OutlookSubcommand {
    BackupPst,
}

pub fn run(ctx: &AppContext, command: OutlookCommand) -> Result<()> {
    match command.command {
        OutlookSubcommand::BackupPst => {
            let summary = chuqin_office::outlook::backup_pst(ctx)?;
            println!("Source directory: {}", summary.source_dir.display());
            println!("Backed up {} PST file(s)", summary.file_count);
            println!("Created ZIP: {}", summary.backup_path.display());
        }
    }

    Ok(())
}
