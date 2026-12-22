//! Logos for apps with no picture on this computer, fetched from their makers' websites with the
//! `curl` that comes with Windows, and kept in `PkgMngrData\logos`.

use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use pkgmngr_core::logo::{cache_name, homepage, icon_links, image_mime};

use crate::{tools::winget_path, CREATE_NO_WINDOW};

const PAGE_LIMIT: u64 = 1 << 20;
const IMAGE_LIMIT: u64 = 256 * 1024;
/// How long "this app has no logo" is believed.
const MISS: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Up to `limit` bytes of the page at `url`, and one more if it is longer.
fn fetch(url: &str, limit: u64) -> Option<Vec<u8>> {
    let curl = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\curl.exe");
    let mut child = Command::new(curl)
        .args(["-sfL", "--compressed", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "5", "--max-time", "10", "--", url])
        .stdout(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let mut bytes = Vec::new();
    child.stdout.take()?.take(limit + 1).read_to_end(&mut bytes).ok()?;
    let cut = bytes.len() as u64 > limit;
    if cut {
        let _ = child.kill();
    }
    (child.wait().ok()?.success() || cut).then_some(bytes)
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
    let shown = Command::new(winget_path())
        .args(["show", "--id", id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let page = homepage(&String::from_utf8_lossy(&shown.stdout))?;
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
