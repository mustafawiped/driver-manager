//! FRAGILE: parsers for the three Catalog pages the adapter reads (ARCHITECTURE.md 9.2,
//! all [de facto]; shapes verified on the saved responses in
//! `tests/fixtures/catalog/`). Everything is found by element ID; a page that does not
//! have the expected shape fails with [`ParseError::Format`], never with a guess.

use dm_core::{
    error::SourceError,
    version::{DriverDate, DriverVersion},
};
use serde::{Deserialize, Serialize};

use super::html::{Doc, Span, collapse_ws, decode_entities, soften_ws, text_of};

/// The largest page a parser accepts. The saved pages are 40 to 145 KB.
pub const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

/// A search answers at most this many results ("1 - 25 of 1000") [verified locally].
pub const RESULT_CAP: u32 = 1000;

/// More rows than this on one search page is not the page the parser knows (25 per page).
const MAX_ROWS_PER_PAGE: usize = 100;

/// More hardware IDs than this on one details page is treated as a changed format.
const MAX_HARDWARE_IDS: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The Catalog's own error page (`8DDD0010` and similar): an incident, not an answer.
    /// The search counts as unknown for the device, never as "no driver" (D22).
    #[error("the Catalog answered with its error page")]
    Incident,
    #[error("{context}: {detail}")]
    Format {
        context: &'static str,
        detail: String,
    },
}

impl ParseError {
    fn format(context: &'static str, detail: impl Into<String>) -> Self {
        Self::Format {
            context,
            detail: detail.into(),
        }
    }
}

impl From<ParseError> for SourceError {
    fn from(e: ParseError) -> Self {
        match e {
            ParseError::Incident => SourceError::Unavailable(
                "the Microsoft Update Catalog showed its error page".into(),
            ),
            ParseError::Format { context, detail } => {
                SourceError::FormatChanged { context, detail }
            }
        }
    }
}

/// "1 - 25 of 1000 (page 1 of 40)".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultCount {
    pub first: u32,
    pub last: u32,
    pub total: u32,
    pub page: u32,
    pub pages: u32,
}

/// One result row of `Search.aspx`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRow {
    /// The update ID, lowercase.
    pub update_id: String,
    pub title: String,
    /// The Products cell split into products (D22).
    pub products: Vec<String>,
    pub classification: String,
    /// "Last Updated" (the publication date, not the driver date).
    pub last_updated: Option<DriverDate>,
    /// "Version"; `None` for "n/a".
    pub version: Option<DriverVersion>,
    /// `_originalSize`, in bytes.
    pub size_bytes: u64,
}

/// One page of `Search.aspx`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    /// `None` when the page says "We did not find any results".
    pub count: Option<ResultCount>,
    pub rows: Vec<SearchRow>,
}

impl SearchPage {
    /// The list reached the 1000-row cap: rows are missing and it must not be paged (D22).
    pub fn is_capped(&self) -> bool {
        self.count.is_some_and(|c| c.total >= RESULT_CAP)
    }

    /// The page holds fewer or more rows than its own count says: an incident page (D22:
    /// "unknown", never "no driver").
    pub fn is_short(&self) -> bool {
        self.count.is_some_and(|c| {
            let expected = c.last.saturating_sub(c.first) + 1;
            u32::try_from(self.rows.len()) != Ok(expected)
        })
    }

    pub fn total(&self) -> u32 {
        self.count.map_or(0, |c| c.total)
    }

    pub fn pages(&self) -> u32 {
        self.count.map_or(1, |c| c.pages.max(1))
    }
}

/// `ScopedViewInline.aspx?updateid=<guid>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDetails {
    pub update_id: String,
    pub title: String,
    /// "Last Modified".
    pub last_modified: Option<DriverDate>,
    pub description: Option<String>,
    pub architectures: Vec<String>,
    pub classification: Option<String>,
    pub products: Vec<String>,
    pub languages: Vec<String>,
    pub company: Option<String>,
    pub manufacturer: Option<String>,
    pub driver_class: Option<String>,
    pub driver_model: Option<String>,
    pub provider: Option<String>,
    pub version: Option<DriverVersion>,
    /// "Version Date": the INF `DriverVer` date.
    pub version_date: Option<DriverDate>,
    /// "Supported Hardware IDs", as published (lowercase on the saved pages).
    pub hardware_ids: Vec<String>,
}

