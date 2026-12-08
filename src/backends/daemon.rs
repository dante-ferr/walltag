//! Start `swww-daemon` / `awww-daemon` when the configured backend needs them.
//!
//! Matches Waypaper: check whether the client can talk to a daemon, spawn one
//! if missing, then wait briefly for the socket before `img`.

use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

const READY_TIMEOUT: Duration = Duration::from_secs(3);
const READY_POLL: Duration = Duration::from_millis(50);

/// Ensure `daemon` is running and accepting `client query` before wallpaper calls.
pub fn ensure_running(daemon: &str, client: &str) -> Result<()> {
    if client_ready(client) {
        return Ok(());
    }

    if !daemon_alive(daemon) {
        tracing::info!("starting {daemon}");
        Command::new(daemon)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("start {daemon}"))?;
    }

    wait_until_ready(client)
}

/// Names of the outputs the running daemon draws on.
pub fn outputs(client: &str) -> Result<Vec<String>> {
    let output = Command::new(client)
        .arg("query")
        .output()
        .with_context(|| format!("run {client} query"))?;
    if !output.status.success() {
        bail!("{client} query exited with {}", output.status);
    }
    Ok(parse_outputs(&String::from_utf8_lossy(&output.stdout)))
}

/// `query` prints `: DP-1: 2560x1440, ...` (awww) or `DP-1: 2560x1440, ...` (swww).
fn parse_outputs(query: &str) -> Vec<String> {
    query
        .lines()
        .filter_map(|line| {
            let line = line.strip_prefix(": ").unwrap_or(line);
            line.split_once(": ").map(|(name, _)| name.to_string())
        })
        .collect()
}

fn daemon_alive(daemon: &str) -> bool {
    Command::new("pgrep")
        .args(["-x", daemon])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn client_ready(client: &str) -> bool {
    Command::new(client)
        .arg("query")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn wait_until_ready(client: &str) -> Result<()> {
    let start = Instant::now();
    loop {
        if client_ready(client) {
            return Ok(());
        }
        if start.elapsed() >= READY_TIMEOUT {
            bail!("{client} daemon did not become ready within {READY_TIMEOUT:?}");
        }
        thread::sleep(READY_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_output_names_from_both_query_formats() {
        let query = ": DP-2: 2560x1440, scale: 1, currently displaying: image: /a.png\n\
                     HDMI-A-1: 1080x1920, scale: 1, currently displaying: image: /b.png\n";
        assert_eq!(parse_outputs(query), ["DP-2", "HDMI-A-1"]);
    }
}
