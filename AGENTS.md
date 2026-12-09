# AGENTS.md

Guidance for AI coding agents working in this repository. Human-facing docs live in `README.md`, `LEGAL.md`, and `ACCEPTABLE-USE.md`.

This project follows STE (ASD-STE100 Simplified Technical English) for prose and STE-C for code.
The key words MUST, MUST NOT, SHOULD, SHOULD NOT, and MAY have the meanings in RFC 2119.

## What this is

Cosmium is a patched Chromium (`patches/`, pinned tag in `VERSION`) plus a Rust workspace that turns JSON fingerprint profiles (`profiles/`) into `--cosmium-*` switches, launches the binary, and drives it over CDP for stealth scraping.

- `apps/cli` — the `cosmium` binary; only wires the logger and `engine`.
- `apps/engine` — library in clean-architecture layers: `domain` → `application` → `infrastructure` → `presentation` (`cli`, `http`). Dependencies point inward only; `domain` must not import from outer layers.
- `.config` — env and logging bootstrap (`cosmium-config`).
- `patches/` — Chromium C++ patches applied in `patches/series` order; `scripts/` holds the numbered build pipeline.

## Hard rules

These are enforced by CI (`.github/workflows/ci.yml`) and lefthook (`lefthook.yml`). Do not work around them.

1. **No comments anywhere.** No `//`, `///`, `//!`, `/* */`, `#` comments, or JSDoc in any source file, in any language. Put explanations in commit messages or `README.md`. The only exceptions are functional directives: shebangs, `#[expect(..., reason = "...")]`, and tool pragmas that change behavior.
2. **Max 200 lines per `.rs` file.** Split into submodules instead of growing a file.
3. **Strict clippy, zero warnings.** Workspace lints live in `[workspace.lints]` in the root `Cargo.toml` (`all`, `pedantic`, `nursery`, `cargo` at deny, plus restriction lints such as `unwrap_used`, `expect_used`, `indexing_slicing`, `panic`, `print_stdout`). Every crate opts in with `[lints] workspace = true`.
   - Fix the code; do not silence it. `#[allow]` is forbidden (`allow_attributes`).
   - If a lint truly must be suppressed, use `#[expect(clippy::lint, reason = "...")]` on the smallest possible scope.
   - Prefer `?`, `let ... else`, `.get()`, `try_from`, and `Arc::clone(&x)` over `unwrap`, indexing, and `as` casts.
   - `unwrap`, `expect`, `panic`, and indexing are allowed in tests (`clippy.toml`).
4. **`unsafe` is forbidden** (`unsafe_code = "forbid"`).
5. **Modules use `mod.rs`** (`self_named_module_files`). Do not use `foo.rs` next to `foo/`.
6. **MSRV is 1.85, edition 2024** (`rust-toolchain.toml`, `clippy.toml`).

## Commands

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
lefthook install
```

Run fmt, clippy, and tests before you consider a Rust change done.

## Conventions

- Errors: `anyhow` at application and presentation edges, `thiserror` for domain error types. Add context with `.context(...)` rather than panicking.
- Only `presentation::cli` may print to stdout. Everything else logs through `tracing`.
- Commits follow Conventional Commits with a scope, for example `feat(scrape): ...`, `ci: ...`, `chore(docker): ...`.
- Never edit files under `patches/` by hand. Regenerate them with `scripts/make-patch.sh`.

## STE-C naming rules

Start a function name with an approved verb (C3.1). Keep the contract of each verb (C3.2):

- `get` reads a value in memory, with no I/O.
- `find` can return nothing.
- `fetch` uses the network.
- `load` and `save` use storage.
- `create` makes a new persisted entity. `build` makes a value in memory.
- `validate` returns a result. `assert` panics.

Start a boolean with `is`, `has`, `can`, or `should`. Use the positive form (C1.4).
Use 4 words or fewer in a name (C2.1). Do not use vague words: handle, process, manage, data, info, util, helper (C1.6).
Record each domain word in `LEXICON.md` (C9.1). Read it before you give a name to a new thing.

## STE prose rules

These rules apply to commit messages, PR descriptions, error messages, log lines, and agent prompts.

- Use one word for one meaning. Do not rotate synonyms (W1.1).
- Use simple words and the active voice (W1.4, W3.3).
- Write one instruction per sentence, in 20 words or fewer, in the imperative (W5.1, W5.3).
- Put a condition before the instruction (W5.4).
- Write a description in 25 words or fewer (W6.1).
- Write one event per log line, in the simple past (C7.4).
- Write an error message that says what failed, why, and what to do next (C7.3).

## Tools

If the skills `ste-writing`, `ste-code`, and `ste-review` are installed, use them for the full rules and dictionary.
