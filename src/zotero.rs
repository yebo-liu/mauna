//! The Zotero running on this computer: find a cited work in the local
//! library and show it there.
//!
//! Zotero 7 and later answer on `127.0.0.1:23119` (the local API must be on:
//! Settings → Advanced → "Allow other applications on this computer to
//! communicate with Zotero"). Nothing leaves the computer.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::Value;

use crate::document::CitedItem;

const ADDRESS: &str = "127.0.0.1:23119";

/// `zotero://select/…` for a Zotero item URI as citations store it
/// (`http://zotero.org/users/local/abc/items/KEY`,
/// `http://zotero.org/users/123/items/KEY`,
/// `http://zotero.org/groups/456/items/KEY`).
pub fn select_url_from_uri(uri: &str) -> Option<String> {
    let rest = uri
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .strip_prefix("zotero.org/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let key = parts.last().filter(|k| !k.is_empty())?;
    match *parts.first()? {
        "groups" => Some(format!(
            "zotero://select/groups/{}/items/{key}",
            parts.get(1)?
        )),
        "users" => Some(format!("zotero://select/library/items/{key}")),
        _ => None,
    }
}

/// The local API path of the item a Zotero URI names: the user's library
/// is `users/0`, a group keeps its id.
fn item_path(uri: &str) -> Option<String> {
    let parts: Vec<&str> = uri.trim().trim_end_matches('/').split('/').collect();
    let key = encode(parts.last().filter(|k| !k.is_empty())?);
    match parts.iter().position(|p| *p == "groups") {
        Some(i) => Some(format!("/api/groups/{}/items/{key}", parts.get(i + 1)?)),
        None => Some(format!("/api/users/0/items/{key}")),
    }
}

/// Find `item` in the local library: its `zotero://select/…` URL, or
/// `Ok(None)` when the library has no such work. `Err` when Zotero does not
/// answer.
pub fn find(item: &CitedItem) -> Result<Option<String>, String> {
    if let (Some(key), None) = (&item.citekey, &item.zotero_uri) {
        let found = by_citekey(key)?.and_then(|i| i.zotero_uri);
        return Ok(found.as_deref().and_then(select_url_from_uri));
    }
    // A Zotero citation names its item; it is ours if the library has the key.
    if let Some(uri) = &item.zotero_uri {
        if let Some(path) = item_path(uri) {
            if let Ok((200, _)) = get(&path) {
                return Ok(select_url_from_uri(uri));
            }
        }
    }
    let query = match (&item.title, item.authors.first()) {
        (Some(t), _) => t.split_whitespace().take(10).collect::<Vec<_>>().join(" "),
        (None, Some(a)) => format!("{} {}", family(a), year_digits(item)),
        (None, None) => return Ok(None),
    };
    let path = format!(
        "/api/users/0/items/top?q={}&qmode=titleCreatorYear&limit=25",
        encode(query.trim())
    );
    let (status, body) = get(&path)?;
    if status != 200 {
        return Err(format!("Zotero answered {status}"));
    }
    let results: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(best_match(&results, item))
}

/// The `zotero://select/…` URL of the search result that is `item`: the
/// same DOI, else the same title (letters and digits compared).
pub fn best_match(results: &Value, item: &CitedItem) -> Option<String> {
    let list = results.as_array()?;
    let doi = item.doi.as_deref().map(norm_doi);
    let title = item.title.as_deref().map(norm);
    let found = list
        .iter()
        .find(|r| {
            let d = r["data"]["DOI"].as_str().map(norm_doi);
            doi.is_some() && d == doi
        })
        .or_else(|| {
            list.iter().find(|r| {
                let t = r["data"]["title"].as_str().map(norm);
                title.as_ref().is_some_and(|x| !x.is_empty()) && t == title
            })
        })
        .or_else(|| {
            // Titles that differ by a prefix or subtitle ("Geophysics:
            // Changing views…") when the year agrees too.
            let title = title.as_ref().filter(|t| t.chars().count() >= 20)?;
            let year = item.year.as_deref()?.trim();
            list.iter().find(|r| {
                let t = r["data"]["title"].as_str().map(norm).unwrap_or_default();
                let date = r["data"]["date"].as_str().unwrap_or_default();
                t.chars().count() >= 20
                    && (t.contains(title.as_str()) || title.contains(t.as_str()))
                    && date.contains(year)
            })
        })
        .or_else(|| {
            // Only a name and a year: the one result by that first author in
            // that year.
            if title.is_some() || doi.is_some() {
                return None;
            }
            let family = norm(family(item.authors.first()?));
            let year = year_digits(item);
            if family.is_empty() || year.is_empty() {
                return None;
            }
            let mut by = list.iter().filter(|r| {
                let first = r["data"]["creators"][0]["lastName"].as_str().map(norm);
                let date = r["data"]["date"].as_str().unwrap_or_default();
                first.as_deref() == Some(family.as_str()) && date.contains(&year)
            });
            let one = by.next()?;
            by.next().is_none().then_some(one)
        })?;
    let key = found["key"].as_str()?;
    let library = &found["library"];
    if library["type"].as_str() == Some("group") {
        let id = library["id"].as_u64()?;
        Some(format!("zotero://select/groups/{id}/items/{key}"))
    } else {
        Some(format!("zotero://select/library/items/{key}"))
    }
}

/// The family name in `Smith, J.`, `Smith et al.` or `Smith and Jones`.
fn family(author: &str) -> &str {
    let a = author.split(',').next().unwrap_or(author);
    let a = a.split(" et al").next().unwrap_or(a);
    a.split(" and ").next().unwrap_or(a).trim()
}

/// `2023` from `2023b`.
fn year_digits(item: &CitedItem) -> String {
    item.year
        .as_deref()
        .unwrap_or("")
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_lowercase())
        .to_string()
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn norm_doi(s: &str) -> String {
    let s = s.trim().to_lowercase();
    s.trim_start_matches("https://doi.org/")
        .trim_start_matches("http://dx.doi.org/")
        .trim_start_matches("doi:")
        .to_string()
}

/// Percent-encode for a query string.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The library key of `item` as Better BibTeX names it: `KEY` in the user's
/// library, `GROUP:KEY` in a group. `Ok(None)` when the library has no such
/// work.
pub fn item_key(item: &CitedItem) -> Result<Option<String>, String> {
    Ok(find(item)?.and_then(|url| key_from_select_url(&url)))
}

/// `zotero://select/library/items/KEY` → `KEY`;
/// `zotero://select/groups/7/items/KEY` → `7:KEY`.
fn key_from_select_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("zotero://select/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    let key = parts.last().filter(|k| !k.is_empty())?;
    match *parts.first()? {
        "groups" => Some(format!("{}:{key}", parts.get(1)?)),
        _ => Some(key.to_string()),
    }
}

/// The Better BibTeX JSON-RPC request for the citekeys of `keys`.
fn citekey_request(keys: &[String]) -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "method": "item.citationkey",
        "params": [keys],
        "id": 1,
    })
    .to_string()
}

