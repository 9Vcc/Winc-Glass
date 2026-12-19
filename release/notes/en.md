# Winc Glass release notes

## 0.3.799 · 2026-12-20

### What's changed

- First Windows-only Winc Glass release, based on upstream Winc 0.3.798.
- Added the transparent glass theme with Windows system backdrop support.
- Switched in-app updates to signed JSON manifests with selectable GitHub or CNB sources, plus automatic speed-based source selection.
- Removed macOS, Linux and WSL support; remote SSH hosts remain supported.
- Redesigned the document icons without the dark bottom band; `.gitignore` and `Cargo.lock` now use the text document icon.
- Release notes are now read from this repository and mirrored to the CNB updater repository.
