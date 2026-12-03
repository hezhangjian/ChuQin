use std::io;
use std::path::PathBuf;
use thiserror::Error as ThisError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, ThisError)]
pub enum Error {
    #[error("refusing to overwrite existing file: {0}")]
    AlreadyExists(PathBuf),
    #[error(transparent)]
    ConfigToml(#[from] toml::de::Error),
    #[error(transparent)]
    ConfigTomlSerialize(#[from] toml::ser::Error),
    #[error("{0}")]
    InvalidInput(String),
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("workspace is locked by another running instance: {0}")]
    Locked(PathBuf),
    #[error("unable to determine the current user's home directory")]
    MissingHomeDir,
    #[error("path not found: {0}")]
    PathNotFound(String),
}