/// The citekeys in a Better BibTeX answer, in the order of `keys` (missing
/// ones left out).
fn citekeys_from(body: &str, keys: &[String]) -> Result<Vec<String>, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Better BibTeX sent an odd answer")?;
    if let Some(e) = v.get("error") {
        let message = e.get("message").and_then(Value::as_str).unwrap_or("error");
        return Err(format!("Better BibTeX: {message}"));
    }
    let result = v.get("result").ok_or("Better BibTeX sent an odd answer")?;
    Ok(keys
        .iter()
        .filter_map(|k| result.get(k).and_then(Value::as_str))
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .collect())
}

/// The citekeys of library items (`KEY`, or `GROUP:KEY` for a group), in
/// order: Better BibTeX's for the user's library; for a group item, the key
/// Zotero keeps in the item (`citationKey`, or `Citation Key:` in Extra),
/// since Better BibTeX names group items by an internal library number.
pub fn citekeys(keys: &[String]) -> Result<Vec<String>, String> {
    let (own, groups): (Vec<String>, Vec<String>) =
        keys.iter().cloned().partition(|k| !k.contains(':'));
    let mut found = Vec::new();
    if !own.is_empty() {
        let body = citekey_request(&own);
        let (status, answer) = request("POST", "/better-bibtex/json-rpc", Some(&body))?;
        match status {
            200 => found.extend(citekeys_from(&answer, &own)?),
            404 => return Err("Better BibTeX is not installed in Zotero".into()),
            s => return Err(format!("Better BibTeX answered {s}")),
        }
    }
    for key in groups {
        let Some((group, item)) = key.split_once(':') else {
            continue;
        };
        let path = format!("/api/groups/{}/items/{}", encode(group), encode(item));
        let (status, body) = get(&path)?;
        if status == 200 {
            found.extend(stored_citekey(&body));
        }
    }
    Ok(found)
}

