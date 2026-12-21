## 0.3.801 · 2026-12-21

### What's changed

- Merged upstream Winc updates through PR #2300 (upstream 0.3.978), including the experimental JavaScript/TypeScript debugger with breakpoints, DAP client and plugin-declared debuggers.
- Added remote Docker container support (attach to running local and remote containers), server download progress, detailed error causes and manual server import.
- Added plugin localization support with runtime external language catalogs, plus interface language details in plugin pages.
- Upgraded CPUI to cpui-render 0.4.2 and cpui-icons 0.4.1, adding OpenType font features, background font preloading, batch ASCII cell drawing, incremental caret damage redraws and background wrapping for large documents.
- Refactored theme, keymap and layout into dedicated winc-theme, winc-keymap and winc-layout crates; split oversized modules and unified file picker specifications.
- Added Git log single-file restore, cached remote Git inspection, worktree search from the status bar, Go to Definition in the side pane, Find in Files export/copy actions, Ctrl+I completion, remote absolute paths in Quick Open, remote terminal stdin via `winc -`, remote branch pull picker, image hover previews and Markdown word counts.
- Added moving tabs to another window, multi-step plugin shortcuts, hover information from all language servers, inactive-code fading, Nova file icon, Windows AppUserModelID taskbar grouping, non-UTF-8 Windows tool output decoding, status bar polish, Windows PDF exit crash fix, wide terminal PUA icon spacing, unlimited tab-limit display, scrollbar hover widening and stale Git overlay fixes.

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
