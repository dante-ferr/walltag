## Walltag 0.1.4

### Fixes

- `--restore` puts back each monitor's own wallpaper instead of one image for all.
  Set the wallpaper once per monitor after updating, so it gets recorded.

### Install

- **Arch (pacman repo):** see https://dante-ferr.github.io/walltag/
- **crates.io:** `cargo install walltag`
- **Source:** build with Rust 1.75+, GTK 4, and Libadwaita

### Requirements

A Wayland session and either `swww` or `awww` on the host.
