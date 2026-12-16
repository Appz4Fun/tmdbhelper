# Security policy

## Report a vulnerability

Don't open a public issue for a security problem. Instead, report it privately:

1. Use [GitHub's private vulnerability reporting](https://github.com/Appz4Fun/tmdbhelper/security/advisories/new).
2. Include the warmup-rs version or commit, the platform, the steps to reproduce,
   and what an attacker could do.

The maintainer replies within 72 hours and works to release a fix promptly.

## Supported versions

| Version | Supported |
|---------|-----------|
| The head of `main` and the opkg package built from it | Yes |
| Older builds | No |

## Scope

warmup-rs runs on your own computer or Kodi box. It talks only to TMDB, to
fanart.tv when you use fanart mode, and to the Postgres database that you name
in `pg-refresh` mode. Security concerns include:

- Handling of the TMDB and fanart.tv API keys and the Postgres connection
  string, including whether they can reach a log, an error message, or a URL
  that gets logged
- Paths built from TMDB data, such as image file names under the thumbnails
  folder
- SQL that warmup-rs writes to `ItemDetails.db`, `Textures13.db`, `state.db`,
  and the Postgres `api_cache` table
- The systemd unit, the Entware init scripts, and the opkg package, which can
  hold an API key on disk

The SSD TRIM helpers, `ssd-trim.sh` and `ssd-trim.py`, write to a block device
by design. Report a bug in them, but running them against the wrong device isn't
a vulnerability.
