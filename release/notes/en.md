## 0.3.802 · 2026-12-23

### What's changed

- Merged upstream Winc updates through PR #2557 (upstream 0.3.1030), including the redesigned file-association icon set with 12 new language icons (C++, C#, Java, Kotlin, Swift, PHP, Ruby, SQL, Lua, YAML, Vue and Zig), QML syntax and language-server support, and the Angular template language; removed the app icon switcher and built-in Traditional Chinese interface.
- Added terminal split panes (right or below), dragging changed files from the Git commit view into terminals, remote terminals over the editor connection on Windows, terminal file checks, and smoother precision-touchpad scrolling.
- Added comparing two marked tabs, opening the file-tree Space selection in preview, an open editors sidebar with persisted recent files, auto-fetching all workspace repositories, opening untracked files from the commit view, a Git branch merge command, commit file diffs from blame, search within open files with stop/progress controls, symlink-following search and scoped Find in Folder.
- Added plugin sidebar buttons and built-in buttons in plugin bars, debug panel improvements (open from the tab bar, generate debug configurations, language-server Problems panel with an opt-in language services setting), font menu previews rendered in their own typeface, HTTP JSON response formatting, and IDEA-scheme column selection and duplicate-selection shortcuts.
- Improved preview and editor behavior: readable tall images, Markdown heading jump highlighting and return-to-position, nested code fences, table math boundaries, semantic highlighting in sticky scroll rows, indent-guide settings, multi-paragraph prose formatting, and HTML/JSON/QML language support.
- Upgraded cpui-render to 0.4.3 while keeping the local Glass transparency patch, and refreshed bundled syntax and language support.
- Fixed Windows issues including update restart loops and MSI verification, Windows 11 custom-titlebar DWM alignment, minimized-window frame drawing, shortcut AppUserModelID saving, Python interpreter configuration for built-in language servers, backup retries, auto-save revision caching, tab-limit redraws, and untitled-file name/language preservation after failed save rollback.
- Kept the Winc Glass customizations: Windows-only build, transparent glass theme, signed JSON update manifests with GitHub and CNB sources, installer and file-type icon mappings, and removal of macOS/Linux/WSL support.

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
