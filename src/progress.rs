use crate::theme::Theme;
use floor_arcade::{sound::Music, storage};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::fs;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Default, Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
// Older saves may omit fields. An unrelated file, including a
// Last Bid profile, must never be treated as an empty Wick Shift campaign.
#[serde(default, deny_unknown_fields)]
pub struct Progress {
    pub practiced: bool,
    pub campaign: [u8; 12],
    pub daily: std::collections::BTreeMap<String, u8>,
    pub runs: std::collections::BTreeMap<String, (u16, usize)>,
    pub muted: bool,
    #[serde(alias = "music_off", deserialize_with = "Music::read")]
    pub music: Music,
    pub theme: Theme,
}

impl Progress {
    pub fn path() -> io::Result<PathBuf> {
        storage::path("Wick Shift")
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let profile: Self = storage::load(path)?;
        if profile
            .campaign
            .iter()
            .chain(profile.daily.values())
            .any(|&s| s > 3)
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid stars"));
        }
        if profile.runs.values().any(|&(_, hints)| hints > 3) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid hint count",
            ));
        }
        Ok(profile)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        storage::save(path, self)
    }

    pub fn total(&self) -> u8 {
        self.campaign.iter().sum()
    }
    pub fn complete(&self) -> bool {
        self.campaign.iter().all(|&s| s > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_restarts_and_does_not_replace_invalid_data() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("nested/stars.json");
        let mut p = Progress::load(&path)?;
        p.campaign[11] = 3;
        p.daily.insert("2026-12-15".into(), 2);
        p.save(&path)?;
        p.muted = true;
        p.music = Music::Off;
        p.theme = Theme::Cga;
        p.save(&path)?;
        assert_eq!(Progress::load(&path)?, p);
        fs::write(&path, r#"{"best_micros":[null,null,null]}"#)?;
        assert!(Progress::load(&path).is_err());
        fs::write(&path, "{")?;
        assert!(Progress::load(&path).is_err());
        assert_eq!(fs::read_to_string(path)?, "{");
        Ok(())
    }
}

#[cfg(test)]
mod migration {
    use super::*;
    #[test]
    fn original_profiles_keep_stars_and_silence() {
        let profile: Progress =
            serde_json::from_str(r#"{"campaign":[2,1,3,0,0,0,0,0,0,0,0,0],"muted":true}"#).unwrap();
        assert_eq!(profile.total(), 6);
        assert!(profile.muted);
        assert_eq!(profile.theme, Theme::Amber);
        assert_eq!(profile.music, Music::All);
        for (old, mode) in [(true, Music::Off), (false, Music::All)] {
            let profile: Progress = serde_json::from_value(
                serde_json::json!({"music_off":old,"daily":{"2026-12-15":3}}),
            )
            .unwrap();
            assert_eq!(profile.music, mode);
            assert_eq!(profile.daily["2026-12-15"], 3);
        }
    }
}
