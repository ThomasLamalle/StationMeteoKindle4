//! `config.toml` on the Kindle's USB storage, so it can be edited from a PC.

use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub place: String,
    pub lat: f64,
    pub lon: f64,
    pub timezone: String,
    pub forecast_url: String,
    pub marine_url: String,
    pub sea_lat: f64,
    pub sea_lon: f64,
    pub interval_s: u64,
    pub quiet_start: u32,
    pub quiet_end: u32,
    pub idle_timeout_s: u64,
    pub usable_height: u32,
    pub data_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            place: "Locmiquélic".into(),
            lat: 47.7251,
            lon: -3.34066,
            timezone: "Europe/Paris".into(),
            forecast_url: "https://api.open-meteo.com".into(),
            marine_url: "https://marine-api.open-meteo.com".into(),
            sea_lat: 47.703,
            sea_lon: -3.355,
            interval_s: 3600,
            quiet_start: 23,
            quiet_end: 6,
            idle_timeout_s: 60,
            usable_height: 500,
            data_dir: "/mnt/us/meteo".into(),
        }
    }
}

impl Config {
    /// A missing file gives the defaults; a broken file is an error (shown on screen).
    pub fn load(path: &Path) -> Result<Config, String> {
        match std::fs::read_to_string(path) {
            Ok(s) => Config::parse(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn parse(s: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(s).map_err(|e| format!("config.toml: {e}"))?;
        if c.quiet_start > 23
            || c.quiet_end > 23
            || c.interval_s < 60
            || c.usable_height == 0
            || c.usable_height > 800
        {
            return Err("config.toml: value out of range".into());
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_partial_file() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        let c = Config::parse("interval_s = 120\nusable_height = 480").unwrap();
        assert_eq!(
            (c.interval_s, c.usable_height, c.quiet_start),
            (120, 480, 23)
        );
        assert_eq!(
            Config::load(Path::new("/nonexistent/config.toml")).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn bad_files_are_errors() {
        assert!(Config::parse("interval_s = \"often\"").is_err());
        assert!(Config::parse("typo_key = 1").is_err());
        assert!(Config::parse("quiet_start = 25").is_err());
    }
}
