# Releasing Winc (Windows)

Releases are triggered by pushing an annotated version tag `v<version>` (or by manually dispatching
the Release workflow on an existing tag). The Release workflow resolves the source commit and
version, builds the Windows x64 packages, publishes a GitHub Release directly (no draft
review step), and mirrors the release assets, `update-windows.json` and release notes to the CNB
updater repository.

Raise the version in `VERSION`, add a matching section to `release/notes/en.md` and
`release/notes/zh-cn.md`, commit them, and push the matching tag `v<version>`: the workflow
rejects a tag that does not equal `v<version>`. To retry a failed build, rerun the Release workflow
on the existing tag; the same tag's assets are replaced. Older releases and tags are never removed
on GitHub or CNB.

## Layout

| Path | Contents |
| --- | --- |
| `.github/workflows/release.yml` | Entry point: resolves source/version, runs Windows builds, publishes GitHub Release and mirrors to CNB |
| `.github/workflows/release-windows.yml` | Reusable Windows build, signing and packaging job |
| `.github/actions/build-setup/` | Shared source check and toolchain setup; pins the release Rust version |
| `release/windows/` | `package.ps1` (NSIS, MSI, portable zip), `sign.ps1`, `signpath.ps1`, `verify.ps1`, `conpty.ps1`, installer templates |
| `release/common/` | Shared by the release steps: version, build config, update metadata signing, remote servers, manifests, release notes, GitHub/CNB publication |
| `release/notes/` | Per-language release notes (`en.md`, `zh-cn.md`); each version is a `## <version> · <date>` section |

## Version and source

The release version is the single line of the `VERSION` file at the repository root. To prepare a
version, edit that file, commit it, create the annotated tag `v<version>`, and push the tag. The
program reads the same file at compile time through the `winc-version` crate.

The crates themselves carry no version: Cargo hashes a package's version into its build
artifacts, so a version in `Cargo.toml` would rebuild every crate from scratch on each release and
leave the old artifacts in `target`. `Cargo.lock` therefore does not change with the release
version. The Release workflow rejects a `Cargo.lock` that does not match `Cargo.toml`, a tag that
does not equal `v<version>`, a checkout that differs from the workflow's immutable commit, or a
tag that moved after the build began.

The Release workflow can also be dispatched manually. With `release_tag` set, a branch-context
request dispatches a new run on that existing tag. With no tag selected, a branch run builds
downloadable Actions artifacts and does not create a Release. The builds sign update metadata, so
a branch run needs that branch added to the `release` environment's deployment branches first. An
existing version tag is not recreated; rerun the Release workflow on that tag to retry a failed
build.

## Signing configuration

Store private values as **Secrets** of the `release` environment (**Settings → Environments →
release**), not as repository Secrets, Variables or committed files. The environment admits only
`v*` tags and needs a maintainer's approval, so a workflow changed on a branch cannot read the
keys. Each release run waits for that approval before the Windows builds and publication start.

