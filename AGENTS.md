# AGENTS.md

Instructions for agents (Claude, Codex, Copilot and others) working in this repo.

## Working on warmup-rs

This repository builds `warmup-rs`, a Rust command-line tool that writes TMDBHelper and Kodi caches directly.
Start with the Clap arguments and mode dispatch in `src/main.rs`. See `CONTRIBUTING.md`,
`site/content/contributing.md` and the PR template. Keep `CLAUDE.md` importing this guide and
leave the managed Oxide block intact.

- Follow `src/seed.rs`, `src/state.rs` and `src/worker.rs` for the metadata crawl, persistent
  queue, and batched SQLite writes. `src/api/` fetches TMDB data. `src/cache/mapper.rs` maps it
  into `ItemDetails.db`. See `src/fanart.rs` for additional artwork and `src/images/` for image
  files, Kodi hashes and `Textures13.db`. The separate `pg-refresh` mode in `src/pgrefresh.rs`
  refreshes a PostgreSQL proxy's `api_cache`.
- Check `src/paths.rs` before running a crawl. Desktop defaults use `./output`. CoreELEC,
  LibreELEC and OpenELEC default to Kodi's own files. Use disposable copies and check path
  overrides and inherited `WARMUP_*` variables. Get explicit authorization for live requests,
  real database writes, deployment and the SSD TRIM helpers, which write to block devices.
- Use `anyhow` context and `tracing` for actionable failures. Preserve typed TMDB errors.
  Keep API keys, connection strings, credential-bearing URLs, personal paths, and internal
  infrastructure out of commits, logs, screenshots, and GitHub. Follow `SECURITY.md` for
  private reporting of security problems. Keep sensitive details out of the public workflow.

## Setup and validation

Use stable Rust (edition 2021) via rustup with rustfmt and Clippy, a C compiler for bundled
SQLite, just, Vale, and Python with venv support. CI uses Python 3.12. Use `just --list` for
recipes. Keep `Cargo.lock` in sync with intentional dependency changes through Cargo.

- **Fast checks.** Run `cargo fmt --all -- --check` and `cargo check --locked`. Target a change
  with `cargo test --locked --test addon_parity`, `--test state_smoke` or `--test paths`.
  For an offline startup check, run `cargo run --locked -- --mode=smoke`.
- **Full checks.** Run `just lint`, `just test`, `just vale-lint` and `just site`.
  The `docs` workflow in `.github/workflows/pages.yml` uses the same formatting check,
  `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`.
  Build a native release with `just build`. For local ARM64 Entware packages, `just build-opkg`
  requires cross and Docker.
- **Docs.** Follow Google developer documentation style. Check Vale warnings as well as
  errors. Update `README.md` and `site/content` for user-facing changes. For flag changes,
  run `cargo run --quiet --locked -- --help > site/data/help.txt` and commit changed help.
  `just site` also rewrites the help, builds the site, and checks links. Inspect the diff.
- **Schema changes.** Run `python3 scripts/addon-schema.py ../plugin.video.themoviedb.helper`
  with the matching add-on checkout. Verify seed rows and align `SCHEMA_VERSION` in
  `src/cache/mod.rs` with `schema/ItemDetails.sql`. Load the SQL with `sqlite3` into a fresh
  file, replace `tests/fixtures/ItemDetails-empty.db` with that file and run `cargo test --locked --test addon_parity`
  and `cargo test --locked --lib upgrade::tests`. Compare matching items in disposable cache copies with
  `python3 scripts/compare-with-addon.py <ours.db> <addon.db> <item-id>`.
- **Integration.** Get authorization before testing crawl changes on Kodi or against TMDB.
  `just test-live` runs ignored tests with `TMDB_API_KEY`. The binary uses `WARMUP_TMDB_API_KEY`.
  For `pg-refresh`, use a disposable database with `api_cache` and `WARMUP_PG_DSN`.
  `--dry-run` still queries PostgreSQL but skips API requests and updates in that mode.
- **Publication.** CI cross-compiles the ARM64 musl binary with `cargo-zigbuild`, runs smoke
  mode under QEMU, builds the opkg feed, and validates Worker assets. The workflow publishes
  the site and feed to Cloudflare from main and compares live files. Preserve this behavior
  and GitHub Pages settings. Raise the version in `Cargo.toml` when shipping an opkg upgrade.

## Code Review Rules

Report the triggering input, affected path, impact, and missing regression test. Prioritize
data loss, credential exposure and changes that make Kodi or TMDBHelper miss valid cache rows.

- Check add-on IDs, language, full data level, nullable external IDs, expiry, and deletion
  leases. Test ongoing shows and their episodes before the longer refresh interval. Flag
  mismatched schema versions that could cause the add-on to drop tables. Only allow in-place
  version bumps via `UPGRADABLE_VERSIONS` for unchanged schemas. Check `src/upgrade.rs` for
  source aliases, existing targets and interruption before publishing the new file.
