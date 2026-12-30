# Contributing to winc

Thank you for helping improve winc. This guide explains how to propose a change and what a pull
request needs before it can be merged.

## Before You Start

- Search the existing issues and pull requests first.
- Keep changes focused; for a larger change, such as a new feature, a new module, or a change to the
  rendering pipeline, discuss it in an issue before writing code.
- Report security problems privately as described in [SECURITY.md](SECURITY.md), not in a public
  issue.
- Read and sign the [Contributor License Agreement](CLA.md).

## Issues

Open issues from the [issue forms](https://github.com/9Vcc/Winc-Glass/issues/new/choose), also when
writing them with a tool, and keep the headings: the forms set the issue type, and a workflow labels
each issue by its answers. An issue written without a form is marked `status: needs template` until
it is edited to follow one.

| Label | Meaning |
| --- | --- |
| `area: …` | The part of winc concerned, from the Area field |
| `platform: …`, `arch: …` | The system and processor, from the Platform field |
| `status: needs template` | Not written with a form; cleared once it is edited to follow one |
| `status: needs info` | Waiting for the author; closed after 14 days without a reply and reopened when the author replies |
| `duplicate`, `wontfix` | Closed as a duplicate, or as not planned |

Maintainers track progress and priority in the project, and can mark an issue with a comment that
starts with `/needs-info` (followed by what is missing), `/duplicate #123` or `/wontfix`; the last
two also close it.

## Branches

- `winc-glass` is the maintained branch and the repository's default branch. Fork the repository,
  create a branch from `winc-glass`, and open your pull request against `winc-glass`.

## Setting Up

Winc Glass builds on Windows with Rust 1.100.0; `rust-toolchain.toml` selects the toolchain and
installs rustfmt and clippy.

```powershell
cargo run --release                 # build and run
cargo test -p winc-app --lib --locked
```

## Before Opening a Pull Request

Run the checks locally before opening a pull request; all of them must pass without warnings:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
$env:RUSTDOCFLAGS = "-D warnings"; cargo doc --workspace --no-deps
```

If your change can affect startup time, memory use, or scrolling, also run `cargo xtask bench` and
include the results in the pull request.

## Guidelines

- Keep each pull request focused on one change. Do not mix in unrelated refactoring or formatting.
- Run `cargo fmt` before committing. `rustfmt.toml` holds the settings, and CI rejects code that
  is not formatted.
- Add tests for fixed bugs and new behavior. Tests check behavior, not appearance: show visual
  changes with before and after screenshots in the pull request rather than tests for colors,
  animations, or layout details. A test counts as low value if any one of these three is true —
  leave it out of the pull request:
  - **Unlikely to regress.** The behavior it checks almost never breaks.
  - **Harmless on failure.** If it did fail, nothing serious would go wrong.
  - **Slow.** It noticeably slows down the test suite.

  Rules that go with this:
  - **Keep these:** tests that guard against data loss, writing to the wrong target, or state
    corruption.
  - **How many:** one or two focused tests per feature at most. Zero is fine.
  - **Expectations:** never write wrong behavior into a test as the expected result.
  - **Cleanup:** delete throwaway tests before committing. Remove tests that a change makes
    obsolete. Ask before deleting or weakening a test that still applies.
- Follow the structure of the surrounding code: put logic in the crate that owns it (see the crate
  table in the [README](../README.md)), and keep platform-specific code behind the existing platform
  modules.
- Avoid new dependencies unless they are clearly needed. winc keeps its binary small and its startup
  fast, so every dependency is weighed against that.
- Interface strings live in the Fluent bundles of `winc-i18n`. Add new strings in English
  (`en-US`) and Simplified Chinese (`zh-CN`).
- Write comments in a formal, neutral style, wrapped at 100 columns. Describe what the code does and
  why, not how it changed over time.

## AI Assistance

AI-assisted contributions are welcome. We do not discourage using AI tools, as long as you review,
understand, test, and take full responsibility for every change you submit.

- Do not add AI models, assistants, or bots as Git commit co-authors (for example, `Co-Authored-By:`
  trailers pointing to AI tools or models).
- If you used AI assistance, you must fill in both **AI Model** and **AI Harness** in the pull
  request template. Give the specific model name/version and thinking or reasoning effort (for
  example, `Gemini 4 Carbon (High)`, `Claude Opus 5.6 Max`, or `GPT Astra 6.3 Ultra`), along with
  the harness or tool used (for example, `Antigravity`, `Claude Code`, `Cursor`, or `Codex`).

## Commit Messages

Write every commit subject, and every pull request title, in the form `type: subject`:

- `type` is one of `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`,
  `style`, or `test`, in lowercase, followed by a colon and one space. There is no scope in
  parentheses.
- `subject` describes the change in the imperative mood, in printable ASCII: English letters,
  digits, spaces, and ASCII punctuation such as `,` `.` `;` `(` `)` `"`. Non-ASCII characters,
  such as CJK text, full-width punctuation, or emoji, are rejected.
- The body, if any, is free-form. Explain why the change is needed, and wrap it at 72 columns.
- Do not include AI `Co-Authored-By:` trailers in commit messages.

Examples:

- `feat: add a minimap to the editor`
- `fix: keep the cursor column after undo`
- `perf: reuse glyph caches across frames, halving redraw time`
- `docs: explain the release workflow`

Pull requests are squash-merged into `winc-glass`, so the pull request title becomes the commit
message. Some subjects that Git and GitHub write themselves are exempt:

- merge commits, for example after merging `dev` into your branch to resolve conflicts;
- reverts written by `git revert` or the GitHub Revert button (`Revert "feat: ..."`);
- autosquash commits (`fixup! ...`, `squash! ...`, `amend! ...`);
- for pull requests from `dev` into `main`, which are merged with a merge commit, titles that start
  with `Merge`.

To fix a commit subject, reword it with `git commit --amend` or `git rebase -i`, then force-push
your branch.

## Pull Request Review

A maintainer reviews every pull request that is ready for review; drafts are not reviewed.
Maintainers may ask for changes, or close a pull request that does not fit the project's direction.
A pull request should link the issue it resolves and all commit authors must have signed the CLA.

## License

By contributing, you agree to the [Contributor License Agreement](CLA.md), and your contributions
are licensed under the [GNU General Public License, version 3 or later](../LICENSE).
