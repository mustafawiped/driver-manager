//! Development tool: sends Catalog searches in order with the app's own HTTP client and says
//! what each page holds, to compare what the app receives with what a browser receives.
//!
//! ```text
//! cargo run -p driver-manager --example catalog_probe -- "<query>" ["<query>" ...]
//! ```
//!
//! Metadata requests to `www.catalog.update.microsoft.com`; nothing else.

use dm_net::Request;
use dm_sources::fragile::ms_catalog::MsCatalogSource;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Every argument is a query, sent in order on one client (as a search does).
    let queries: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let client = MsCatalogSource::client(dm_sources::allowlist(), 1)?;
    let start = std::time::Instant::now();
    for (i, query) in queries.iter().enumerate() {
        // `details:<update id>` reads a details page instead of searching.
        let url = match query.strip_prefix("details:") {
            Some(id) => url::Url::parse_with_params(
                "https://www.catalog.update.microsoft.com/ScopedViewInline.aspx",
                &[("updateid", id)],
            )?,
            None => url::Url::parse_with_params(
                "https://www.catalog.update.microsoft.com/Search.aspx",
                &[("q", query.as_str())],
            )?,
        };
        let response = runtime.block_on(client.send(Request::get(url).accept("text/html")))?;
        let body = String::from_utf8_lossy(response.body());
        let parsed = dm_sources::fragile::ms_catalog::parse::parse_search(&body).ok();
        let total = parsed
            .as_ref()
            .and_then(|p| p.count.as_ref())
            .map(|c| c.total.to_string())
            .unwrap_or_default();
        // The first rows' last-updated dates, to see how the Catalog orders a list.
        let dates: Vec<String> = parsed
            .iter()
            .flat_map(|p| p.rows.iter().take(3))
            .map(|r| format!("{:?}", r.last_updated))
            .collect();
        let kind = if body.contains("ctl00_catalogBody_updateMatches") {
            "results"
        } else if body.contains("ctl00_catalogBody_noResultText") {
            "no results"
        } else {
            "HEADER ONLY"
        };
        println!(
            "{:>6.1}s {i}: {query} -> {} {} bytes, {kind} {total} {}",
            start.elapsed().as_secs_f64(),
            response.status(),
            body.len(),
            dates.join(" ")
        );
    }
    Ok(())
}
