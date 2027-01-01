# abece — project rules

Turkish text handling for Rust, `no_std` with `alloc`. `README.md` says what the crate offers; `docs/DESIGN.md` says why it works this way and what it leaves out on purpose. A change that goes against a choice recorded there changes `DESIGN.md` first.

## What every change keeps

- **Stored output is a contract.** Programs keep what `search_fold` and `sort_key` return in their databases, so that output moves only in a breaking release, and `CHANGELOG.md` says what moved and what did not. The plain models in `tests/model/` say what is right: an optimisation answers to them, and a change to a model is a change to the output.
- **Speed is part of what the crate offers.** Measure a change to anything `benches/` times against the last release. A slowdown is a price: accept it only for something worth more, and let the commit say what was paid and what it bought.
- **Rules, not open word lists.** A list that can never be complete is not added. What a word's form does not show, the caller says (`SuffixOptions`, `attach_spoken`); a closed set (letters, numbers, units, words of two letters) is fine.
- **One required dependency.** Anything beyond `unicode-normalization` is an optional feature or a development dependency, argued in `DESIGN.md`.

## Checks

The `run` steps of `.github/workflows/ci.yml` are the list; run them before calling work done. Easy to miss:

- `cargo test --lib --no-default-features`: the library as a `no_std` target would build it
- `cargo +1.85 check --lib --all-features`, then with `--no-default-features`: the `rust-version` in `Cargo.toml`
- `cargo publish --dry-run` needs `--allow-dirty` while changes are uncommitted
- a breaking change to the public API bumps the version in the same push, or CI's semver check fails

## Git

- Small Conventional Commits in English, `!` on a breaking change; code, docs and commit messages are in English, with Turkish as the data.
- No tool attribution: no `Co-Authored-By` trailer, no "Generated with" line.