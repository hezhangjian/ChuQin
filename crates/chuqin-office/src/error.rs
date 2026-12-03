use std::io;
use thiserror::Error as ThisError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, ThisError)]
pub enum Error {
    #[error(transparent)]
    Core(#[from] chuqin_core::Error),
    #[error("{0}")]
    InvalidInput(String),
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("PPTX generation error: {0}")]
    Pptx(#[from] ppt_rs::PptxError),
    #[error("XLSX generation error: {0}")]
    Xlsx(#[from] rust_xlsxwriter::XlsxError),
    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
}