/// One file of a `DownloadDialog.aspx` answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadFile {
    pub url: String,
    pub file_name: Option<String>,
    /// `digest`: base64 SHA-1.
    pub sha1_base64: Option<String>,
    /// `sha256`: base64 SHA-256.
    pub sha256_base64: Option<String>,
}

fn check_size(html: &str, context: &'static str) -> Result<(), ParseError> {
    if html.len() > MAX_PAGE_BYTES {
        return Err(ParseError::format(
            context,
            format!("page of {} bytes exceeds the parser cap", html.len()),
        ));
    }
    Ok(())
}

fn is_error_page(doc: &Doc<'_>) -> bool {
    doc.by_id("errorPageDisplayedError").is_some() || doc.raw().contains("8DDD0010")
}

/// A lowercase GUID (`8-4-4-4-12` hex digits), or `None`.
pub fn normalize_guid(s: &str) -> Option<String> {
    let s = s.trim();
    let ok = s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        });
    ok.then(|| s.to_ascii_lowercase())
}

fn optional_text(s: String) -> Option<String> {
    let s = collapse_ws(&s);
    (!s.is_empty() && !s.eq_ignore_ascii_case("n/a")).then_some(s)
}

/// The Catalog writes dates as M/D/YYYY in the answers seen so far. Whether that changes
/// with the request's locale is [unverified]; anything else fails the parse.
fn parse_date(s: &str, context: &'static str) -> Result<Option<DriverDate>, ParseError> {
    let s = collapse_ws(s);
    if s.is_empty() || s.eq_ignore_ascii_case("n/a") {
        return Ok(None);
    }
    DriverDate::from_inf(&s)
        .map(Some)
        .map_err(|_| ParseError::format(context, format!("unexpected date `{s}`")))
}

/// A version, or `None` for "n/a" and for text that is not a four-part version.
fn parse_version(s: &str) -> Option<DriverVersion> {
    let s = collapse_ws(s);
    if s.is_empty() || s.eq_ignore_ascii_case("n/a") {
        return None;
    }
    s.parse().ok()
}

/// Splits a search row's Products cell into products (D22): whitespace characters become
/// spaces, then the cell is split on a comma followed by exactly one space (a comma inside
/// a product name is followed by two), and each product's spaces are collapsed.
pub fn split_products(cell: &str) -> Vec<String> {
    let soft = soften_ws(cell);
    let bytes = soft.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b','
            && bytes.get(i + 1) == Some(&b' ')
            && bytes.get(i + 2).is_some_and(|b| *b != b' ')
        {
            out.push(&soft[start..i]);
            start = i + 2;
            i += 2;
            continue;
        }
        i += 1;
    }
    out.push(&soft[start..]);
    out.into_iter()
        .map(collapse_ws)
        .filter(|p| !p.is_empty())
        .collect()
}

/// "1 - 25 of 1000 (page 1 of 40)".
fn parse_count(text: &str) -> Result<ResultCount, ParseError> {
    let bad = || ParseError::format("Catalog result count", format!("unexpected `{text}`"));
    let cleaned = collapse_ws(text).replace(['(', ')'], " ");
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    let number = |i: usize| -> Result<u32, ParseError> {
        tokens
            .get(i)
            .and_then(|t| t.replace(',', "").parse().ok())
            .ok_or_else(bad)
    };
    let word = |i: usize, w: &str| tokens.get(i).is_some_and(|t| t.eq_ignore_ascii_case(w));
    if tokens.len() != 9 || !word(1, "-") || !word(3, "of") || !word(5, "page") || !word(7, "of") {
        return Err(bad());
    }
    let count = ResultCount {
        first: number(0)?,
        last: number(2)?,
        total: number(4)?,
        page: number(6)?,
        pages: number(8)?,
    };
    if count.first == 0 || count.last < count.first || count.last > count.total || count.page == 0 {
        return Err(bad());
    }
    Ok(count)
}

