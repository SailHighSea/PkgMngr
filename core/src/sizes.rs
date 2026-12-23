//! How big an update's download is, read from what the sources answer.

use serde_json::Value;

use crate::logo::web_url;

/// The installer's address in what `winget show` says.
pub fn installer_url(show: &str) -> Option<String> {
    web_url(show.lines().find_map(|line| line.trim().strip_prefix("Installer Url:"))?.trim())
}

/// The length a successful `HEAD` request gives.
pub fn content_length(headers: &str) -> Option<u64> {
    let mut lines = headers.lines();
    if lines.next()?.split_whitespace().nth(1)? != "200" {
        return None;
    }
    let length = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok())?
    });
    length.filter(|&bytes| bytes > 0)
}

/// The file pip would most likely take from what PyPI lists for one release: a wheel for
/// 64-bit Windows or for any system, else the source.
pub fn pypi_size(json: &str) -> Option<u64> {
    let release: Value = serde_json::from_str(json).ok()?;
    let files = release.get("urls")?.as_array()?;
    let named = |end: &str| files.iter().find(|f| f.get("filename").and_then(Value::as_str).is_some_and(|n| n.ends_with(end)));
    named("win_amd64.whl").or_else(|| named("none-any.whl")).or_else(|| named(".tar.gz"))?.get("size")?.as_u64()
}
