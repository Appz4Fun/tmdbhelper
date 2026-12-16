# Contributing

The full guide, including the schema-change steps, the release flow, and how the
docs site builds, is on the docs site's
[Contributing](https://appz4fun.github.io/tmdbhelper/contributing.html) page.
The rules for code changes, including the design system, are in
[AGENTS.md](AGENTS.md).

## Before you start

- For a substantial change, open an issue first so the scope is clear.
- Keep each change focused. Send refactors separately from behavior changes.
- Report security problems privately, as [SECURITY.md](SECURITY.md) describes,
  not in a public issue.

## Local workflow

1. Create a topic branch from `main`.
2. Install the stable Rust toolchain with [rustup](https://rustup.rs),
   [just](https://github.com/casey/just), and [Vale](https://vale.sh).
3. Run the checks that CI runs:

   ```bash
   just test
   just lint
   just vale-lint
   just site
   ```

4. If you change a flag or its help text, run
   `cargo run -- --help > site/data/help.txt` and commit the result. CI fails
   when that file is out of date.
5. When user-facing behavior changes, update `README.md` and the matching pages
   in `site/content`. To ship the change to installed opkg packages, raise
   `version` in `Cargo.toml`.

## Prose

All hand-written text follows the
[Google developer documentation style guide](https://developers.google.com/style),
and Vale checks it with the Google package. Add project words, such as product
names, to `.vale/styles/config/vocabularies/WarmupRs/accept.txt`.

## Pull requests

- Fill out the pull request template.
- Describe the user-visible change and any new flag, variable, or default.
- Link the related issue, if there's one.
- Keep API keys, database connection strings, and personal server addresses out
  of commits, screenshots, and logs.

By contributing, you agree to license your work under the project's
[license](LICENSE), GPLv3 or later, and to follow the
[code of conduct](CODE_OF_CONDUCT.md).
