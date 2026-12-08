use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::{AppConfig, AwwwOptions};

/// Per-call settings a backend needs to apply a wallpaper.
#[derive(Debug, Clone)]
pub struct ApplyOptions {
    /// Output name. `None` applies to all monitors.
    pub monitor: Option<String>,
    pub transition_secs: f32,
    pub awww: AwwwOptions,
    /// Shell command after a successful set. Empty skips the hook.
    pub post_command: String,
}

impl ApplyOptions {
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            monitor: config.monitor.clone().filter(|m| !m.is_empty()),
            transition_secs: config.transition_secs,
            awww: config.awww,
            post_command: config.post_command.clone(),
        }
    }

    /// Drop the post-set hook (for example `--restore --no-post-command`).
    pub fn without_post_command(mut self) -> Self {
        self.post_command.clear();
        self
    }
}

pub trait WallpaperBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn set_wallpaper(&self, image: &Path, options: &ApplyOptions) -> Result<()>;
    fn restore(&self, image: &Path, options: &ApplyOptions) -> Result<()> {
        self.set_wallpaper(image, options)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WallpaperState {
    pub last_image: PathBuf,
    #[serde(default)]
    pub backend: Option<String>,
    /// Last image set on all monitors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_outputs: Option<PathBuf>,
    /// Images set on single outputs since the last all-monitors set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outputs: BTreeMap<String, PathBuf>,
}

/// One wallpaper to restore: an output name (`None` = all monitors) and its image.
pub type RestoreTarget = (Option<String>, PathBuf);

impl WallpaperState {
    /// Remember `image` as set on `monitor` (`None` = all monitors).
    pub fn record(&mut self, monitor: Option<&str>, image: &Path) {
        self.last_image = image.to_path_buf();
        match monitor {
            Some(name) => {
                self.outputs.insert(name.to_string(), image.to_path_buf());
            }
            None => {
                self.all_outputs = Some(image.to_path_buf());
                self.outputs.clear();
            }
        }
    }

    /// What to apply to the `connected` outputs. Missing files are skipped, and
    /// outputs without a saved image are left to the daemon's own cache.
    /// `fallback_monitor` only serves state files that hold just `last_image`.
    pub fn restore_targets(
        &self,
        connected: &[String],
        fallback_monitor: Option<&str>,
    ) -> Vec<RestoreTarget> {
        if self.outputs.is_empty() {
            let (monitor, image) = match &self.all_outputs {
                Some(image) => (None, image),
                None => (fallback_monitor.map(str::to_string), &self.last_image),
            };
            return image
                .exists()
                .then(|| (monitor, image.clone()))
                .into_iter()
                .collect();
        }
        connected
            .iter()
            .filter_map(|name| {
                let image = self
                    .outputs
                    .get(name)
                    .filter(|image| image.exists())
                    .or_else(|| self.all_outputs.as_ref().filter(|image| image.exists()))?;
                Some((Some(name.clone()), image.clone()))
            })
            .collect()
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(Some(serde_json::from_str(&raw)?))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let pretty = serde_json::to_string_pretty(self)?;
        std::fs::write(path, format!("{pretty}\n"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("walltag-state-{}-{name}", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        path
    }

    fn target(monitor: &str, image: &Path) -> RestoreTarget {
        (Some(monitor.to_string()), image.to_path_buf())
    }

    #[test]
    fn each_output_gets_its_own_image() {
        let (all, one, two) = (existing("all"), existing("one"), existing("two"));
        let mut state = WallpaperState::default();
        state.record(None, &all);
        state.record(Some("DP-1"), &one);
        state.record(Some("DP-2"), &two);
        let connected = ["DP-1", "DP-2", "DP-3"].map(String::from);
        assert_eq!(
            state.restore_targets(&connected, Some("DP-1")),
            [
                target("DP-1", &one),
                target("DP-2", &two),
                target("DP-3", &all)
            ]
        );
    }

    #[test]
    fn all_monitors_set_replaces_per_output_images() {
        let (one, all) = (existing("old"), existing("new"));
        let mut state = WallpaperState::default();
        state.record(Some("DP-1"), &one);
        state.record(None, &all);
        assert_eq!(state.restore_targets(&[], Some("DP-1")), [(None, all)]);
    }

    #[test]
    fn missing_image_and_unknown_output_are_skipped() {
        let kept = existing("kept");
        let mut state = WallpaperState::default();
        state.record(Some("DP-1"), &kept);
        state.record(Some("DP-2"), Path::new("/nonexistent/wall.png"));
        let connected = ["DP-1", "DP-2", "DP-3"].map(String::from);
        assert_eq!(
            state.restore_targets(&connected, None),
            [target("DP-1", &kept)]
        );
    }

    #[test]
    fn old_state_file_restores_to_the_configured_monitor() {
        let image = existing("legacy");
        let raw = serde_json::json!({ "last_image": image, "backend": "awww" });
        let state: WallpaperState = serde_json::from_value(raw).unwrap();
        assert_eq!(
            state.restore_targets(&[], Some("DP-1")),
            [target("DP-1", &image)]
        );
    }
}
