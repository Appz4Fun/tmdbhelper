//! Refreshes a Postgres API cache: finds the rows older than a cutoff, fetches
//! each one again from TMDB or fanart.tv, and writes the new body back.
//!
//! The table is `api_cache`, the one a caching proxy in front of TMDB and
//! fanart.tv serves from. Its key is `host + path + sorted query`, with the API
//! keys left out, so the key holds everything a request needs except the keys.

use anyhow::{Context, Result};
use reqwest::{Client, StatusCode};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio_postgres::NoTls;
use tracing::{info, warn};

const TMDB_HOST: &str = "api.themoviedb.org";
const FANART_HOST: &str = "webservice.fanart.tv";
const PAGE_SIZE: i64 = 1000;
const RETRIES: u32 = 3;

pub struct Options {
    pub dsn: String,
    pub stale_days: u32,
    /// Also take rows that will pass the cutoff within this many hours.
    pub lead_hours: u32,
    pub tmdb_api_key: Option<String>,
    pub fanart_api_key: Option<String>,
    pub fanart_client_key: Option<String>,
    pub concurrency: usize,
    /// Count the stale rows and stop, without calling TMDB or fanart.tv.
    pub dry_run: bool,
}

/// What one refresh did, for the progress line.
#[derive(Default)]
struct Counts {
    refreshed: AtomicU64,
    gone: AtomicU64,
    failed: AtomicU64,
    skipped: AtomicU64,
}

/// Turns a cache key back into the URL to fetch, adding the API keys. Returns
/// `None` for a host this mode doesn't refresh, or one it has no key for.
pub fn request_url(
    key: &str,
    tmdb_key: Option<&str>,
    fanart_key: Option<&str>,
    fanart_client_key: Option<&str>,
) -> Option<String> {
    let host = key.split(['/', '?']).next()?;
    let sep = if key.contains('?') { '&' } else { '?' };
    match host {
        TMDB_HOST => Some(format!("https://{key}{sep}api_key={}", tmdb_key?)),
        FANART_HOST => {
            let mut url = format!("https://{key}{sep}api_key={}", fanart_key?);
            if let Some(client_key) = fanart_client_key {
                url.push_str("&client_key=");
                url.push_str(client_key);
            }
            Some(url)
        }
        _ => None,
    }
}

/// How old a row must be to be fetched again: the stale age minus the lead time, so a
/// row is renewed shortly before it would be served as stale.
pub fn cutoff_seconds(stale_days: u32, lead_hours: u32) -> f64 {
    (f64::from(stale_days) * 24.0 - f64::from(lead_hours)).max(0.0) * 3600.0
}

enum Fetched {
    Body(Vec<u8>, String),
    Gone,
    Failed(String),
}

async fn fetch(client: &Client, url: &str) -> Result<Fetched> {
    let mut last = String::new();
    for attempt in 0..RETRIES {
        let backoff = Duration::from_millis(500 * (1 << attempt));
        let resp = match client.get(url).send().await {
            Ok(r) => r,
            Err(e) => {
                // The URL holds the API keys, so it must never reach a log.
                last = crate::http::error_chain(&e.without_url());
                tokio::time::sleep(backoff).await;
                continue;
            }
        };
        let status = resp.status();
        if status.is_success() {
            let content_type = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/json")
                .to_owned();
            return match resp.bytes().await {
                Ok(body) => Ok(Fetched::Body(body.to_vec(), content_type)),
                Err(e) => Ok(Fetched::Failed(e.without_url().to_string())),
            };
        }
        match status {
            StatusCode::UNAUTHORIZED => anyhow::bail!("the API key was rejected (401)"),
            StatusCode::NOT_FOUND => return Ok(Fetched::Gone),
            StatusCode::TOO_MANY_REQUESTS => {
                let wait = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .map_or(backoff, |s| Duration::from_secs(s).max(backoff));
                last = status.to_string();
                tokio::time::sleep(wait).await;
            }
            s if s.is_server_error() => {
                last = s.to_string();
                tokio::time::sleep(backoff).await;
            }
            s => return Ok(Fetched::Failed(s.to_string())),
        }
    }
    Ok(Fetched::Failed(last))
}

