<!-- Open pull requests against `winc-glass`. Use a `type: subject` title, for example
     `fix: keep the cursor column after undo`. -->

## Summary

<!-- What does this change, and why? Link the issue it resolves, for example "Fixes #123":
     a pull request without one becomes a draft. -->

## Change type

- [ ] Bug fix
- [ ] Feature
- [ ] Performance
- [ ] Refactor
- [ ] Documentation
- [ ] Build / tooling

## Verification

<!-- Check what you ran, and name the platforms you tested on. -->

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace --locked --no-fail-fast`
- [ ] Tested by hand on: Windows

## Screenshots

<!-- For visible changes, add before and after screenshots. Delete this section otherwise. -->

## AI assistance

<!-- If AI assistance was used, you must provide the information below. Do not list AI tools as
     commit co-authors (`Co-Authored-By`). Delete this section otherwise. -->

- AI Model:
- AI Harness:

## Checklist

- [ ] The change is focused and does not include unrelated refactoring or formatting.
- [ ] Tests cover high-value behavior without adding low-value tests (see [CONTRIBUTING.md](https://github.com/9Vcc/Winc-Glass/blob/HEAD/.github/CONTRIBUTING.md)).
- [ ] New interface text is added in English (`en-US`) and Simplified Chinese (`zh-CN`).
- [ ] Startup time, memory use, and large files are not made slower (run `cargo xtask bench` when in doubt).
- [ ] I have read and agree to the [Contributor License Agreement](https://github.com/9Vcc/Winc-Glass/blob/HEAD/.github/CLA.md).
