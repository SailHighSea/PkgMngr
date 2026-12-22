//! "Add to PkgMngr" links, `pkgmngr://add/owner/repo`. Any web page can open one, so
//! only a plain repository name is taken from it.

pub const SCHEME: &str = "pkgmngr";

/// Whether an argument is meant as such a link, understood or not.
pub fn is_link(text: &str) -> bool {
    text.split_once(':').is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
}

/// The `owner/repo` a link names; `None` for anything else.
pub fn repo(link: &str) -> Option<String> {
    if !is_link(link) || link.len() > 200 {
        return None;
    }
    let rest = link.split_once(':')?.1.strip_prefix("//add/")?;
    // Browsers may add a closing "/".
    let id = rest.strip_suffix('/').unwrap_or(rest);
    crate::github::folder(id)?;
    Some(id.into())
}
