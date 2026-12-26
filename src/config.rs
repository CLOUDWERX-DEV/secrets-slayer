//! The settings file: which apps are on, what to ignore, and how much blood there is.

use crate::apps::{self, App, CustomApp};
use crate::rules::{CustomRule, Rules};
use crate::scan::Report;
use crate::secret::Secret;
use anyhow::{Context, Result};
use etcetera::BaseStrategy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Apps that are switched off, by id.
    pub off: Vec<String>,
    /// 0 is a clean blade, 3 is a massacre.
    pub gore: u8,
    pub motion: bool,
    /// The command that opens a log. Empty follows $VISUAL, $EDITOR, then the desktop.
    pub editor: String,
    /// Fingerprints of values that aren't secrets. Never the values.
    pub ignored: Vec<String>,
    pub salt: String,
    /// Copies slain so far, on this computer.
    pub body_count: u64,
    #[serde(rename = "app", skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<CustomApp>,
    #[serde(rename = "rule", skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<CustomRule>,
    #[serde(skip)]
    file: Option<PathBuf>,
    /// The pretend home of a demo.
    #[serde(skip)]
    pub home: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            off: vec![],
            gore: 2,
            motion: true,
            editor: String::new(),
            ignored: vec![],
            salt: String::new(),
            body_count: 0,
            apps: vec![],
            rules: vec![],
            file: None,
            home: None,
        }
    }
}

pub fn path() -> Result<PathBuf> {
    Ok(etcetera::choose_base_strategy().context("no home folder")?.config_dir().join("secrets-slayer/config.toml"))
}

fn fresh_salt() -> String {
    let mut h = blake3::Hasher::new();
    h.update(format!("{:?} {} {:p}", std::time::SystemTime::now(), std::process::id(), &h).as_bytes());
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let mut b = [0u8; 32];
        if std::io::Read::read_exact(&mut f, &mut b).is_ok() {
            h.update(&b);
        }
    }
    h.finalize().to_hex()[..32].to_string()
}

impl Config {
    pub fn load() -> Result<Config> {
        Config::read(&path()?)
    }

    pub fn read(file: &Path) -> Result<Config> {
        let mut c: Config = match std::fs::read_to_string(file) {
            Ok(text) => toml::from_str(&text).with_context(|| format!("your settings in {} have a mistake", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e).with_context(|| file.display().to_string()),
        };
        if c.salt.is_empty() {
            c.salt = fresh_salt();
        }
        c.gore = c.gore.min(3);
        c.file = Some(file.to_path_buf());
        Ok(c)
    }

    /// Settings for a demo: nothing is read from or written to the real ones.
    pub fn demo(home: &Path) -> Config {
        Config { home: Some(home.to_path_buf()), salt: "demo".into(), ..Default::default() }
    }

    pub fn save(&self) -> Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let dir = file.parent().context("no folder for the settings")?;
        std::fs::create_dir_all(dir)?;
        let new = dir.join(format!(".config-{}.tmp", std::process::id()));
        std::fs::write(&new, toml::to_string_pretty(self)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&new, file).with_context(|| format!("saving {}", file.display()))
    }

    pub fn detect(&self) -> Vec<App> {
        apps::detect(self.home.as_deref(), &self.apps, &self.off)
    }

    pub fn rules(&self) -> Result<Rules> {
        Rules::new(&self.rules)
    }

    pub fn switch(&mut self, id: &str, on: bool) {
        self.off.retain(|o| o != id);
        if !on {
            self.off.push(id.to_string());
        }
    }

    pub fn ignore(&mut self, s: &Secret) {
        let f = s.fingerprint(&self.salt);
        if !self.ignored.contains(&f) {
            self.ignored.push(f);
        }
    }

    /// Takes the ignored values out of a report. Returns how many there were.
    pub fn drop_ignored(&self, r: &mut Report) -> usize {
        let before = r.findings.len();
        r.findings.retain(|f| f.rule == crate::scan::HUNTED || !self.ignored.contains(&f.secret.fingerprint(&self.salt)));
        before - r.findings.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x/config.toml");
        let mut c = Config::read(&file).unwrap();
        let s = Secret::new(b"not-a-secret-1");
        c.switch("codex", false);
        c.ignore(&s);
        c.rules.push(CustomRule { name: "ticket".into(), pattern: "T-[0-9]+".into() });
        c.save().unwrap();
        let back = Config::read(&file).unwrap();
        assert_eq!(
            (back.off.clone(), back.ignored.clone(), back.salt.clone()),
            (vec!["codex".to_string()], vec![s.fingerprint(&c.salt)], c.salt.clone())
        );
        assert!(!std::fs::read_to_string(&file).unwrap().contains("not-a-secret"));
        std::fs::write(&file, "gore = \"lots\"").unwrap();
        assert!(Config::read(&file).is_err());
    }
}
