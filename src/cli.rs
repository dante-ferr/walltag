use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, Result};
use clap::Parser;

use crate::backends::{connected_outputs, restore_wallpaper, ApplyOptions, WallpaperState};
use crate::config::AppConfig;

#[derive(Parser, Debug)]
#[command(name = "walltag", version, about = "Wallpaper manager for Wayland")]
pub struct Cli {
    /// Restore each monitor's last wallpaper without opening the GUI (for compositor autostart).
    #[arg(long)]
    pub restore: bool,

    /// Skip `post_command` after setting or restoring a wallpaper.
    #[arg(long)]
    pub no_post_command: bool,

    /// Override the wallpaper root for this run.
    #[arg(long)]
    pub wallpaper_root: Option<PathBuf>,
}

impl Cli {
    pub fn run_headless(self, mut config: AppConfig) -> Result<()> {
        if let Some(root) = self.wallpaper_root {
            config.wallpaper_root = root;
            config.expand_paths()?;
        }

        let state_path = config.state_path();
        let state = WallpaperState::load(&state_path)?
            .context("no saved wallpaper state; open the app and set a wallpaper first")?;

        let mut options = ApplyOptions::from_config(&config);
        if self.no_post_command {
            options = options.without_post_command();
        }
        let connected = if state.outputs.is_empty() {
            Vec::new()
        } else {
            connected_outputs(config.backend)?
        };
        let targets = state.restore_targets(&connected, options.monitor.as_deref());
        if targets.is_empty() {
            anyhow::bail!("no saved wallpaper to restore; the saved files may be gone");
        }

        // One output failing must not leave the others unrestored.
        let mut failure = None;
        for (monitor, image) in targets {
            options.monitor = monitor;
            let output = options.monitor.as_deref().unwrap_or("all monitors");
            match restore_wallpaper(config.backend, &image, &options) {
                Ok(()) => tracing::info!(
                    "Restored wallpaper via {} on {output}: {}",
                    config.backend.as_str(),
                    image.display()
                ),
                Err(err) => {
                    tracing::error!("Failed to restore {output}: {err:#}");
                    failure = Some(err);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }

    pub fn persist_last_wallpaper(
        config: &AppConfig,
        monitor: Option<&str>,
        image: &std::path::Path,
    ) -> Result<()> {
        // Applies run on worker threads; keep the read-modify-write whole.
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        let path = config.state_path();
        // An unreadable state file is replaced rather than blocking every save.
        let mut state = WallpaperState::load(&path)
            .ok()
            .flatten()
            .unwrap_or_default();
        state.record(monitor, image);
        state.backend = Some(config.backend.as_str().to_string());
        state.save(&path).context("write wallpaper state.json")?;
        Ok(())
    }

    pub fn ensure_wallpaper_root(config: &AppConfig) -> Result<()> {
        fs::create_dir_all(&config.wallpaper_root).with_context(|| {
            format!("create wallpaper root {}", config.wallpaper_root.display())
        })?;
        Ok(())
    }
}