- Trace a failed batch, restart, and concurrent Kodi access. Flag queue progress before commit,
  lost claims, partial item writes, broken child traversal, or transactions held across HTTP
  calls. Check bounded concurrency and free-space safeguards. Preserve rate-limit backoff
  and keep temporary server errors distinct from missing items and invalid keys.
- Treat URLs registered in `Textures13.db` as cached even when the file is missing. Check Kodi
  hash and size variants, path containment, temporary file cleanup, and atomic image writes.
- For `pg-refresh`, check host and key selection, stale cutoffs, and pagination past skipped
  rows. Flag failed or empty responses replacing valid bodies or advancing `fetched_at`.
- Flag broken help snapshots, lost appliance path overrides, package updates that overwrite
  settings, and changes that weaken self-hosted runner restrictions or expose publication
  credentials to PRs. Check site contrast and navigation in both Oxide themes.

## Development Workflow and Definition of Done

Apply the Appz4Fun lifecycle to every repository change, including docs, dependencies, fixes,
features, refactors, and performance work. Respect explicit narrower scope such as local-only,
review-only, no merge, or no deployment. Within authorization own delivery end to end. Decide
routine matters independently and continue through waits, corrections, and verification.

1. **Claim before implementation.** For security reports follow `SECURITY.md` privately.
   For public work, search GitHub issues, existing work, branches, and PRs.
   Coordinate with the current owner and avoid duplication. Reuse an appropriate issue or create
   one with a meaningful title, problem, expected behavior, acceptance criteria, and reproduction
   steps for bugs where applicable. Comment that you are working on it. Claim only the current
   queue item and reference it throughout delivery.
2. **Start current.** Inspect `git status`, preserve all unrelated and uncommitted work, fetch
   origin and create a dedicated branch following repository naming conventions from the latest
   `origin/main`. Isolate concurrent or unrelated work in a separate worktree. Never interfere
   with another contributor's branch or push development changes directly to main.
3. **Plan and implement.** Check acceptance criteria against the implementation, tests, downstream
   dependencies, and compatibility risks. For complex work plan implementation and validation first.
   Fix the root cause. Follow existing architecture and conventions with straightforward, maintainable
   production code. Avoid unrelated refactors and unnecessary dependencies. Preserve compatibility
   unless a break is explicitly authorized. Handle edge cases and failures, preserve observability,
   privacy, security and data integrity, update affected docs and examples, and remove debug code.
4. **Validate locally.** Run applicable formatting, lint, static and type checks, builds, unit,
   integration, end-to-end, regression, coverage, platform, and performance checks for the
   affected component. Add or update tests. For bugs reproduce and show the regression test failing
   before the fix where practical, then passing. Test features with normal, invalid, boundary, and
   failure inputs and existing integrations. For performance compare baseline and candidate with
   equivalent hardware and inputs, measure improvement, and check correctness and resource use.
   Investigate unexpected failures, distinguish pre-existing problems, fix regressions, and rerun
   affected checks. Report skipped, unavailable, and failed checks accurately.
5. **Self-review before committing.** Read the entire diff against acceptance criteria. Check for
   unintended behavior, unrelated files, sensitive data, generated artifacts, and missing tests or
   documentation. Run `git diff --check` and correct issues. Stage only task changes.
6. **Commit and publish.** Use descriptive messages following repository conventions.
   Push the branch to GitHub and verify the expected remote commits and head. Never overwrite
   anyone else's work.
7. **Open a focused PR to main.** Fill out the PR template. Use a descriptive title and link the issue. Explain the problem,
   implementation, architectural decisions, validation, compatibility, and remaining risks. Include
   measurements for performance work and screenshots or demos for visual changes.
8. **Obtain independent review.** Request Codex review on the published head unless automatic or
   existing review already covers it or is running. Avoid duplicate requests. Run review and CI
   concurrently when practical. Wait for completed review and verify the exact SHA. Self-review,
   timeouts, and silence never count. Only if Codex is demonstrably unavailable, malfunctioning, or
   out of tokens, use an independent clean-room reviewer in a fresh context. Give them the original
   issue and criteria. Have them read applicable instructions, inspect the full changes, surrounding
   code and tests, independently assess correctness and regressions, and report actionable findings
   without prior conclusions. Record the fallback reason and results in the PR.
9. **Address every human and automated comment.** Investigate each. Fix valid findings, add
   regression coverage where applicable, revalidate, commit and push, then reply directly explaining
   the fix. Verify disputed behavior and reply with supporting evidence. Resolve each thread only
   after addressing it. Acknowledge general comments even when GitHub offers no resolution control.
   After each push verify the remote head, obtain fresh independent review and repeat until the
   latest revision is reviewed, all findings addressed, all comments answered, and all threads resolved.
10. **Require green CI/CD.** Monitor every applicable check to successful completion. Read actual
    failure logs, investigate flakiness instead of blind retries, fix causes, revalidate, and push
    corrections through review. Resume after monitoring timeouts. Never weaken tests, skip required
    checks, or bypass protections or approvals.
