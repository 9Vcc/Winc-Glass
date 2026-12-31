## 0.3.808 · 2027-01-01

### What's changed

- Merged upstream Winc updates through upstream 0.4.401: expanded the plugin API with custom pages, code boxes with LSP/Vim/Helix support, plugin-managed terminals, folder icons, workspace extra folders, hover and edit suggestions, plugin LSP and language-server takeover, submenu and modal keyboard handling, file-permission and page-layout fixes, and a refreshed plugin page layout and scrolling model.
- Added editor and language features: Helix keybindings, LSP semantic highlighting and theme semantic token styles, call hierarchies and document highlights, diff LSP navigation and semantic styles, large-file incremental loading, hex and remote page editing, plain-text formatting and formatting budgets, GB18030/GBK save fixes, Arabic shaping and bidirectional text, Markdown math symbols/spacing and Mermaid architecture/sequence diagrams, and plain-text word count.
- Expanded Git, workspace and settings workflows: Git log commit info drawer, pinned branch lane, grouped log branches, tree and untracked-file Git actions, Git log restore protection, caret and match markers on diff overview rulers, search filters and result navigation, settings organization and folding, and improved session and draft preservation.
- Improved terminal and remote SSH workflows: terminals kept running across workspace reopen and shared between windows, coding-agent tab icons, terminal links/context actions and recent directories, opt-in SSH compression, remote LaTeX/SyncTeX compilation, remote large-file paging and shared listings, remote `GIT_EDITOR`/`winc --wait`, and Unicode-path SSH askpass fixes on Windows.
- Updated window and rendering behavior: upgraded cpui-render and cpui-icons to 0.5.0 with the local Glass transparency patch, restored full-screen state on startup, preserved windows, sessions and dialogs across native window loss, fixed hidden-window resume, and added tab shortcut hints and steadier plugin page metrics and scrolling.
- Fixed Windows issues: prevented unbound Alt shortcuts from inserting text, fixed rounded setup dropdown label truncation, limited plugin file access to user-granted folders, enforced v7 file versions and guarded remote saves, validated SQLite WAL previews, and fixed several save, close and crash edge cases.
- Kept Winc Glass customizations: Windows-only build without WSL/macOS/Linux support, glass transparency with the patched cpui-render, signed JSON update manifests with GitHub/CNB sources, custom installer/icon mappings, English/Simplified Chinese built-in UI, and no anonymous telemetry.

## 0.3.807 · 2026-12-29

### What's changed

- Fixed Windows continuing to show the Winc app icon after a file's default open app was set to Winc through "Open with": on startup Winc now fills in the missing document icon on the system-generated `*_auto_file` associations, using the type's group icon for listed extensions and the same text document icon as `.txt` for all others (including files without a dedicated icon such as `.gitattributes`); existing associations are repaired as well.
- Changed the shared `winc.file` default-app association and the installer's `Applications\winc.exe` icon to the same text document icon as `.txt`.

## 0.3.806 · 2026-12-29

### What's changed

- Merged upstream Winc updates through PR #3141 (upstream 0.4.0), including TIFF, PPTX and SQLite previews, plugin sources, the plugin marketplace with community and official code plugins, tool plugins, extended plugin capabilities, the plugin canvas and native plugin page UI primitives, auxiliary panel and plugin toolbar polish, and permission prompts for official plugins.
- Expanded navigation and workspace workflows: added Open Editors, file encoding and `codeActionsOnSave` settings, file tree sorting by type, pruning missing recent paths at startup, remembering the settings view, `ProjectRoot` support for Markdown image folders, shared Find in Files history, wrapped command palette selection, tab comparison using selected documents, Git branches and repository details in the file tree, branch suggestions, per-document word wrap, wheel speed and theme colors, and state preservation across editor, search, Markdown, Git and plugin editor workflows.
- Improved remote and Windows workflows: remote terminals now support a `$BROWSER` helper that opens URLs locally (including loopback port forwarding), shared SSH connections recover and probe after Windows resume, and remote paths, language servers and shared watchers were fixed; also fixed Windows terminals that did not open, fnm and Scoop tool discovery, JSONC detection and file associations, optional trash confirmation, and data integrity, Vim and shutdown/update stability issues.
- Added a signed plugin risk feed, malicious plugin reporting and the primary plugin index, along with file icon size budgets, organize-imports-on-save, recent commands and plugin selections, preview source-range alignment and a plugin page tree node.
- Improved performance and reliability: faster Git log loading and switching on large repositories, lower memory and program size, reduced preview/search overhead, and fixes for failed reference requests, Git diff/log/reset views and preserving adjacent staged edits.
- Removed upstream anonymous telemetry entirely: there is no telemetry worker, configuration section, settings toggle, local telemetry state, reporting endpoint or release environment variable.
- Kept Winc Glass customizations: Windows-only build without WSL/macOS/Linux support, glass transparency with the patched cpui-render, signed JSON update manifests with GitHub/CNB sources, custom installer/icon mappings and English/Simplified Chinese built-in UI.

## 0.3.805 · 2026-12-26

### What's changed

- Fixed the default icon for `.gitignore`, `.lock` and other text-icon file types when set to open with Winc on Windows: they now use the same text document icon as `.txt` instead of falling back to the Winc app icon.

## 0.3.804 · 2026-12-25

### What's changed

- Fixed Glass window rendering in maximized and fullscreen states on Windows: the layered presenter now covers the whole window rectangle and aligns the client area within it, so the UI is no longer confined to the old top-left region while the acrylic backdrop fills the rest of the screen.

## 0.3.803 · 2026-12-25

### What's changed

- Merged upstream Winc updates through PR #2873 (upstream 0.3.1030), including the code plugin runtime with declarative pages, panels, sidebar sections and document views, completions, LSP requests, diagnostics, formatting and commands, terminal integration, file pages, project listing, plugin file icons and strict sandboxing/permissions.
- Added Git Bash and MSYS2 shell integration on Windows, moved file watching to notify 9 with reliable rescans after dropped events, and fixed Windows file sharing/replacement, default-app opening, portable AppUserModelID grouping, session handling and safe saving.
- Added three-pane merge editing, diff ruler and blame improvements, aligned unchanged diff regions, diff caret/search highlights and single-file Git history, submodule diff revert, Git ignored repositories, branch favorites, commit/merge menus and richer staging actions.
- Added a visual project icon grid dialog with 48 built-in icons and color palettes, tab-bar navigation, comparing marked tabs, recent-file and session persistence, editor formatting previews, font/menu polish, Markdown TOC resizing/table fixes and smoother editor scrolling.
- Added LSP format-on-save, folding, linked editing and diagnostics improvements, usages preview, AI API key settings, plugin/Python/Vue/TypeScript language-server fixes, and faster, lower-memory search and preview pipelines.
- Added pinyin command palette matching, custom theme `tintedRows`, Vim block-paste undo and visual-mode paste fixes, PDF original-color toggle, rich HTML copy, and configurable indent-guide and terminal line-scroll settings.
- Added Windows-specific fixes for background default-app opening, registry PATH refresh in terminals, precise save identity checks, permission-safe saves, and improved remote deployment/SSH diagnostics.
- Kept Winc Glass customizations: Windows-only build without WSL/macOS/Linux support, glass transparency with the patched cpui-render, signed JSON update manifests with GitHub/CNB sources, custom installer/icon mappings and English/Simplified Chinese built-in UI.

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