/// Parses one `Search.aspx` page.
pub fn parse_search(html: &str) -> Result<SearchPage, ParseError> {
    const CONTEXT: &str = "Catalog search page";
    check_size(html, CONTEXT)?;
    let doc = Doc::new(html);
    if is_error_page(&doc) {
        return Err(ParseError::Incident);
    }
    let table = doc.by_id("ctl00_catalogBody_updateMatches");
    let no_results = doc.by_id("ctl00_catalogBody_noResultText");
    let table = match (table, no_results) {
        (None, Some(_)) => {
            return Ok(SearchPage {
                count: None,
                rows: Vec::new(),
            });
        }
        (Some(table), None) => table,
        (Some(_), Some(_)) => {
            return Err(ParseError::format(
                CONTEXT,
                "both a result table and a no-results text",
            ));
        }
        // The search header with the query and nothing under it. A query with braces
        // (`UEFI\RES_{GUID}`, `BTHENUM\{GUID}_...`) always gets it: the Catalog cannot
        // search for those, so nothing is found. Any other query gets it while the Catalog
        // limits searches (pace.rs): an incident, never "no results".
        (None, None) if let Some(query) = doc.by_id("ctl00_catalogBody_searchString") => {
            if doc.text(query).contains('{') {
                return Ok(SearchPage {
                    count: None,
                    rows: Vec::new(),
                });
            }
            return Err(ParseError::Incident);
        }
        (None, None) => {
            return Err(ParseError::format(
                CONTEXT,
                "neither the result table nor the no-results text",
            ));
        }
    };
    let count_span = doc
        .by_id("ctl00_catalogBody_searchDuration")
        .ok_or_else(|| ParseError::format(CONTEXT, "no result count"))?;
    let count = parse_count(&doc.text(count_span))?;
    let mut rows = Vec::new();
    for tr in doc.children(table, "tr") {
        let id = doc
            .attribute(tr, "id")
            .ok_or_else(|| ParseError::format(CONTEXT, "a result row without an id"))?;
        if id == "headerRow" {
            continue;
        }
        if rows.len() >= MAX_ROWS_PER_PAGE {
            return Err(ParseError::format(CONTEXT, "more rows than a page holds"));
        }
        rows.push(parse_row(&doc, tr, id)?);
    }
    Ok(SearchPage {
        count: Some(count),
        rows,
    })
}

fn parse_row(doc: &Doc<'_>, tr: Span, id: &str) -> Result<SearchRow, ParseError> {
    const CONTEXT: &str = "Catalog result row";
    let (guid, row) = id
        .rsplit_once("_R")
        .ok_or_else(|| ParseError::format(CONTEXT, format!("unexpected row id `{id}`")))?;
    let update_id = normalize_guid(guid)
        .filter(|_| !row.is_empty() && row.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| ParseError::format(CONTEXT, format!("unexpected row id `{id}`")))?;
    let cell = |c: u8| -> Result<String, ParseError> {
        let cell_id = format!("{guid}_C{c}_R{row}");
        doc.by_id_in(&cell_id, tr)
            .map(|span| doc.text(span))
            .ok_or_else(|| ParseError::format(CONTEXT, format!("row without cell C{c}")))
    };
    let title = collapse_ws(&cell(1)?);
    if title.is_empty() {
        return Err(ParseError::format(CONTEXT, "row without a title"));
    }
    let products = split_products(&cell(2)?);
    let classification = collapse_ws(&cell(3)?);
    let last_updated = parse_date(&cell(4)?, CONTEXT)?;
    let version = parse_version(&cell(5)?);
    let size_id = format!("{guid}_originalSize");
    let size_text = doc
        .by_id_in(&size_id, tr)
        .map(|span| collapse_ws(&doc.text(span)))
        .ok_or_else(|| ParseError::format(CONTEXT, "row without _originalSize"))?;
    let size_bytes = size_text
        .parse()
        .map_err(|_| ParseError::format(CONTEXT, format!("unexpected size `{size_text}`")))?;
    Ok(SearchRow {
        update_id,
        title,
        products,
        classification,
        last_updated,
        version,
        size_bytes,
    })
}