11. **Recheck immediately before merge.** Fetch origin, verify the branch includes latest main
    and check for conflicts. If main moved, update the branch, resolve conflicts carefully, rerun
    affected local checks and repeat publication, independent review, and CI. Repeat if another PR
    lands first. Confirm the current head is the reviewed and validated SHA, all feedback is handled,
    checks are green, required approvals and protections are satisfied and the PR is mergeable.
12. **Squash through GitHub.** Use server-side Squash and merge into main via GitHub UI, API, or `gh`
    with a meaningful title and description. Never squash locally, push a local merge to main or
    use administrative overrides. Confirm GitHub reports the PR merged.
13. **Verify delivery.** Record the squash SHA, fetch remote main and verify the commit, GitHub
    signature, and expected content there. Monitor applicable post-merge workflows through success.
    Investigate and address failures through this workflow. Do not initiate extra deployments
    outside scope or claim deployment without verifying it.
14. **Close the issue.** Even after automatic closure, comment on the original issue with the
    change, cause where relevant, how it works, validation results, behavior or performance impact,
    PR link, squash SHA and follow-ups. Close it after verification and confirm closed status.

### Definition of Done

Check every applicable item before declaring delivery complete.

- [ ] Issue identified and claimed by comment. Dedicated branch started from current main.
- [ ] Implementation and acceptance criteria complete. Tests and docs updated as needed.
- [ ] Local validation passed and entire diff self-reviewed. Commits pushed and PR linked.
- [ ] Latest head independently reviewed. Findings addressed, comments answered, and threads resolved.
- [ ] Latest main included, CI/CD green, protections, and required approvals satisfied.
- [ ] GitHub squash merged, SHA and changes verified on remote main and post-merge checks passed.
- [ ] Completion posted and issue confirmed closed.
- [ ] Final report delivered with issue and PR URLs, changes, tests and results, independent review
      outcome, findings and resolutions, CI/CD status, squash SHA, merge verification, issue status
      and remaining limitations or follow-ups.

If genuinely blocked, report completed work, the blocker, attempts, remaining work, and required
intervention. Keep ownership through routine waits and never report incomplete work as done.

<!-- oxide:start -->
## Design system (Oxide)

This project is part of [Appz4Fun](https://github.com/Appz4Fun) and follows its shared design system,
**[Oxide](https://appz4fun.xbmc4lyfe.com/design-system.html)**. Every docs site, README, web UI, picture and diagram here uses it.
This section is generated by `tools/agents_section.py` in
[Appz4Fun/appz4fun.github.io](https://github.com/Appz4Fun/appz4fun.github.io), so change it there, not here.

- **Identity:** product id `warmup-rs`, metal **Brass**. The accent is `#81590a` in the light theme
  and `#e2b85f` in the dark theme. Use it only for links, the primary action and this product's mark.
- **Base palette:** paper `#f7f4ef` / `#12100e`, surface `#ffffff` / `#1b1714`, ink `#1c1916` / `#f1eae2`,
  muted `#5c534b` / `#b3a79b`, lines `#e4dcd2` / `#352e28` (light / dark).
- **State colors mean the same in every product:** patina `#1d6f60` / `#6cc9b4` healthy or done, steel
  `#3d5a73` / `#9ab8d1` note or reference, amber `#8a5a00` / `#e3b45a` needs attention, ember `#b02a1f` /
  `#f2867a` failure or danger. Don't use the product accent for state, and don't add other accent colors.
- **Contrast:** every text color must pass WCAG AA (4.5:1) on its background in both light and dark themes.
- **Web pages and docs sites:** link `https://appz4fun.xbmc4lyfe.com/oxide/oxide.css` and set `data-product="warmup-rs"` on `<html>`.
  Use `var(--accent)`, `var(--accent-soft)` and the semantic tokens instead of hard-coded hex values. On MkDocs
  Material or VitePress, set the theme's primary/brand color to the accent pair above instead of a stock palette.
- **Type and shape:** the system font stack for text and `ui-monospace` for labels, eyebrows, tags and code.
  Radius 10 px for panels and 6 px for controls, 1 px borders, and shadows only on hover or floating panels.
- **Mark:** the hexagon glyph at `https://appz4fun.xbmc4lyfe.com/assets/glyphs/warmup-rs.svg` (`warmup-rs-dark.svg` on dark backgrounds).
  Use it as the favicon and masthead logo. Don't redraw it or invent a new logo.
- **README:** the product card is `https://appz4fun.xbmc4lyfe.com/assets/cards/warmup-rs-light.svg` and `-dark.svg` (small). Embed it with
  `<picture>` and `width="49%"` as shown in the design-system docs. Color shields with the light accent,
  for example `https://img.shields.io/badge/docs-site-81590a`.
- **Diagrams:** Mermaid `classDef`s and charts use the accent for the main path, the state colors for outcomes
  and muted ink for everything else.
- **Writing:** plain and functional, using GitHub alert syntax (`> [!NOTE]`, `> [!WARNING]`) for callouts.
- **Changing the name, tagline, metal or card:** edit `oxide/products.json` in Appz4Fun/appz4fun.github.io and
  run `python3 tools/build.py`. It regenerates the cards, CSS and org READMEs, and fails on AA contrast.
<!-- oxide:end -->