| Secrets | Purpose |
| --- | --- |
| `WINC_UPDATE_PRIVATE_KEY` | Required: contents of an exported Ed25519 key file, base64 encoding a 32-byte seed; signs every NSIS and MSI installer |
| `CNB_TOKEN` | Required for CNB publication: CNB access token with `repo-release:rw` and `repo-code:rw` on the updater repository. If unset, the CNB step prints a notice and is skipped |
| `SIGNPATH_API_TOKEN` | Optional Windows Authenticode provider via [SignPath](https://signpath.io); pair with `release` environment Variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, and optional `SIGNPATH_SIGNING_POLICY` (defaults to `release-signing`) |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Optional local Windows Authenticode provider; certificate is a base64-encoded PFX |

A complete SignPath configuration takes priority over a local Windows PFX certificate (signing
`winc.exe` and `winc-pty.exe` via the `winc-binaries` artifact configuration before packaging, then
signing the NSIS and MSI installers via `winc-installers`). Partial provider configuration fails;
without a Windows signing provider, installers are unsigned. Updater signatures remain mandatory.

`WINC_UPDATE_PRIVATE_KEY` is an Ed25519 seed that signs every update package (the installer's
SHA-256 and signature are stored in the signed update metadata). Store it in the `release`
environment; it is never shared with other projects. Generate a dedicated Winc key and encode its
32-byte seed as standard base64 with padding; do not commit it. Older 96-byte exports are rejected.
Keep this key across releases: an installed application trusts the public key embedded in its
build.

The build derives the compilation variables through `release/common/config.mjs`:
`WINC_UPDATE_GITHUB_MANIFEST`, `WINC_UPDATE_CNB_REPO`, `WINC_UPDATE_CNB_MANIFEST`, and
`WINC_UPDATE_PUBLIC_KEY`. `WINC_UPDATE_CNB_REPO` defaults to `MR9vcc/WincGlass-Updater` and can be
overridden with the repository Variable `CNB_REPO`.

## Release assets

| Asset | Contents |
| --- | --- |
| `Winc-<version>-windows-x64-setup.exe` | NSIS installer (x86_64) |
| `Winc-<version>-windows-x64.msi` | MSI installer (x86_64) |
| `Winc-<version>-windows-x64-portable.zip` | Portable zip (x86_64) |
| `update-windows.json` | Signed in-app update manifest for GitHub Releases; the CNB manifest is written to the updater repository's `main` branch |
| `winc-server-<version>-Windows-x86_64` | Remote server program for Windows SSH hosts |
| `SHA256SUMS` | Checksums of the release assets, including `update-windows.json` |

### Windows package managers

Both read the published GitHub Release; neither is built here.

- **winget** (`DEEIX-AI.Winc`): the manifest lives in microsoft/winget-pkgs; this repository does
  not submit new versions to it. The installers update themselves, so winget only sees the newer
  version.
- **Scoop** (`winc`, in the Extras bucket): the manifest lives in ScoopInstaller/Extras and its bot
  follows new releases. It depends on these names staying as they are: the tag `v<version>`, the
  asset `Winc-<version>-windows-x64-portable.zip`, `SHA256SUMS`, and `winc.exe`, `bin\winc.cmd` and
  the `data` folder inside the zip. Scoop keeps `data` across versions. A Scoop install does not
  update itself: it finds Scoop's record beside `winc.exe` and tells the user to run
  `scoop update winc`.

## Update sources (GitHub and CNB)

The app checks the JSON manifest from the source selected in Settings (`update.source`: `auto`,
the default, `github`, or `cnb`). `auto` requests both manifests concurrently, picks the faster
successful source, and caches the choice for a short time. No Sparkle appcast or `winc.si` update
channel is used.

| Source | Manifest URL | Package URL |
| --- | --- | --- |
| GitHub Releases | `https://github.com/9Vcc/Winc-Glass/releases/latest/download/update-windows.json` | `https://github.com/9Vcc/Winc-Glass/releases/download/v<version>/<file>` |
| CNB updater | `https://cnb.cool/MR9vcc/WincGlass-Updater/-/git/raw/main/update-windows.json` | `https://cnb.cool/MR9vcc/WincGlass-Updater/-/releases/download/v<version>/<file>` |

The manifest generated by `release/common/release-manifest.mjs` has this shape:

```json
{
  "version": "0.3.798",
  "page": "https://github.com/9Vcc/Winc-Glass/releases/tag/v0.3.798",
  "pub_date": "2026-12-19T00:00:00.000Z",
  "platforms": {
    "windows-x64": {
      "nsis": { "url": "...", "length": 123, "sha256": "64-hex", "signature": "base64-ed25519" },
      "msi": { "url": "...", "length": 456, "sha256": "64-hex", "signature": "base64-ed25519" }
    }
  }
}
```

The client chooses `windows-x64` and `nsis` or `msi` (a portable installation
only reads the version to show an update notice). It verifies the download's length, SHA-256 and
Ed25519 signature before installing or preparing the update.

The GitHub manifest is served from `releases/latest`: the GitHub Release must be published (not a
draft) and must not be a prerelease. The publish job creates the GitHub Release directly with
`draft: false`; a prerelease version (`-` in the version) is published with `prerelease: true`, so
`releases/latest` will not point at it.

The CNB updater repository root `update-windows.json` on `main` points at CNB Release attachments
for the matching tag. Both GitHub and CNB keep every historical Release and tag: an installed
version downloads its own `winc-server-<version>-<system>` from the Release with its version tag
whenever it meets a new kind of host, and cannot connect to one without it. CNB publication on a
retry replaces only the same tag's Release and pushes the root manifest; it never prunes old
releases or tags. When the CNB token is configured, the updater repository is created on first
publish if it is still empty.

Release notes live in `release/notes/en.md` and `release/notes/zh-cn.md`, with one
`## <version> · <date>` section per version. The app reads them from the selected update source's
raw files (`crates/winc-app/src/release_notes.rs`), falling back to the other source if the first
request fails. GitHub Release bodies come from `en.md` plus the download table; CNB Release bodies
use the `zh-cn.md` section. The CNB updater repository `main` branch mirrors `update-windows.json`
and both release notes files. In-app download and release-page links follow the selected source.

Windows NSIS installations are per-user; MSI installations are per-machine and use the fixed
UpgradeCode `00FDC6A5-D527-59AE-B4A5-E051B25222F3`. Do not change it between releases. Each installer
writes `winc-installation` beside the executable. The updater selects the matching NSIS/MSI entry,
verifies its length, SHA-256 and Ed25519 signature, waits for the app to exit, installs silently,
and restarts only when requested. MSI updates request elevation when required. Portable
installations continue to use manual updates.

## Verification and publication

Before uploading, Windows checks signatures and exercises NSIS/MSI installation and the update
launcher using paths containing spaces. Each architecture build signs its installers and uploads
`update-meta-windows-<arch>` metadata (`name`, `length`, `sha256`, `signature`).

The single publication job downloads `release-assets-*` and `update-meta-*`. It refuses missing,
duplicate or unexpected assets, stale metadata, length or SHA-256 mismatches, and invalid
signatures. It generates the GitHub `update-windows.json`, writes `SHA256SUMS` (including the
manifest), publishes the GitHub Release directly, and replaces the same tag's assets on retry. It
then mirrors the assets to the CNB updater repository and pushes the CNB `update-windows.json`
and release notes to `main`; older releases and tags are left untouched.