/// The items of a details list (`archDiv`, `productsDiv`, `languagesDiv`): the text after
/// the label span, one item per line, with lines holding only a comma between items.
fn details_list(doc: &Doc<'_>, id: &str, split_single_line: bool) -> Option<Vec<String>> {
    let span = doc.by_id(id)?;
    let inner = doc.inner(span);
    let after_label = match inner.find("</span>") {
        Some(end) => &inner[end + "</span>".len()..],
        None => inner,
    };
    let text = text_of(after_label);
    let mut items = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = collapse_ws(line);
        if line.is_empty() {
            continue;
        }
        if line == "," {
            if !current.is_empty() {
                items.push(current.join(" "));
                current.clear();
            }
            continue;
        }
        current.push(line);
    }
    if !current.is_empty() {
        items.push(current.join(" "));
    }
    if split_single_line && items.len() == 1 && items[0].contains(',') {
        items = items[0]
            .split(',')
            .map(collapse_ws)
            .filter(|s| !s.is_empty())
            .collect();
    }
    Some(items)
}

/// Parses one `ScopedViewInline.aspx` page. `expected_update_id`, when given, must equal
/// the page's own update ID.
pub fn parse_details(
    html: &str,
    expected_update_id: Option<&str>,
) -> Result<CatalogDetails, ParseError> {
    const CONTEXT: &str = "Catalog details page";
    check_size(html, CONTEXT)?;
    let doc = Doc::new(html);
    if is_error_page(&doc) {
        return Err(ParseError::Incident);
    }
    let text = |id: &str| doc.by_id(id).map(|span| doc.text(span));
    let required = |id: &'static str| {
        text(id).ok_or_else(|| ParseError::format(CONTEXT, format!("no `{id}`")))
    };
    let title = collapse_ws(&required("ScopedViewHandler_titleText")?);
    if title.is_empty() {
        return Err(ParseError::format(CONTEXT, "empty title"));
    }
    let update_id_text = collapse_ws(&required("ScopedViewHandler_UpdateID")?);
    let update_id = normalize_guid(&update_id_text).ok_or_else(|| {
        ParseError::format(CONTEXT, format!("unexpected update ID `{update_id_text}`"))
    })?;
    if let Some(expected) = expected_update_id
        && !expected.eq_ignore_ascii_case(&update_id)
    {
        return Err(ParseError::format(
            CONTEXT,
            "the page is for a different update ID",
        ));
    }
    let list = |id: &'static str, split: bool| {
        details_list(&doc, id, split)
            .ok_or_else(|| ParseError::format(CONTEXT, format!("no `{id}`")))
    };
    let architectures = list("archDiv", true)?;
    let products = list("productsDiv", false)?;
    let languages = list("languagesDiv", true)?;
    let classification = list("classificationDiv", false)?.into_iter().next();
    let hw_box = doc
        .by_id("driverhwIDs")
        .ok_or_else(|| ParseError::format(CONTEXT, "no `driverhwIDs`"))?;
    let hardware_ids: Vec<String> = doc
        .children(hw_box, "div")
        .into_iter()
        .map(|span| collapse_ws(&doc.text(span)))
        .filter(|s| !s.is_empty())
        .collect();
    if hardware_ids.len() > MAX_HARDWARE_IDS {
        return Err(ParseError::format(CONTEXT, "too many hardware IDs"));
    }
    let field = |id: &str| text(id).and_then(optional_text);
    Ok(CatalogDetails {
        update_id,
        title,
        last_modified: parse_date(&text("ScopedViewHandler_date").unwrap_or_default(), CONTEXT)?,
        description: field("ScopedViewHandler_desc"),
        architectures,
        classification,
        products,
        languages,
        company: field("ScopedViewHandler_company"),
        manufacturer: field("ScopedViewHandler_manufacturer"),
        driver_class: field("ScopedViewHandler_driverClass"),
        driver_model: field("ScopedViewHandler_driverModel"),
        provider: field("ScopedViewHandler_driverProvider"),
        version: text("ScopedViewHandler_version").and_then(|v| parse_version(&v)),
        version_date: parse_date(
            &text("ScopedViewHandler_versionDate").unwrap_or_default(),
            CONTEXT,
        )?,
        hardware_ids,
    })
}

