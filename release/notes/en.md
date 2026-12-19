# Winc Glass release notes

## 0.3.800 · 2026-12-20

### What's changed

- Expanded the document icon set to 29 file types, adding Java, C#, Kotlin, PHP, Ruby, Swift, Lua, Dart, SQL, HTML, LaTeX and PDF icons.
- Added automatic speed-based update source selection (Auto) alongside manual GitHub and CNB choices, and moved release notes to this repository with CNB mirroring.
- Fixed in-window popup menus on Windows, including the About page update source selector.
- Merged upstream Winc updates through PR #2249: project icons from `.winc/icon.*`, a searchable language picker, duplicate/blank line removal commands, Git/AI proxy switches and a Windows default apps settings entry.
- Added Markdown link insertion when dropping files onto the editor and improved command-line file opening and recent-file tracking.
- Fixed Windows Git executable mode preservation, terminal wheel reports, tab-bar double-click new files, multi-repo log pins, Vim visual-block and regex bounds, preview image/Mermaid handling, remote TypeScript servers, LSP semantic tokens and formatter probing.

## 0.3.799 · 2026-12-20

### What's changed

- First Windows-only Winc Glass release, based on upstream Winc 0.3.798.
- Added the transparent glass theme with Windows system backdrop support.
- Switched in-app updates to signed JSON manifests with selectable GitHub or CNB sources, plus automatic speed-based source selection.
- Removed macOS, Linux and WSL support; remote SSH hosts remain supported.
- Redesigned the document icons without the dark bottom band; `.gitignore` and `Cargo.lock` now use the text document icon.
- Release notes are now read from this repository and mirrored to the CNB updater repository.
