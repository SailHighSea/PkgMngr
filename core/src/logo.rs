//! Finding an app's logo on its maker's website. Everything read here comes from
//! outside, so only plain `https` addresses and known picture formats get through.

/// The page `winget show` names: the app's own, else the publisher's.
pub fn homepage(show: &str) -> Option<String> {
    ["Homepage:", "Publisher Url:"].iter().find_map(|label| web_url(show.lines().find_map(|l| l.trim().strip_prefix(label))?.trim()))
}

/// The address as `https`, or `None` for anything but an ordinary public website.
pub fn web_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    if url.len() > 2000 || rest.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'<>\\".contains(c)) {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?;
    let (_, last) = host.rsplit_once('.')?;
    let ok = host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && last.len() >= 2
        && last.chars().all(|c| c.is_ascii_alphabetic())
        // Names that only mean something on a home or office network.
        && !["local", "localhost", "localdomain", "lan", "home", "internal", "intranet", "arpa"].iter().any(|private| last.eq_ignore_ascii_case(private));
    ok.then(|| format!("https://{rest}"))
}

/// `href` as written on the page at `page`.
fn resolve(page: &str, href: &str) -> Option<String> {
    let href = href.trim().replace("&amp;", "&");
    if href.starts_with("https://") || href.starts_with("http://") {
        return web_url(&href);
    }
    if let Some(rest) = href.strip_prefix("//") {
        return web_url(&format!("https://{rest}"));
    }
    if href.is_empty() || href.split(['/', '?']).next().is_some_and(|first| first.contains(':')) {
        return None; // `data:` and the like
    }
    let host = page.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
    if href.starts_with('/') {
        return web_url(&format!("https://{host}{href}"));
    }
    let path = page.split(['?', '#']).next()?;
    let folder = match path.rfind('/') {
        Some(end) if end >= "https://".len() => &path[..end],
        _ => path,
    };
    web_url(&format!("{folder}/{href}"))
}

/// The value of one attribute of a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase(); // same length, so positions match
    let at = lower.match_indices(&format!("{name}=")).find(|(i, _)| lower[..*i].ends_with(|c: char| c.is_ascii_whitespace()))?.0;
    let value = &tag[at + name.len() + 1..];
    match value.chars().next()? {
        quote @ ('"' | '\'') => value[1..].split(quote).next(),
        _ => value.split(|c: char| c.is_ascii_whitespace()).next(),
    }
}

/// Where the page's logo may be, the sharpest first, ending with the usual `favicon.ico`.
pub fn icon_links(html: &str, page: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(u32, String)> = lower
        .match_indices("<link")
        .filter_map(|(at, _)| {
            let tag = html[at..].split('>').next()?;
            let rel = attribute(tag, "rel")?.to_ascii_lowercase();
            if !rel.contains("icon") || rel.contains("mask") {
                return None;
            }
            let url = resolve(page, attribute(tag, "href")?)?;
            if url.split(['?', '#']).next()?.to_ascii_lowercase().ends_with(".svg") {
                return None;
            }
            let size = attribute(tag, "sizes").and_then(|s| s.split(['x', 'X']).next()?.parse().ok()).unwrap_or(0);
            Some((if rel.contains("apple") { size.max(180) } else { size }, url))
        })
        .collect();
    found.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    let mut links: Vec<String> = found.into_iter().map(|(_, url)| url).take(3).collect();
    links.extend(resolve(page, "/favicon.ico"));
    links.dedup();
    links
}

/// The type of a picture, told from its first bytes.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

/// The file a package's logo is kept in. `None` for ids that cannot name one.
pub fn cache_name(id: &str) -> Option<String> {
    crate::plain_name(id).filter(|id| id.len() <= 128).map(|id| format!("{}.img", id.to_ascii_lowercase()))
}
