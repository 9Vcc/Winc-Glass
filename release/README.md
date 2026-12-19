# Releasing winc (Windows)

Every merge into `main` is a release. It creates the annotated tag `v<version>`, explicitly
dispatches the Release workflow on that tag, builds the Windows x64 and arm64 packages, and
assembles one **draft** GitHub Release. A maintainer reviews and publishes the draft. No build job
uploads directly to a Release.

Raise the version on `dev` before opening the pull request into `main`: its "Release version" check
fails while the version is already tagged, and a push to `main` with such a version fails instead
of releasing it again. To retry a failed build, rerun the Release workflow on the existing tag.

## Layout

| Path | Contents |
| --- | --- |
| `.github/workflows/release-tag.yml` | Tags each merge into `main` and starts the Release workflow |
| `.github/workflows/release.yml` | Entry point: prepare, the Windows builds, and the draft |
| `.github/workflows/release-prepare.yml` | Resolves the source commit and release tag |
| `.github/workflows/release-windows.yml` | Reusable Windows x64/arm64 build and packaging job |
| `.github/actions/build-setup/` | Shared source check and toolchain setup; pins the release Rust version |
| `release/windows/` | `package.ps1` (NSIS, MSI, portable zip), `sign.ps1`, `signpath.ps1`, `verify.ps1`, `conpty.ps1`, installer templates |
| `release/common/` | Shared by the release steps: version, build config, update signing, remote servers, asset staging, publication |

## Version and source

The release version is the single line of the `VERSION` file at the repository root. To prepare a
version, edit that file, commit it, then merge into `main`. The program reads the same file at
compile time through the `winc-version` crate.

The crates themselves carry no version: Cargo hashes a package's version into its build
artifacts, so a version in `Cargo.toml` would rebuild every crate from scratch on each release and
leave the old artifacts in `target`. `Cargo.lock` therefore does not change with the release
version. The Release workflow rejects a `Cargo.lock` that does not match `Cargo.toml`, a tag that
does not equal `v<version>`, a checkout that differs from the workflow's immutable commit, or a
tag that moved after the build began.

The Release workflow can also be dispatched manually. With `release_tag` set, a branch-context request
dispatches a new run on that existing tag. With no tag selected, a branch run builds downloadable
Actions artifacts and does not create a Release. The builds sign the update feed, so a branch run
needs that branch added to the `release` environment's deployment branches first. An existing
version tag is not recreated; rerun the Release workflow on that tag to retry a failed build.

## Signing configuration

Store private values as **Secrets** of the `release` environment (**Settings → Environments →
release**), not as repository Secrets, Variables or committed files. The environment admits only
`v*` tags and needs a maintainer's approval, so a workflow changed on a branch cannot read the
keys. Each release run waits for that approval before the Windows builds start.

| Secrets | Purpose |
| --- | --- |
| `WINC_UPDATE_PRIVATE_KEY` | Required: contents of a current Sparkle exported key file, base64 encoding a 32-byte Ed25519 seed |
| `SIGNPATH_API_TOKEN` | Optional Windows Authenticode provider via [SignPath](https://signpath.io); pair with `release` environment Variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, and optional `SIGNPATH_SIGNING_POLICY` (defaults to `release-signing`) |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Optional local Windows Authenticode provider; certificate is a base64-encoded PFX |

A complete SignPath configuration takes priority over a local Windows PFX certificate (signing
`winc.exe` and `winc-pty.exe` via the `winc-binaries` artifact configuration before packaging, then
signing the NSIS and MSI installers via `winc-installers`). Partial provider configuration fails;
without a Windows signing provider, installers are unsigned. Updater signatures remain mandatory.

`WINC_UPDATE_PRIVATE_KEY` is a **Sparkle seed** that signs every update package and appcast. Store
it in the `release` environment; it is never shared with other projects. With the pinned Sparkle
tools, generate a dedicated Winc key and export it using
`generate_keys --account com.deeix.winc`, followed by
`generate_keys --account com.deeix.winc -x <private-key-file>`. Use the exported file's contents as
the Secret; do not commit it. Older 96-byte Sparkle exports are rejected.
Keep this key across releases: an installed application trusts the public key embedded in its build.

The build derives `WINC_UPDATE_PUBLIC_KEY` from that seed and `WINC_UPDATE_CHANNELS` from the
version through `release/common/config.mjs`. Neither needs a repository Variable.

## Release assets

| Asset | Contents |
| --- | --- |
| `Winc-<version>-windows-x64-setup.exe` | NSIS installer (x86_64) |
| `Winc-<version>-windows-x64.msi` | MSI installer (x86_64) |
| `Winc-<version>-windows-x64-portable.zip` | Portable zip (x86_64) |
| `Winc-<version>-windows-arm64-setup.exe` | NSIS installer (ARM64) |
| `Winc-<version>-windows-arm64.msi` | MSI installer (ARM64) |
| `Winc-<version>-windows-arm64-portable.zip` | Portable zip (ARM64) |
| `appcast-windows.xml`, `appcast-windows-arm64.xml` | Signed in-app update feeds |
| `winc-server-<version>-Windows-x86_64`, `winc-server-<version>-Windows-aarch64` | Remote server programs for Windows SSH hosts |
| `SHA256SUMS` | Checksums of the release assets |

The Windows build also compiles the WSL file watcher (`winc-watch`) for Linux targets; it is
shipped inside the Windows packages and runs in WSL distributions, not as a separate release build.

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

### Update channel (winc.si)

The workflows only produce these files; winc.si deploys them and serves the update channel. The
contract between the two:

| Version | Channel URL built into the app |
| --- | --- |
| Release, such as `1.2.0` | `https://winc.si/releases` |
| Prerelease, such as `1.2.0-beta.1` | `https://winc.si/releases/beta` |

The app reads `<channel URL>/appcast-windows.xml` (or `appcast-windows-arm64.xml`), and each
appcast's download URLs are `<channel URL>/<file name>`. To ship a version, deploy its appcasts and
the files they list to that URL, together with its two `winc-server-<version>-Windows-*` files.
Keep the servers of every released version there: an installed version downloads its own servers
whenever it meets a new kind of host, and cannot connect to one without them. Appcasts are signed,
so winc.si must serve them unchanged. The channel URL is defined once, in `channelBase` in
`release/common/config.mjs`.

The in-app release notes are not part of a channel. The app reads
`https://winc.si/releases/notes/<language>.md` (`en.md`, `zh-cn.md`) when the user opens them;
winc.si generates these files from its changelog. Each release starts with a `## <version> · <date>`
line, which the app uses to pick the releases to show (`crates/winc-app/src/release_notes.rs`).

Windows NSIS installations are per-user; MSI installations are per-machine and use the fixed
UpgradeCode `00FDC6A5-D527-59AE-B4A5-E051B25222F3`. Do not change it between releases. Each installer
writes `winc-installation` beside the executable. The updater selects the matching NSIS/MSI
enclosure, verifies its signature, waits for the app to exit, installs silently, and restarts only
when requested. MSI updates request elevation when required. Portable installations continue to use
manual updates.

## Verification and publication

Before uploading, Windows checks signatures and exercises NSIS/MSI installation and the update
launcher using paths containing spaces.

The single publication job requires both verified Windows target artifacts. It refuses missing,
duplicate or unexpected assets, multiple drafts for the tag, and replacing an already published
Release. Retrying a draft replaces the same expected asset names. Publishing remains a manual
action after reviewing the draft, release notes and checksums.
