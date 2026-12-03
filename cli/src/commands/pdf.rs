use anyhow::Result;
use chuqin_core::AppContext;
use clap::Args;

#[derive(Args, Debug)]
pub struct PdfCommand {}

pub fn run(_ctx: &AppContext, _command: PdfCommand) -> Result<()> {
    Ok(())
}
