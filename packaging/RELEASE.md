# Release process

Tagging `v*` runs [`.github/workflows/release.yml`](../.github/workflows/release.yml).
That workflow creates the GitHub Release and, when secrets are configured,
publishes to crates.io.

## Before every tag

1. Bump `version` in `Cargo.toml`.
2. Add a `<release>` entry in `assets/io.github.dante_ferr.Walltag.metainfo.xml`.
3. Update `packaging/github/RELEASE_NOTES.md` for the GitHub Release body.
4. Commit on `master` (conventional commits), then tag and push:

   ```bash
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin master
   git push origin vX.Y.Z
   ```

## What the workflow automates

| Step | Secret | Behavior when missing |
| --- | --- | --- |
| GitHub Release | (none; uses `GITHUB_TOKEN`) | Always runs |
| Pacman repo (`gh-pages`) | (none; uses `GITHUB_TOKEN`) | Always runs via `.github/workflows/pacman-repo.yml` |
| `cargo publish --locked` | `CRATES_IO_TOKEN` | Skips with a notice and prints setup steps |

### Pacman repository

Tagging `v*` (or running **Actions → Pacman repo → Run workflow**) builds the
Arch package and publishes it to the `gh-pages` branch:

`https://dante-ferr.github.io/walltag/`

Users install with the steps in `packaging/pacman/README.md`. Enable GitHub
Pages once if the API call in CI cannot (Settings → Pages → branch `gh-pages`).

## One-time secrets (GitHub → Settings → Secrets and variables → Actions)

### `CRATES_IO_TOKEN`

1. Create a crates.io account and verify email: https://crates.io
2. Create an API token: https://crates.io/settings/tokens
3. Add the token as repository secret `CRATES_IO_TOKEN`.

Never commit the token. The workflow maps it to `CARGO_REGISTRY_TOKEN`.

## Still manual (cannot fully automate)

### AUR

AUR account registration is periodically closed. When it reopens:

1. Follow [`packaging/aur/README.md`](aur/README.md) for the first upload.
2. For later releases: bump `pkgver` / checksums, regenerate `.SRCINFO`, push
   to `ssh://aur@aur.archlinux.org/walltag.git`.

There is no AUR API suitable for this repo’s CI; keep AUR updates manual.

### crates.io without the secret

```bash
cargo login
cargo publish --dry-run --locked
cargo publish --locked
```

## Verify after a release

1. GitHub Release appears for the tag.
2. If `CRATES_IO_TOKEN` is set: https://crates.io/crates/walltag shows the
   new version.
3. Optionally bump and push AUR packaging when registration allows.
