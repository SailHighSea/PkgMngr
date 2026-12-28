//! Logos for apps with no picture on this computer, fetched from their makers' websites with the
//! `curl` that comes with Windows, and kept in `PkgMngrData\logos`.

use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use pkgmngr_core::logo::{cache_name, homepage, icon_links, image_mime, web_url};

use crate::tools::{system32, winget_path, CREATE_NO_WINDOW};

const PAGE_LIMIT: u64 = 1 << 20;
const IMAGE_LIMIT: u64 = 256 * 1024;
const MOST_REDIRECTS: usize = 5;
/// How long "this app has no logo" is believed.
const MISS: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Asks for `url` and follows where it redirects, but only to another ordinary website:
/// a maker's page must not be able to send PkgMngr to an address on this network.
/// `get` answers with the body, and the address redirected to or nothing.
pub(crate) fn follow(url: &str, mut get: impl FnMut(&str) -> Option<(Vec<u8>, String)>) -> Option<Vec<u8>> {
    let mut url = url.to_string();
    for _ in 0..=MOST_REDIRECTS {
        let (body, next) = get(&url)?;
        if next.is_empty() {
            return Some(body);
        }
        url = web_url(&next)?;
    }
    None
}

fn fetch(url: &str, limit: u64) -> Option<Vec<u8>> {
    follow(url, |url| ask(url, limit))
}

/// Up to `limit` bytes of the page at `url`, and one more if it is longer; and where it
/// redirects to. Curl is not let follow that itself, as it would go anywhere.
fn ask(url: &str, limit: u64) -> Option<(Vec<u8>, String)> {
    let mut child = system32("curl.exe")
        .ok()?
        // `-q` first: no `.curlrc`. `-g`: a site's `[1-99999]` is not a run of requests.
        .args(["-q", "-g", "-sf", "--compressed", "--proto", "=https", "--max-time", "10", "-w", "%{stderr}%{redirect_url}", "--", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut bytes = Vec::new();
    child.stdout.take()?.take(limit + 1).read_to_end(&mut bytes).ok()?;
    let cut = bytes.len() as u64 > limit;
    if cut {
        let _ = child.kill();
    }
    let success = child.wait().ok()?.success();
    let mut next = String::new();
    child.stderr.take()?.read_to_string(&mut next).ok()?;
    (success || cut).then(|| (bytes, next.trim().to_string()))
}

fn data_url(bytes: &[u8]) -> Option<String> {
    Some(format!("data:{};base64,{}", image_mime(bytes)?, STANDARD.encode(bytes)))
}

fn keep(file: &Path, bytes: &[u8]) {
    let part = file.with_extension("part");
    if file.parent().is_some_and(|dir| fs::create_dir_all(dir).is_ok()) && fs::write(&part, bytes).is_ok() {
        let _ = fs::rename(part, file);
    }
}

/// What `winget show` told about an app's website.
#[derive(Debug, PartialEq)]
enum Shown {
    Page(String),
    /// winget answered and names no page: there is nothing to look for until `MISS` ends.
    NoPage,
    /// winget failed, so nothing is known yet.
    NoAnswer,
}

fn shown_page(stdout: &str, answered: bool) -> Shown {
    match homepage(stdout) {
        Some(page) => Shown::Page(page),
        None if answered => Shown::NoPage,
        None => Shown::NoAnswer,
    }
}

/// The logo as a `data:` address. Blocks while it is looked up.
pub fn logo(id: &str, data: &Path) -> Option<String> {
    let file = data.join("logos").join(cache_name(id)?);
    if let Ok(bytes) = fs::read(&file) {
        if !bytes.is_empty() {
            return data_url(&bytes);
        }
        let age = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|age| age < MISS) {
            return None;
        }
    }
    let shown = Command::new(winget_path()?)
        .args(["show", "--id", id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let page = match shown_page(&String::from_utf8_lossy(&shown.stdout), shown.status.success()) {
        Shown::Page(page) => page,
        Shown::NoPage => {
            keep(&file, b"");
            return None;
        }
        Shown::NoAnswer => return None,
    };
    let html = fetch(&page, PAGE_LIMIT);
    let text = String::from_utf8_lossy(html.as_deref().unwrap_or_default());
    for link in icon_links(&text, &page) {
        let Some(bytes) = fetch(&link, IMAGE_LIMIT).filter(|b| b.len() as u64 <= IMAGE_LIMIT) else { continue };
        if let Some(url) = data_url(&bytes) {
            keep(&file, &bytes);
            return Some(url);
        }
    }
    // Only a page that answered proves there is no logo; offline must not.
    if html.is_some() {
        keep(&file, b"");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_are_followed_only_to_ordinary_websites() {
        let site = |url: &str| {
            let next = match url {
                "https://maker.example/" => "https://www.maker.example/",
                "https://inside.example/" => "https://192.168.1.1/admin",
                "https://loop.example/" => "https://loop.example/",
                _ => "",
            };
            Some((url.as_bytes().to_vec(), next.to_string()))
        };
        let mut asked = Vec::new();
        let mut visit = |url: &str| {
            asked.clear();
            follow(url, |url| {
                asked.push(url.to_string());
                site(url)
            })
            .map(|body| (String::from_utf8(body).unwrap(), asked.len()))
        };
        assert_eq!(visit("https://maker.example/"), Some(("https://www.maker.example/".into(), 2)));
        assert_eq!(visit("https://inside.example/"), None);
        assert_eq!(visit("https://loop.example/"), None);
        assert_eq!(asked.len(), MOST_REDIRECTS + 1);
        asked.clear();
        assert_eq!(
            follow("https://inside.example/", |url| {
                asked.push(url.to_string());
                site(url)
            }),
            None
        );
        assert_eq!(asked, ["https://inside.example/"], "the address on this network is never asked");
    }

    #[test]
    fn a_missing_page_is_remembered_only_when_winget_answered() {
        let named = "Found Maker App [Maker.App]\nVersion: 1.0\nHomepage: https://maker.example/\n";
        let unnamed = "Found Maker App [Maker.App]\nVersion: 1.0\n";
        assert_eq!(shown_page(named, true), Shown::Page("https://maker.example/".into()));
        assert_eq!(shown_page(unnamed, true), Shown::NoPage);
        assert_eq!(shown_page(unnamed, false), Shown::NoAnswer, "a failed winget is not a miss");
        assert_eq!(shown_page("", false), Shown::NoAnswer);
    }

    #[test]
    #[ignore = "asks winget and real websites"]
    fn real_apps_give_a_picture_and_keep_it() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\logos");
        let _ = fs::remove_dir_all(&data);
        for id in ["Google.Chrome", "Mozilla.Firefox", "7zip.7zip", "VideoLAN.VLC", "Microsoft.VCRedist.2010.x64", "Microsoft.VCRedist.2005.x86"] {
            let url = logo(id, &data);
            println!("{id}: {:?}", url.as_deref().map(|u| (&u[..30], u.len())));
            assert_eq!(logo(id, &data), url, "the second time comes from the file");
        }
    }
}
