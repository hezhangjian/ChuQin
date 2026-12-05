pub mod chat;
pub mod excel;
pub mod gitcode;
pub mod gitee;
pub mod outlook;
pub mod pdf;
pub mod ppt;
pub mod todo;
pub mod word;

use anyhow::Result;
use chuqin_core::load_context;

use crate::Command;

pub fn run(command: Command) -> Result<()> {
    let ctx = load_context()?;

    match command {
        Command::Version => {
            println!("{}", env!("CARGO_PKG_VERSION"));
        }
        Command::Chat(command) => chat::run(&ctx, command)?,
        Command::Excel(command) => excel::run(&ctx, command)?,
        Command::Gitcode(command) => gitcode::run(&ctx, command)?,
        Command::Gitee(command) => gitee::run(&ctx, command)?,
        Command::Outlook(command) => outlook::run(&ctx, command)?,
        Command::Pdf(command) => pdf::run(&ctx, command)?,
        Command::Ppt(command) => ppt::run(&ctx, command)?,
        Command::Todo(command) => todo::run(&ctx, command)?,
        Command::Word(command) => word::run(&ctx, command)?,
    }

    Ok(())
}