/// One `downloadInformation[...]... = '...';` assignment.
struct Assignment<'a> {
    update: usize,
    file: Option<usize>,
    field: &'a str,
    value: String,
}

/// `[<digits>]` at the start of `s`: the number and the rest.
fn index(s: &str) -> Option<(usize, &str)> {
    let s = s.strip_prefix('[')?;
    let end = s.find(']')?;
    Some((s[..end].parse().ok()?, &s[end + 1..]))
}

fn parse_assignment(line: &str) -> Option<Assignment<'_>> {
    let rest = line.trim().strip_prefix("downloadInformation")?;
    let (update, rest) = index(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (file, rest) = match rest.strip_prefix("files") {
        Some(after) => {
            let (file, after) = index(after)?;
            (Some(file), after.strip_prefix('.')?)
        }
        None => (None, rest),
    };
    let eq = rest.find('=')?;
    let field = rest[..eq].trim();
    if field.is_empty() || !field.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let value = rest[eq + 1..].trim_start();
    let value = if let Some(quoted) = value.strip_prefix('\'') {
        let mut out = String::new();
        let mut chars = quoted.chars();
        loop {
            match chars.next()? {
                '\\' => out.push(chars.next()?),
                '\'' => break,
                c => out.push(c),
            }
        }
        out
    } else {
        value.trim_end_matches(';').trim().to_owned()
    };
    Some(Assignment {
        update,
        file,
        field,
        value,
    })
}