pub async fn run(options: Options) -> Result<()> {
    let (pg, connection) = tokio_postgres::connect(&options.dsn, NoTls)
        .await
        .context("connect to Postgres")?;
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            warn!("Postgres connection ended: {e}");
        }
    });
    let pg = Arc::new(pg);

    let cutoff_secs = cutoff_seconds(options.stale_days, options.lead_hours);
    let days = cutoff_secs / 86400.0;
    let total: i64 = pg
        .query_one(
            "select count(*) from api_cache where fetched_at < now() - make_interval(secs => $1::double precision)",
            &[&cutoff_secs],
        )
        .await
        .context("count stale rows")?
        .get(0);
    info!("{total} rows are older than {days:.2} days");
    if options.dry_run {
        for row in pg
            .query(
                "select host, count(*) from api_cache where fetched_at < now() - make_interval(secs => $1::double precision) group by 1 order by 2 desc",
                &[&cutoff_secs],
            )
            .await?
        {
            let host: String = row.get(0);
            let n: i64 = row.get(1);
            info!("  {host}: {n}");
        }
        return Ok(());
    }

    let client = crate::http::client("refresh")?;
    let sem = Arc::new(Semaphore::new(options.concurrency));
    let counts = Arc::new(Counts::default());
    let upsert = pg
        .prepare(
            "update api_cache set body = $2, content_type = $3, fetched_at = now() where key = $1",
        )
        .await?;
    let upsert = Arc::new(upsert);
    let start = std::time::Instant::now();
    let mut last_key = String::new();
    let mut tasks: JoinSet<Result<()>> = JoinSet::new();
    let tmdb = options.tmdb_api_key.clone();
    let fanart = options.fanart_api_key.clone();
    let fanart_client = options.fanart_client_key.clone();

    loop {
        // Walks the primary key, so rows that stay stale (a 404, a failure) are visited once.
        let rows = pg
            .query(
                "select key from api_cache where key > $1 and fetched_at < now() - make_interval(secs => $2::double precision) order by key limit $3",
                &[&last_key, &cutoff_secs, &PAGE_SIZE],
            )
            .await
            .context("read stale rows")?;
        if rows.is_empty() {
            break;
        }
        for row in &rows {
            let key: String = row.get(0);
            last_key.clone_from(&key);
            let Some(url) = request_url(
                &key,
                tmdb.as_deref(),
                fanart.as_deref(),
                fanart_client.as_deref(),
            ) else {
                counts.skipped.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let permit = sem.clone().acquire_owned().await?;
            let (client, pg, upsert, counts) =
                (client.clone(), pg.clone(), upsert.clone(), counts.clone());
            tasks.spawn(async move {
                let _permit = permit;
                match fetch(&client, &url).await? {
                    Fetched::Body(body, content_type) if !body.is_empty() => {
                        pg.execute(&*upsert, &[&key, &body, &content_type]).await?;
                        counts.refreshed.fetch_add(1, Ordering::Relaxed);
                    }
                    Fetched::Body(..) => {
                        counts.failed.fetch_add(1, Ordering::Relaxed);
                    }
                    Fetched::Gone => {
                        counts.gone.fetch_add(1, Ordering::Relaxed);
                    }
                    Fetched::Failed(why) => {
                        warn!("refresh of {key} failed: {why}");
                        counts.failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Ok(())
            });
            // A fatal error, such as a rejected key, stops the run instead of queueing more work.
            while let Some(done) = tasks.try_join_next() {
                done??;
            }
            while tasks.len() > options.concurrency * 4 {
                if let Some(done) = tasks.join_next().await {
                    done??;
                }
            }
        }
        let done = counts.refreshed.load(Ordering::Relaxed)
            + counts.gone.load(Ordering::Relaxed)
            + counts.failed.load(Ordering::Relaxed);
        info!(
            "refreshed={} gone={} failed={} skipped={} rate={:.1}/s of {total}",
            counts.refreshed.load(Ordering::Relaxed),
            counts.gone.load(Ordering::Relaxed),
            counts.failed.load(Ordering::Relaxed),
            counts.skipped.load(Ordering::Relaxed),
            done as f64 / start.elapsed().as_secs_f64().max(1.0)
        );
    }
    while let Some(done) = tasks.join_next().await {
        done??;
    }
    info!(
        "done: refreshed={} gone={} failed={} skipped={} in {:.0}s",
        counts.refreshed.load(Ordering::Relaxed),
        counts.gone.load(Ordering::Relaxed),
        counts.failed.load(Ordering::Relaxed),
        counts.skipped.load(Ordering::Relaxed),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lead_time_moves_the_cutoff_earlier() {
        assert_eq!(cutoff_seconds(7, 0), 7.0 * 86400.0);
        assert_eq!(cutoff_seconds(7, 24), 6.0 * 86400.0);
        assert_eq!(cutoff_seconds(0, 24), 0.0);
    }

    #[test]
    fn tmdb_key_gets_the_api_key_appended() {
        let url = request_url(
            "api.themoviedb.org/3/movie/155?language=en-US",
            Some("K"),
            None,
            None,
        );
        assert_eq!(
            url.as_deref(),
            Some("https://api.themoviedb.org/3/movie/155?language=en-US&api_key=K")
        );
    }

    #[test]
    fn a_key_without_a_query_starts_one() {
        let url = request_url("api.themoviedb.org/3/configuration", Some("K"), None, None);
        assert_eq!(
            url.as_deref(),
            Some("https://api.themoviedb.org/3/configuration?api_key=K")
        );
    }

    #[test]
    fn fanart_gets_both_keys_and_needs_its_own() {
        let key = "webservice.fanart.tv/v3/movies/603";
        assert_eq!(
            request_url(key, None, Some("A"), Some("C")).as_deref(),
            Some("https://webservice.fanart.tv/v3/movies/603?api_key=A&client_key=C")
        );
        assert_eq!(request_url(key, Some("T"), None, None), None);
    }

    #[test]
    fn other_hosts_and_missing_keys_are_skipped() {
        assert_eq!(
            request_url("example.com/x", Some("K"), Some("K"), None),
            None
        );
        assert_eq!(
            request_url("api.themoviedb.org/3/movie/1", None, None, None),
            None
        );
    }
}