/// The work with this Better BibTeX citekey, as Zotero describes it, or
/// `Ok(None)` when no library has it.
pub fn by_citekey(key: &str) -> Result<Option<CitedItem>, String> {
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "item.search",
        "params": [key],
        "id": 1,
    });
    let (status, answer) = request("POST", "/better-bibtex/json-rpc", Some(&body.to_string()))?;
    match status {
        200 => item_with_citekey(&answer, key),
        404 => Err("Better BibTeX is not installed in Zotero".into()),
        s => Err(format!("Better BibTeX answered {s}")),
    }
}

/// The result of a Better BibTeX search that has exactly this citekey.
fn item_with_citekey(body: &str, key: &str) -> Result<Option<CitedItem>, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Better BibTeX sent an odd answer")?;
    if let Some(e) = v.get("error") {
        let message = e.get("message").and_then(Value::as_str).unwrap_or("error");
        return Err(format!("Better BibTeX: {message}"));
    }
    let results = v["result"]
        .as_array()
        .ok_or("Better BibTeX sent an odd answer")?;
    let has_key = |r: &&Value| {
        [&r["citekey"], &r["citation-key"]]
            .iter()
            .any(|k| k.as_str() == Some(key))
    };
    Ok(results.iter().find(has_key).map(|r| CitedItem {
        citekey: Some(key.to_string()),
        zotero_uri: r["id"].as_str().map(str::to_string),
        ..crate::document::parsing::citations::csl_data(r)
    }))
}

/// The citekey an item's JSON keeps: `citationKey`, else a
/// `Citation Key: …` line in Extra.
fn stored_citekey(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    let data = v.get("data").unwrap_or(&v);
    let field = data
        .get("citationKey")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|k| !k.is_empty());
    let extra = || {
        data.get("extra")?.as_str()?.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("citation key")
                .then(|| value.trim())
        })
    };
    field
        .or_else(extra)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
}

/// `GET path` from the local Zotero: (status, body).
fn get(path: &str) -> Result<(u16, String), String> {
    request("GET", path, None)
}

/// `method path` to the local Zotero, with a JSON body: (status, body).
fn request(method: &str, path: &str, body: Option<&str>) -> Result<(u16, String), String> {
    let not_running =
        || "Zotero is not answering (is it running, with its local API on?)".to_string();
    let addr: SocketAddr = ADDRESS.parse().map_err(|_| not_running())?;
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_millis(500)).map_err(|_| not_running())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let request = match body {
        Some(body) => format!(
            "{method} {path} HTTP/1.0\r\nHost: {ADDRESS}\r\nZotero-Allowed-Request: 1\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
        None => format!(
            "{method} {path} HTTP/1.0\r\nHost: {ADDRESS}\r\nZotero-Allowed-Request: 1\r\nAccept: application/json\r\n\r\n"
        ),
    };
    stream
        .write_all(request.as_bytes())
        .map_err(|_| not_running())?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|_| "Zotero did not answer in time".to_string())?;
    parse_response(&raw).ok_or_else(|| "Zotero sent an answer mauna cannot read".to_string())
}

