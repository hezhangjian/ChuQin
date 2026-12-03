use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{AppConfig, read_config};
use crate::{Error, Result};

const USER_CONFIG_RELATIVE_PATH: &str = ".config/chuqin/config.toml";

#[derive(Debug, Clone)]
pub struct AppContext {
    pub config: Option<AppConfig>,
    pub data_dir: PathBuf,
    pub resources_dir: PathBuf,
    pub root_dir: PathBuf,
    pub templates_dir: PathBuf,
    pub todo_dir: PathBuf,
}

pub fn load_context() -> Result<AppContext> {
    let home_dir = dirs::home_dir().ok_or(Error::MissingHomeDir)?;
    let root_dir = resolve_root_dir_with(env::var("CHUQIN_DIR").ok(), &home_dir)?;
    let data_dir = resolve_data_dir_with(env::var("CHUQIN_DATA_DIR").ok(), &home_dir);
    load_context_from(root_dir, data_dir)
}

pub fn load_context_from(root_dir: PathBuf, data_dir: PathBuf) -> Result<AppContext> {
    let config = read_config(&root_dir)?;
    let resources_dir = root_dir.join("Resources");
    let templates_dir = resources_dir.join("Templates");
    let todo_dir = root_dir.join("Todo");

    Ok(AppContext {
        config,
        data_dir,
        resources_dir,
        root_dir,
        templates_dir,
        todo_dir,
    })
}

fn resolve_data_dir_with(env_value: Option<String>, home_dir: &Path) -> PathBuf {
    if let Some(value) = env_value {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return expand_home(trimmed, home_dir);
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| home_dir.join(".local/share"))
        .join("ChuQin")
}

fn resolve_root_dir_with(env_value: Option<String>, home_dir: &Path) -> Result<PathBuf> {
    if let Some(value) = env_value {
        let value = value.trim();
        if !value.is_empty() {
            return Ok(expand_home(value, home_dir));
        }
    }

    if let Some(workdir) = read_user_config_workdir(home_dir)? {
        return Ok(expand_home(&workdir, home_dir));
    }

    Ok(home_dir.to_path_buf())
}

fn read_user_config_workdir(home_dir: &Path) -> Result<Option<String>> {
    let path = home_dir.join(USER_CONFIG_RELATIVE_PATH);
    if !path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(path)?;
    Ok(parse_user_config_workdir(&content))
}

fn parse_user_config_workdir(content: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct UserConfig {
        workdir: Option<String>,
    }

    if let Ok(config) = toml::from_str::<UserConfig>(content)
        && let Some(workdir) = normalize_workdir(config.workdir.as_deref())
    {
        return Some(workdir);
    }

    content.lines().find_map(|line| {
        let line = line.split_once('#').map_or(line, |(value, _)| value).trim();
        let (key, value) = line.split_once('=')?;
        if key.trim() != "workdir" {
            return None;
        }
        normalize_workdir(Some(value))
    })
}

pub fn expand_home(value: &str, home_dir: &Path) -> PathBuf {
    if value == "~" {
        return home_dir.to_path_buf();
    }
    if let Some(rest) = value.strip_prefix("~/") {
        return home_dir.join(rest);
    }
    PathBuf::from(value)
}

fn normalize_workdir(value: Option<&str>) -> Option<String> {
    let value = value?.trim().trim_matches('"').trim_matches('\'').trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::{expand_home, parse_user_config_workdir, resolve_root_dir_with};
    use std::path::Path;

    #[test]
    fn env_var_overrides_user_config() {
        let home = Path::new("/tmp/fake-home");
        let resolved = resolve_root_dir_with(Some("~/ChuQin".into()), home).unwrap();
        assert_eq!(resolved, Path::new("/tmp/fake-home/ChuQin"));
    }

    #[test]
    fn parses_toml_and_fallback_workdir() {
        assert_eq!(
            parse_user_config_workdir("workdir = \"/Users/test/ChuQin\""),
            Some("/Users/test/ChuQin".into())
        );
        assert_eq!(
            expand_home("~/Documents", Path::new("/Users/test")),
            Path::new("/Users/test/Documents")
        );
    }
}