/// Parses a `DownloadDialog.aspx` answer for one update ID: the files of
/// `downloadInformation[0]`, whose `updateID` must equal `expected_update_id`.
pub fn parse_download(
    html: &str,
    expected_update_id: &str,
) -> Result<Vec<DownloadFile>, ParseError> {
    const CONTEXT: &str = "Catalog DownloadDialog.aspx answer";
    check_size(html, CONTEXT)?;
    if html.contains("8DDD0010") {
        return Err(ParseError::Incident);
    }
    let mut update_id: Option<String> = None;
    let mut files: Vec<DownloadFile> = Vec::new();
    let mut updates = 0usize;
    for line in html.lines() {
        let Some(a) = parse_assignment(line) else {
            continue;
        };
        updates = updates.max(a.update + 1);
        if a.update != 0 {
            continue;
        }
        match a.file {
            None => {
                if a.field == "updateID" {
                    update_id = Some(a.value);
                }
            }
            Some(j) => {
                if j > 64 {
                    return Err(ParseError::format(CONTEXT, "too many files"));
                }
                while files.len() <= j {
                    files.push(DownloadFile {
                        url: String::new(),
                        file_name: None,
                        sha1_base64: None,
                        sha256_base64: None,
                    });
                }
                let file = &mut files[j];
                let value = decode_entities(&a.value);
                let value = (!value.is_empty()).then_some(value);
                match a.field {
                    "url" => file.url = value.unwrap_or_default(),
                    "fileName" => file.file_name = value,
                    "digest" => file.sha1_base64 = value,
                    "sha256" => file.sha256_base64 = value,
                    _ => {}
                }
            }
        }
    }
    if updates != 1 {
        return Err(ParseError::format(
            CONTEXT,
            format!("expected one update, found {updates}"),
        ));
    }
    match update_id {
        Some(id) if id.eq_ignore_ascii_case(expected_update_id) => {}
        _ => {
            return Err(ParseError::format(
                CONTEXT,
                "the answer is for a different update ID",
            ));
        }
    }
    if files.is_empty() || files.iter().any(|f| f.url.is_empty()) {
        return Err(ParseError::format(CONTEXT, "a file without a URL"));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixture;

    /// The Catalog answers a query with braces with its search header and no results
    /// part; that is an empty answer, not a changed format.
    #[test]
    fn a_query_with_braces_finds_nothing_without_failing() {
        let html = fixture("search_braces_header_only.html");
        let page = parse_search(&html).unwrap();
        assert_eq!(page.count, None);
        assert!(page.rows.is_empty());
        // The same header-only page for a query without braces is an incident: the Catalog
        // answers it in full at another moment.
        let plain = html.replace(
            "UEFI\\RES_{82aa3baa-3c2f-48a4-a942-508b85d567fd}",
            "PCI\\VEN_10DE&amp;DEV_28A1",
        );
        assert_ne!(plain, html);
        assert_eq!(parse_search(&plain).unwrap_err(), ParseError::Incident);
        // A page with neither the header nor a results part is still a changed format.
        let err = parse_search("<html><body><p>Something else</p></body></html>").unwrap_err();
        assert!(matches!(err, ParseError::Format { .. }), "{err:?}");
    }

    #[test]
    fn products_split_on_comma_and_one_space_only() {
        let cell = "\r\n   Windows 11 Client,  version 25H2 and later,  Servicing Drivers, Windows 11 Client S,  version 25H2 and later,  Upgrade &amp; Servicing Drivers\r\n  ";
        let decoded = decode_entities(cell);
        assert_eq!(
            split_products(&decoded),
            [
                "Windows 11 Client, version 25H2 and later, Servicing Drivers",
                "Windows 11 Client S, version 25H2 and later, Upgrade & Servicing Drivers",
            ]
        );
        assert_eq!(
            split_products("Windows 7, Windows 8, Windows 8.1 and later drivers"),
            ["Windows 7", "Windows 8", "Windows 8.1 and later drivers"]
        );
        assert!(split_products("  ").is_empty());
    }

    #[test]
    fn result_counts() {
        assert_eq!(
            parse_count("1 - 25 of 1000 (page 1 of 40)").unwrap(),
            ResultCount {
                first: 1,
                last: 25,
                total: 1000,
                page: 1,
                pages: 40
            }
        );
        assert_eq!(
            parse_count(" 26 - 50 of 1,000 (page 2 of 40) ")
                .unwrap()
                .first,
            26
        );
        for bad in [
            "",
            "25 of 1000",
            "1 - 25 of x (page 1 of 40)",
            "5 - 1 of 9 (page 1 of 1)",
        ] {
            assert!(parse_count(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn guids() {
        assert_eq!(
            normalize_guid(" 55E4C288-1590-4fed-b4c1-248ebd64da45 ").as_deref(),
            Some("55e4c288-1590-4fed-b4c1-248ebd64da45")
        );
        for bad in [
            "",
            "55e4c288-1590-4fed-b4c1-248ebd64da4",
            "55e4c288x1590-4fed-b4c1-248ebd64da45",
            "{55e4c288-1590-4fed-b4c1-248ebd64da45}",
            "55e4c288-1590-4fed-b4c1-248ebd64da4g",
        ] {
            assert_eq!(normalize_guid(bad), None, "{bad}");
        }
    }

    #[test]
    fn download_assignments() {
        let a =
            parse_assignment("downloadInformation[0].files[2].url = 'https://x/a\\'b';").unwrap();
        assert_eq!((a.update, a.file, a.field), (0, Some(2), "url"));
        assert_eq!(a.value, "https://x/a'b");
        let a = parse_assignment("  downloadInformation[1].isHotFix =false;").unwrap();
        assert_eq!(
            (a.update, a.file, a.field, a.value.as_str()),
            (1, None, "isHotFix", "false")
        );
        assert!(parse_assignment("var downloadInformation = new Array();").is_none());
        assert!(parse_assignment("downloadInformation[0].files = new Array();").is_none());
    }
}