/// Status and body of an HTTP response (a chunked body is joined).
fn parse_response(raw: &[u8]) -> Option<(u16, String)> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..split]).ok()?;
    let body = &raw[split + 4..];
    let status: u16 = head.split_whitespace().nth(1)?.parse().ok()?;
    let chunked = head.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    let body = if chunked {
        dechunk(body)?
    } else {
        body.to_vec()
    };
    Some((status, String::from_utf8_lossy(&body).into_owned()))
}

fn dechunk(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = body.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&body[..line_end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(body.get(..size)?);
        body = body.get(size + 2..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_answers_with_the_exact_citekey() {
        let body = r#"{"jsonrpc":"2.0","result":[
            {"id":"http://zotero.org/users/1/items/AAAA","citekey":"smith2020b","title":"Other"},
            {"id":"http://zotero.org/users/1/items/BBBB","citation-key":"smith2020",
             "title":"Dunes","author":[{"family":"Smith","given":"J."}],
             "issued":{"date-parts":[["2020",2]]},"DOI":"10.1/x"}]}"#;
        let item = item_with_citekey(body, "smith2020").unwrap().unwrap();
        assert_eq!(item.title.as_deref(), Some("Dunes"));
        assert_eq!(item.authors, ["Smith, J."]);
        assert_eq!(item.year.as_deref(), Some("2020"));
        assert!(item.zotero_uri.unwrap().ends_with("BBBB"));
        assert!(item_with_citekey(body, "smith").unwrap().is_none());
        let error = r#"{"error":{"message":"no"}}"#;
        assert!(item_with_citekey(error, "x").is_err());
        assert!(item_with_citekey("", "x").is_err());
    }

    #[test]
    fn citekeys_are_asked_of_better_bibtex() {
        let keys = vec!["P7CVRBSI".to_string(), "7:AB12CD34".to_string()];
        let v: Value = serde_json::from_str(&citekey_request(&keys)).unwrap();
        assert_eq!(v["method"], "item.citationkey");
        assert_eq!(v["params"][0][1], "7:AB12CD34");
        // As answered on 2026-12-17.
        let answer = r#"{"jsonrpc":"2.0","result":{"P7CVRBSI":"Sanderson_LonglivedThermalDynamo2027"},"id":1}"#;
        assert_eq!(
            citekeys_from(answer, &keys).unwrap(),
            vec!["Sanderson_LonglivedThermalDynamo2027"]
        );
        let error =
            r#"{"jsonrpc":"2.0","error":{"code":-32601,"message":"no such method"},"id":1}"#;
        assert_eq!(
            citekeys_from(error, &keys).unwrap_err(),
            "Better BibTeX: no such method"
        );
    }

    #[test]
    fn group_items_keep_their_citekey() {
        assert_eq!(
            stored_citekey(r#"{"data":{"citationKey":"smith2020"}}"#).as_deref(),
            Some("smith2020")
        );
        assert_eq!(
            stored_citekey(r#"{"data":{"extra":"PMID: 1\nCitation Key: jones2019"}}"#).as_deref(),
            Some("jones2019")
        );
        assert_eq!(stored_citekey(r#"{"data":{"title":"x"}}"#), None);
    }

    #[test]
    fn select_urls_give_library_keys() {
        assert_eq!(
            key_from_select_url("zotero://select/library/items/P7CVRBSI").as_deref(),
            Some("P7CVRBSI")
        );
        assert_eq!(
            key_from_select_url("zotero://select/groups/7/items/AB12CD34").as_deref(),
            Some("7:AB12CD34")
        );
        assert_eq!(key_from_select_url("https://example.org"), None);
    }

    #[test]
    fn uris_become_select_urls() {
        assert_eq!(
            select_url_from_uri("http://zotero.org/users/local/hC9xWGgu/items/3LYQ5DTQ"),
            Some("zotero://select/library/items/3LYQ5DTQ".into())
        );
        assert_eq!(
            select_url_from_uri("http://zotero.org/users/3034481/items/CPI6D3CI"),
            Some("zotero://select/library/items/CPI6D3CI".into())
        );
        assert_eq!(
            select_url_from_uri("http://zotero.org/groups/42/items/ABCD1234"),
            Some("zotero://select/groups/42/items/ABCD1234".into())
        );
        assert_eq!(select_url_from_uri("https://example.org/x"), None);
        assert_eq!(
            item_path("http://zotero.org/users/local/abc/items/KEY1").as_deref(),
            Some("/api/users/0/items/KEY1")
        );
        assert_eq!(
            item_path("http://zotero.org/groups/42/items/KEY2").as_deref(),
            Some("/api/groups/42/items/KEY2")
        );
    }

    fn item(title: &str, doi: Option<&str>) -> CitedItem {
        CitedItem {
            title: Some(title.into()),
            doi: doi.map(Into::into),
            ..CitedItem::default()
        }
    }

    #[test]
    fn matches_by_doi_then_title() {
        let results: Value = serde_json::json!([
            {"key": "AAA", "library": {"type": "user", "id": 1},
             "data": {"title": "Another paper", "DOI": "10.1/other"}},
            {"key": "BBB", "library": {"type": "group", "id": 7},
             "data": {"title": "Snowball Earth climate dynamics", "DOI": "10.1126/SCIADV.1600983"}},
        ]);
        assert_eq!(
            best_match(
                &results,
                &item("Whatever", Some("https://doi.org/10.1126/sciadv.1600983"))
            ),
            Some("zotero://select/groups/7/items/BBB".into())
        );
        assert_eq!(
            best_match(&results, &item("Another paper.", None)),
            Some("zotero://select/library/items/AAA".into())
        );
        assert_eq!(best_match(&results, &item("Missing", None)), None);
        let prefixed: Value = serde_json::json!([
            {"key": "CCC", "library": {"type": "user", "id": 1},
             "data": {"title": "Geophysics: Changing views on earth's deep mantle", "date": "2004"}},
        ]);
        let mut wanted = item("Changing Views on Earth's Deep Mantle", None);
        assert_eq!(best_match(&prefixed, &wanted), None, "needs the year");
        let by_name: Value = serde_json::json!([
            {"key": "DDD", "library": {"type": "user", "id": 1},
             "data": {"title": "X", "date": "2023-05", "creators": [{"lastName": "Davidson"}]}},
            {"key": "EEE", "library": {"type": "user", "id": 1},
             "data": {"title": "Y", "date": "2021", "creators": [{"lastName": "Davidson"}]}},
        ]);
        let named = CitedItem {
            authors: vec!["Davidson et al.".into()],
            year: Some("2023b".into()),
            ..CitedItem::default()
        };
        assert_eq!(
            best_match(&by_name, &named),
            Some("zotero://select/library/items/DDD".into())
        );
        wanted.year = Some("2004".into());
        assert_eq!(
            best_match(&prefixed, &wanted),
            Some("zotero://select/library/items/CCC".into())
        );
    }

    #[test]
    fn responses_parse_plain_and_chunked() {
        let plain = b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n[1]";
        assert_eq!(parse_response(plain), Some((200, "[1]".into())));
        let chunked =
            b"HTTP/1.1 404 Not Found\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
        assert_eq!(parse_response(chunked), Some((404, "abcde".into())));
        assert_eq!(parse_response(b"garbage"), None);
    }

    #[test]
    fn query_strings_are_encoded() {
        assert_eq!(encode("a b/é"), "a%20b%2F%C3%A9");
    }
}
