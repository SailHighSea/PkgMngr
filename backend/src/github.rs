//! Portable apps from GitHub releases: kept in `PkgMngrData\apps`, listed in `github.json`.
//! Downloading, hashing and unpacking use the `curl`, `certutil` and `tar` that come with Windows.

use pkgmngr_core::{
    i18n::{tr, trf},
    summary::progress_line,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use pkgmngr_core::{
    github::{all, feed_tags, folder, guesses, latest_tag, limit_message, pick, release, repo_id, repos, Asset, Release, Repo},
    selfupdate::{highest, highest_tag, is_self},
    Action, Package, Query,
};
use serde::{Deserialize, Serialize};

use crate::tools::{in_parallel, system32, AT_ONCE};

const LIMIT: u64 = 2 << 30;

/// Held from reading `github.json` to writing it back, so that no change is lost.
static LIST: Mutex<()> = Mutex::new(());
/// The same for `github-pre.json`; its own, as that is changed on the window's thread.
static PRE_LIST: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Tracked {
    id: String,
    tag: String,
    /// A folder the user already had. It is updated where it is and never removed.
    #[serde(default)]
    dir: Option<PathBuf>,
    /// PkgMngr made that folder, so uninstalling removes it.
    #[serde(default)]
    owned: bool,
    /// Shortcuts PkgMngr made, removed with the app.
    #[serde(default)]
    links: Vec<PathBuf>,
    /// What the release put there, so an update can take out what the next one dropped.
    #[serde(default)]
    files: Vec<String>,
}

/// What was chosen for a new install.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub dir: String,
    /// The shortcuts' name.
    pub name: String,
    /// The program's file name; empty keeps the release's.
    pub exe: String,
    pub start_menu: bool,
    pub desktop: bool,
}

/// A name Windows accepts for a file, with no folder in it.
fn file_name_ok(name: &str) -> bool {
    !name.is_empty() && !name.ends_with(['.', ' ']) && !name.starts_with(' ') && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

/// The suggestion shown before anything is chosen.
pub fn defaults(data: &Path, id: &str) -> Result<Options, String> {
    let dir = app_dir(data, id)?.display().to_string();
    let name = id.rsplit('/').next().unwrap_or(id).to_string();
    Ok(Options { dir, exe: format!("{}.exe", name.to_lowercase()), name, start_menu: true, desktop: false })
}

/// The full form of a folder that may not exist yet.
fn resolved(dir: &Path) -> Option<PathBuf> {
    use std::path::Component;
    if !dir.is_absolute() || dir.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    let existing = dir.ancestors().find(|a| a.exists())?;
    Some(existing.canonicalize().ok()?.join(dir.strip_prefix(existing).ok()?))
}

/// Whether the choices can be used for a new install.
pub fn check(data: &Path, id: &str, options: &Options) -> Result<(), String> {
    let dir = Path::new(&options.dir);
    if !file_name_ok(&options.name) {
        return Err(tr("The app name cannot hold \\ / : * ? \" < > |"));
    }
    if !options.exe.is_empty() && !(file_name_ok(&options.exe) && options.exe.to_ascii_lowercase().ends_with(".exe")) {
        return Err(tr("The program file name must be a plain name ending in .exe."));
    }
    if dir == data.join("apps").join(folder(id).ok_or("unusable id")?) {
        return Ok(());
    }
    safe_location(dir, data)?;
    if dir.exists() && fs::read_dir(dir).map_err(|_| tr("That is not a folder.").to_string())?.next().is_some() {
        return Err(tr("Choose a new or empty folder."));
    }
    Ok(())
}

/// The version of a folder that was already there: it differs from every release.
const UNKNOWN: &str = "not known";
/// More than any one portable app holds; a folder of many apps goes over.
const MOST_FILES: usize = 20_000;
const MOST_BYTES: u64 = 4 << 30;

/// Only https, also after redirects. `-q` (which must come first) keeps a `.curlrc` in the
/// user's profile out, as it would also apply to the elevated copy; `-g` takes `[]` and `{}`
/// in an address literally.
fn curl() -> Result<Command, String> {
    let mut command = system32("curl.exe")?;
    command.args(["-q", "-g", "-sSL", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "5", "-A", "PkgMngr"]);
    Ok(command)
}

/// The apps for which pre-releases are wanted too.
pub fn prereleases(data: &Path) -> Vec<String> {
    pre_list(data).unwrap_or_default()
}

const PRE_UNREADABLE: &str = "github-pre.json cannot be read. Fix or delete it.";

/// `None` when the file exists but cannot be read, so it must not be written over.
fn pre_list(data: &Path) -> Option<Vec<String>> {
    let file = data.join("github-pre.json");
    if !file.exists() {
        return Some(Vec::new());
    }
    crate::collections::read(&file)
}

pub fn set_prerelease(data: &Path, id: &str, on: bool) -> Result<(), String> {
    folder(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let _held = PRE_LIST.lock().unwrap_or_else(|e| e.into_inner());
    let mut ids = pre_list(data).ok_or(tr(PRE_UNREADABLE))?;
    ids.retain(|other| !other.eq_ignore_ascii_case(id));
    if on {
        ids.push(id.into());
    }
    crate::collections::write(&data.join("github-pre.json"), &ids)
}

/// Whether `id` is one of the apps for which pre-releases are wanted.
pub(crate) fn wants_pre(ids: &[String], id: &str) -> bool {
    ids.iter().any(|other| other.eq_ignore_ascii_case(id))
}

fn latest(id: &str, pre: bool) -> Result<Release, String> {
    fetch(id, pre)?.ok_or_else(|| {
        if pre {
            trf("{} is not on GitHub", &[&id])
        } else {
            trf("{} has no stable release on GitHub. It may have a pre-release.", &[&id])
        }
    })
}

/// `None` when GitHub has no such release.
pub(crate) fn fetch(id: &str, pre: bool) -> Result<Option<Release>, String> {
    let end = if pre { "?per_page=10" } else { "/latest" };
    let Some(body) = ask(id, end)? else { return Ok(None) };
    (if pre { highest(all(id, &body)) } else { release(id, &body) }).map(Some).ok_or_else(|| trf("GitHub's answer for {} could not be read", &[&id]))
}

/// The newest tags as GitHub's public pages show them, which cost nothing of the API's
/// limit: the latest stable one, or the recent ones for pre-releases too. `None` when
/// they do not say, and the API has to be asked.
pub(crate) fn public_tags(id: &str, pre: bool) -> Option<Vec<String>> {
    let tags = if pre {
        let url = format!("https://github.com/{id}/releases.atom");
        let output = curl().ok()?.args(["-f", "--max-time", "20", "--", &url]).output().ok()?;
        feed_tags(id, &String::from_utf8_lossy(&output.stdout))
    } else {
        // Not following the redirect: where it leads is the answer.
        let url = format!("https://github.com/{id}/releases/latest");
        let mut command = system32("curl.exe").ok()?;
        command.args(["-q", "-g", "-sS", "--proto", "=https", "-A", "PkgMngr", "--max-time", "20", "-o", "NUL", "-w", "%{redirect_url}", "--", &url]);
        latest_tag(id, &String::from_utf8_lossy(&command.output().ok()?.stdout)).into_iter().collect()
    };
    (!tags.is_empty()).then_some(tags)
}

/// What `.../releases<end>` answers; `None` when GitHub has no such thing.
pub(crate) fn ask(id: &str, end: &str) -> Result<Option<String>, String> {
    let url = format!("https://api.github.com/repos/{id}/releases{end}");
    let output = curl()?.args(["--max-time", "20", "-w", "\n%{http_code} %header{x-ratelimit-reset}", "--", &url]).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", ""));
    let (code, reset) = code.trim().split_once(' ').unwrap_or((code.trim(), ""));
    match code {
        "200" => Ok(Some(body.into())),
        "404" => Ok(None),
        "403" | "429" => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            Err(limit_message(reset.parse().ok(), now))
        }
        _ => Err(trf("GitHub did not answer for {}", &[&id])),
    }
}

#[derive(Serialize)]
pub struct Found {
    pub path: String,
    /// What was searched for.
    pub name: String,
    pub repos: Vec<Repo>,
}

/// Repositories that may be the one a folder's program comes from. Only the program's
/// name is sent; which one is right is for the user to say.
pub fn find(dir: &Path) -> Result<Found, String> {
    let programs: Vec<(String, u64)> =
        fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len()))).collect();
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let (mut found, mut searched) = (Vec::<Repo>::new(), Vec::new());
    for name in guesses(folder, &programs) {
        // Letters, digits, "-" and "_" only, so it can go into the address as it is.
        let url = format!("https://api.github.com/search/repositories?q={name}+in:name&per_page=5&sort=stars");
        let output = curl()?.args(["-f", "--max-time", "20", "--", &url]).output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(tr("GitHub did not answer. It allows 10 searches a minute; try again shortly."));
        }
        for repo in repos(&String::from_utf8_lossy(&output.stdout)) {
            if !found.iter().any(|r| r.id == repo.id) {
                found.push(repo);
            }
        }
        searched.push(name);
    }
    if searched.is_empty() {
        return Err(tr("No program name to search for in that folder."));
    }
    // A repository named exactly like the program comes before a merely popular one.
    found.sort_by_key(|r| (!searched.iter().any(|n| r.id.rsplit('/').next().is_some_and(|repo| repo.eq_ignore_ascii_case(n))), std::cmp::Reverse(r.stars)));
    found.truncate(5);
    Ok(Found { path: dir.display().to_string(), name: searched.join(", "), repos: found })
}

/// `None` when the file exists but cannot be read, so it must not be written over.
fn tracked(data: &Path) -> Option<Vec<Tracked>> {
    let file = data.join("github.json");
    if !file.exists() {
        return Some(Vec::new());
    }
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn save(data: &Path, list: &[Tracked]) -> Result<(), String> {
    crate::collections::write(&data.join("github.json"), &list)
}

/// Changes the list as it is now, not as it was when the work began.
fn change(data: &Path, edit: impl FnOnce(&mut Vec<Tracked>) -> Result<(), String>) -> Result<(), String> {
    let _held = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let mut apps = tracked(data).ok_or(tr("github.json cannot be read"))?;
    edit(&mut apps)?;
    save(data, &apps)
}

fn package(id: &str, version: &str, available: Option<String>) -> Package {
    let name = id.rsplit('/').next().unwrap_or(id).into();
    Package { name, id: id.into(), version: version.into(), available, source: "github".into(), about: String::new() }
}

/// Adds an error that is not already listed. GitHub's limit is the same for every app, so
/// it is said once, even when the minutes left changed between two answers.
fn say_once(errors: &mut Vec<String>, error: String) {
    let what = |text: &str| text.split(" Try again ").next().unwrap_or(text).to_string();
    if !errors.iter().any(|said| what(said) == what(&error)) {
        errors.push(error);
    }
}

/// The download size of each release an update check has read, so it is not asked again.
static SIZES: Mutex<Vec<(String, String, u64)>> = Mutex::new(Vec::new());

pub(crate) fn note_size(id: &str, tag: &str, bytes: u64) {
    let mut sizes = SIZES.lock().unwrap_or_else(|e| e.into_inner());
    sizes.retain(|(other, _, _)| !other.eq_ignore_ascii_case(id));
    sizes.push((id.into(), tag.into(), bytes));
}

pub(crate) fn size_of_release(id: &str, tag: &str) -> Option<u64> {
    let sizes = SIZES.lock().unwrap_or_else(|e| e.into_inner());
    sizes.iter().find(|(other, of, _)| other.eq_ignore_ascii_case(id) && of == tag).map(|(_, _, bytes)| *bytes)
}

/// What this source adds to a list, and what went wrong.
pub fn list(data: &Path, query: &Query) -> (Vec<Package>, Vec<String>) {
    let (mut packages, mut errors) = (Vec::new(), Vec::new());
    let Some(apps) = tracked(data) else { return (packages, vec![tr("github.json cannot be read")]) };
    match query {
        // Searching is naming a repository.
        Query::Search(text) => {
            if let Some(id) = repo_id(text) {
                match latest(&id, wants_pre(&prereleases(data), &id)) {
                    Ok(found) => packages.push(package(&id, &found.tag, None)),
                    Err(error) => errors.push(error),
                }
            }
        }
        Query::Installed => packages.extend(apps.iter().filter(|a| !is_self(&a.id)).map(|a| package(&a.id, &a.tag, None))),
        Query::Updates => {
            // Checking stable releases only could offer an older version as an update.
            let Some(wanted) = pre_list(data) else { return (packages, vec![tr(PRE_UNREADABLE)]) };
            let checked: Vec<_> = apps.iter().filter(|a| folder(&a.id).is_some() && !is_self(&a.id)).collect();
            let found = in_parallel(&checked, AT_ONCE, |app| {
                let pre = wants_pre(&wanted, &app.id);
                // Nothing new on the public page: the API is not needed.
                if public_tags(&app.id, pre).is_some_and(|tags| highest_tag(&tags) == Some(&app.tag)) {
                    return Ok(None);
                }
                latest(&app.id, pre).map(|found| {
                    if let Some(asset) = pick(&found.assets) {
                        note_size(&app.id, &found.tag, asset.size);
                    }
                    (found.tag != app.tag).then(|| package(&app.id, &app.tag, Some(found.tag)))
                })
            });
            for answer in found {
                match answer {
                    Ok(update) => packages.extend(update),
                    Err(error) => say_once(&mut errors, error),
                }
            }
        }
        Query::Machine => {}
    }
    (packages, errors)
}

/// Where an app is: the user's own folder when one is tracked, else under `apps`.
pub fn app_dir(data: &Path, id: &str) -> Result<PathBuf, String> {
    let name = folder(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let own = tracked(data).and_then(|apps| apps.into_iter().find(|a| a.id.eq_ignore_ascii_case(id))?.dir);
    Ok(own.unwrap_or_else(|| data.join("apps").join(name)))
}

/// Counts what is in a folder. Links are refused, as an update would leave them behind.
fn measure(dir: &Path, files: &mut usize, bytes: &mut u64) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_symlink() {
            return Err(tr("The folder holds a link to somewhere else, so it cannot be updated safely."));
        }
        if kind.is_dir() {
            measure(&entry.path(), files, bytes)?;
        } else {
            *files += 1;
            *bytes += entry.metadata().map_err(|e| e.to_string())?.len();
        }
        if *files > MOST_FILES || *bytes > MOST_BYTES {
            return Err(tr("The folder is too big to be one portable app. Choose the app's own folder."));
        }
    }
    Ok(())
}

/// Whether an update may replace this folder.
pub fn may_track(dir: &Path, data: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Err(tr("Choose the folder that holds just this app."));
    }
    safe_location(dir, data)?;
    let has_program = fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")));
    if !has_program {
        return Err(tr("There is no .exe in that folder."));
    }
    measure(dir, &mut 0, &mut 0)
}

/// Refuses Windows' folders and those shared by many programs.
fn safe_location(dir: &Path, data: &Path) -> Result<(), String> {
    let refuse = || Err(tr("Choose a folder that holds just this app.").to_string());
    let real = |path: &Path| path.canonicalize().ok();
    let Some(full) = resolved(dir).filter(|d| d.parent().is_some()) else { return refuse() };
    let variable = |name: &str| std::env::var_os(name).and_then(|v| real(Path::new(&v)));
    let shared = ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "USERPROFILE", "APPDATA", "LOCALAPPDATA"];
    let profile = variable("USERPROFILE");
    if variable("SystemRoot").is_some_and(|w| full.starts_with(w))
        || shared.iter().any(|name| variable(name).is_some_and(|s| s.starts_with(&full)))
        // Desktop, Downloads, Documents and the like.
        || profile.is_some_and(|p| full.parent() == Some(p.as_path()))
    {
        return refuse();
    }
    let own = std::env::current_exe().ok().and_then(|exe| real(&exe));
    let data = real(data);
    if own.is_some_and(|exe| exe.starts_with(&full)) || data.is_some_and(|d| d.starts_with(&full) || full.starts_with(d)) {
        return refuse();
    }
    Ok(())
}

/// Starts tracking a folder the user already has, or moves an app to another one. Nothing
/// in either folder is changed. A copy PkgMngr installed itself gives way: its shortcuts
/// are removed, its files stay, and its folder is returned so that it can be named.
pub fn adopt(data: &Path, id: &str, dir: &Path) -> Result<Option<PathBuf>, String> {
    let name = folder(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let mut left = None;
    change(data, |apps| {
        may_track(dir, data)?;
        let at = apps.iter().position(|a| a.id.eq_ignore_ascii_case(id));
        if let Some(old) = at.map(|i| apps.remove(i)).filter(|a| a.dir.is_none() || a.owned) {
            for link in old.links.iter().filter(|l| l.extension().is_some_and(|x| x == "lnk")) {
                let _ = fs::remove_file(link);
            }
            left = Some(old.dir.unwrap_or_else(|| data.join("apps").join(&name))).filter(|d| d.exists() && d != dir);
        }
        apps.push(Tracked { id: id.into(), tag: UNKNOWN.into(), dir: Some(dir.into()), owned: false, links: Vec::new(), files: Vec::new() });
        Ok(())
    })?;
    Ok(left)
}

/// Where a tracked app is, and whether the folder is the user's own.
#[derive(Serialize)]
pub struct Place {
    pub id: String,
    pub dir: String,
    pub own: bool,
}

pub fn places(data: &Path) -> Vec<Place> {
    let apps = tracked(data).unwrap_or_default();
    let place = |a: Tracked| {
        let own = a.dir.is_some() && !a.owned;
        let dir = a.dir.or_else(|| Some(data.join("apps").join(folder(&a.id)?)))?;
        Some(Place { id: a.id, dir: dir.display().to_string(), own })
    };
    apps.into_iter().filter(|a| !is_self(&a.id)).filter_map(place).collect()
}

/// Stops tracking an app. Its folder and shortcuts are left as they are.
pub fn forget(data: &Path, id: &str) -> Result<(), String> {
    change(data, |apps| {
        apps.retain(|a| !a.id.eq_ignore_ascii_case(id));
        Ok(())
    })
}

/// What a chosen folder holds, to show before it is tracked.
#[derive(Serialize)]
pub struct Contents {
    pub programs: Vec<String>,
    pub bytes: u64,
}

pub fn contents(data: &Path, dir: &Path) -> Result<Contents, String> {
    may_track(dir, data)?;
    let (mut files, mut bytes) = (0, 0);
    measure(dir, &mut files, &mut bytes)?;
    let mut programs = programs(dir);
    programs.sort();
    Ok(Contents { programs, bytes })
}

/// The programs directly in a folder, leaving out uninstallers, updaters and the like.
fn programs(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| {
            let name = name.to_ascii_lowercase();
            name.ends_with(".exe") && !["unins", "setup", "update", "crash", "helper"].iter().any(|h| name.starts_with(h))
        })
        .collect()
}

/// Gives the new release's programs the names the user's copies have, so shortcuts to them
/// still work: after a rename, or when the name holds the version. Says what it could not match.
fn keep_names(new: &Path, old: &Path) -> std::io::Result<Vec<String>> {
    let plain = |n: &str| n.to_ascii_lowercase().chars().filter(|c| !c.is_ascii_digit() && !".-_ v".contains(*c)).collect::<String>();
    let release = programs(new);
    // Yours, and not under a name the release uses itself.
    let mut yours: Vec<String> = programs(old).into_iter().filter(|n| !new.join(n).exists()).collect();
    let mut notes = Vec::new();
    for name in release.iter().filter(|n| !old.join(n).exists()) {
        let alike: Vec<usize> = (0..yours.len()).filter(|&i| plain(&yours[i]) == plain(name)).collect();
        let at = match alike.as_slice() {
            [only] => Some(*only),
            // One program before and one now: it is the same one, whatever it is called.
            [] if release.len() == 1 && yours.len() == 1 => Some(0),
            _ => None,
        };
        match at {
            Some(at) => {
                let kept = yours.remove(at);
                fs::rename(new.join(name), new.join(&kept))?;
                notes.push(trf("{} was saved under your name, {}.", &[&name, &kept]));
            }
            None if !yours.is_empty() => notes.push(trf(
                "Could not tell which file {} replaces, so it was added beside yours. Shortcuts to the old file still start the old version.",
                &[&name],
            )),
            None => {}
        }
    }
    Ok(notes)
}

/// Puts a checked download in place and notes the new version.
fn apply(data: &Path, id: &str, tag: &str, file: &Path, work: &Path, new: Option<&Options>) -> Result<(PathBuf, Vec<String>), String> {
    let mut dir = app_dir(data, id)?;
    let apps = tracked(data).ok_or(tr("github.json cannot be read"))?;
    let before = apps.iter().find(|a| a.id.eq_ignore_ascii_case(id)).cloned();
    // Choices count only the first time; an app already here stays where it is.
    let new = new.filter(|_| before.is_none() && !dir.exists());
    let mut entry = before.unwrap_or(Tracked { id: id.into(), tag: String::new(), dir: None, owned: false, links: Vec::new(), files: Vec::new() });
    if let Some(options) = new {
        check(data, id, options)?;
        let chosen = PathBuf::from(&options.dir);
        if chosen != dir {
            (entry.dir, entry.owned, dir) = (Some(chosen.clone()), true, chosen);
        }
    }
    let own = entry.dir.clone();
    // The folder may have changed since it was chosen.
    if entry.owned && dir.exists() {
        safe_location(&dir, data)?;
        measure(&dir, &mut 0, &mut 0)?;
    } else if own.is_some() && !entry.owned {
        may_track(&dir, data)?;
    }
    // One copy of what was there before is kept.
    if dir.exists() {
        let name = folder(id).ok_or("unusable id")?;
        let backup = data.join("app-backups").join(&name);
        // The new copy is made beside the last one, which is only replaced once it is whole.
        let fresh = data.join("app-backups").join(format!("{name}.new"));
        if fresh.exists() {
            fs::remove_dir_all(&fresh).map_err(|e| trf("An unfinished backup could not be removed: {}", &[&e]))?;
        }
        if let Err(e) = overlay(&dir, &fresh) {
            let _ = fs::remove_dir_all(&fresh);
            return Err(trf("Not backed up, so not updated: {}", &[&e]));
        }
        if backup.exists() {
            fs::remove_dir_all(&backup).map_err(|e| trf("The last backup could not be replaced: {}", &[&e]))?;
        }
        fs::rename(&fresh, &backup).map_err(|e| trf("The new backup could not be put in place: {}", &[&e]))?;
    }
    let (mut notes, files) = place(file, &dir, work, &entry.files)?;
    entry.files = files;
    if let Some(options) = new {
        if let Some((from, to)) = finish(&dir, id, options, &mut entry.links, &mut notes) {
            entry.files.iter_mut().filter(|f| **f == from).for_each(|f| f.clone_from(&to));
        }
    }
    entry.tag = tag.into();
    change(data, |apps| {
        apps.retain(|a| !a.id.eq_ignore_ascii_case(id));
        apps.push(entry);
        Ok(())
    })?;
    Ok((dir, notes))
}

/// A connection the other end drops part way is tried again, three more times.
const RETRY: [&str; 5] = ["--retry", "3", "--retry-delay", "2", "--retry-all-errors"];

pub(crate) fn download(asset: &Asset, to: &Path, stop: &AtomicBool, out: &mut impl FnMut(String)) -> Result<(), String> {
    let mut child = curl()?
        .args(RETRY)
        .args(["-f", "--max-filesize", &LIMIT.to_string(), "-o"])
        .arg(to)
        .args(["--", &asset.url])
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let status = loop {
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        let done = fs::metadata(to).map_or(0, |m| m.len());
        let text = trf("Downloading {}: {} of {} MB", &[&asset.name, &(done >> 20), &(asset.size >> 20)]);
        out(format!("{text}\n{}", progress_line(done, asset.size)));
        thread::sleep(Duration::from_millis(300));
    };
    if status.success() {
        return Ok(());
    }
    // With -sS it is one short line, so it cannot have filled the pipe.
    let mut said = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut pipe, &mut said);
    }
    Err(unfinished(&said))
}

fn unfinished(said: &str) -> String {
    match said.lines().map(str::trim).rfind(|l| !l.is_empty()) {
        Some(why) => trf("The download did not finish. {}", &[&why]),
        None => tr("The download did not finish."),
    }
}

pub(crate) fn sha256(file: &Path) -> Result<String, String> {
    let output = system32("certutil.exe")?.arg("-hashfile").arg(file).arg("SHA256").output().map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.replace(' ', "").to_ascii_lowercase())
        .find(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| tr("The file could not be checked."))
}

/// Says how far the file was checked; an error means it must not be used.
pub(crate) fn verify(asset: &Asset, file: &Path) -> Result<String, String> {
    if fs::metadata(file).map_err(|e| e.to_string())?.len() != asset.size {
        return Err(tr("The download is not the size GitHub gave."));
    }
    match &asset.sha256 {
        Some(expected) if sha256(file)? == *expected => Ok(tr("SHA-256 matches")),
        Some(_) => Err(tr("The download does not match GitHub's SHA-256. Nothing was installed.")),
        None => Ok(tr("GitHub gave no checksum; only the size was checked")),
    }
}

/// Copies `from` over `to`, leaving other files in `to` alone. Links are not followed.
fn overlay(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            overlay(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The files under `dir`, as paths from `root`.
fn files_under(root: &Path, dir: &Path, found: &mut Vec<String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files_under(root, &entry.path(), found)?;
        } else if let Ok(relative) = entry.path().strip_prefix(root) {
            found.push(relative.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

/// Takes out of `ready` what the last release put there and this one no longer has, so an
/// old library or plugin does not stay beside the newer program. Programs directly in the
/// folder stay, as a shortcut may start one.
fn remove_dropped(ready: &Path, before: &[String], now: &[String]) -> std::io::Result<()> {
    use std::path::Component;
    let now: std::collections::HashSet<String> = now.iter().map(|f| f.to_lowercase()).collect();
    for name in before.iter().filter(|f| !now.contains(&f.to_lowercase())) {
        let relative = Path::new(name);
        // The list is read from a file: only a path that stays inside the folder is used.
        if !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            continue;
        }
        let program = relative.components().count() == 1 && name.to_ascii_lowercase().ends_with(".exe");
        let file = ready.join(relative);
        if program || !file.is_file() {
            continue;
        }
        fs::remove_file(&file)?;
        // And the folders that held nothing else.
        for folder in file.ancestors().skip(1).take_while(|f| *f != ready) {
            if fs::remove_dir(folder).is_err() {
                break;
            }
        }
    }
    Ok(())
}

/// Puts the downloaded file into `dir`, unpacked if it is an archive. An update goes over a
/// copy of the old folder, so settings the app keeps there stay, and the old folder is only
/// replaced once the new one is complete.
fn place(file: &Path, dir: &Path, work: &Path, before: &[String]) -> Result<(Vec<String>, Vec<String>), String> {
    let io = |e: std::io::Error| e.to_string();
    let new = work.join("unpacked");
    fs::create_dir_all(&new).map_err(io)?;
    let name = file.file_name().ok_or("no file name")?;
    if name.to_string_lossy().to_ascii_lowercase().ends_with(".exe") {
        fs::copy(file, new.join(name)).map_err(io)?;
    } else {
        // tar refuses paths that leave the folder.
        let status = system32("tar.exe")?.arg("-xf").arg(file).arg("-C").arg(&new).status().map_err(io)?;
        if !status.success() {
            return Err(tr("The archive could not be unpacked."));
        }
    }
    // Many archives hold one folder named after the version; its content is the app.
    let entries: Vec<_> = fs::read_dir(&new).map_err(io)?.flatten().collect();
    let root = match entries.as_slice() {
        [] => return Err(tr("The archive is empty.")),
        [only] if only.file_type().map_err(io)?.is_dir() => only.path(),
        _ => new.clone(),
    };
    let notes = if dir.exists() { keep_names(&root, dir).map_err(io)? } else { Vec::new() };
    let mut files = Vec::new();
    files_under(&root, &root, &mut files).map_err(io)?;
    let ready = work.join("ready");
    if dir.exists() {
        overlay(dir, &ready).map_err(io)?;
        remove_dropped(&ready, before, &files).map_err(io)?;
    }
    overlay(&root, &ready).map_err(io)?;
    let old = work.join("old");
    if dir.exists() {
        // A scan of the files just copied can hold the folder for a moment. Windows' own reason
        // is kept, as an open Explorer or terminal window there stops this too.
        crate::tools::patiently(&[1, 2, 3], || fs::rename(dir, &old))
            .map_err(|e| format!("{} ({}: {e})", tr("Close the app, then press Run again."), dir.display()))?;
    }
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    swap_in(&ready, dir, &old, |from, to| fs::rename(from, to))?;
    Ok((notes, files))
}

/// Puts the new folder where the app is, or the old one back. When neither works, says
/// where the old one is.
fn swap_in(ready: &Path, dir: &Path, old: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>) -> Result<(), String> {
    rename(ready, dir).map_err(|e| {
        if old.exists() && rename(old, dir).is_err() {
            trf("{}. The old version could not be put back. It is in {}", &[&e, &old.display()])
        } else {
            e.to_string()
        }
    })
}

/// A work folder holding the only copy of an app that is not where it was.
fn keeps_the_only_copy(work: &Path, dir: &Path) -> bool {
    work.join("old").exists() && !dir.exists()
}

/// The program an installed app is started by: the only one, else the one named like the
/// repository.
fn main_name(dir: &Path, id: &str) -> Option<String> {
    let plain = |n: &str| n.to_ascii_lowercase().chars().filter(char::is_ascii_alphabetic).collect::<String>();
    let repo = plain(&format!("{}exe", id.rsplit('/').next().unwrap_or(id)));
    let found = programs(dir);
    match found.as_slice() {
        [only] => Some(only.clone()),
        _ => found.into_iter().find(|n| plain(n) == repo),
    }
}

/// The program of a tracked app, for its icon. Where no name settles it, the largest.
pub fn program(data: &Path, id: &str) -> Option<PathBuf> {
    if is_self(id) {
        return std::env::current_exe().ok();
    }
    tracked(data)?.iter().find(|a| a.id.eq_ignore_ascii_case(id))?;
    let dir = app_dir(data, id).ok()?;
    let name = main_name(&dir, id).or_else(|| programs(&dir).into_iter().max_by_key(|n| fs::metadata(dir.join(n)).map_or(0, |m| m.len())))?;
    Some(dir.join(name))
}

/// Gives the program of a new install its chosen name and makes the shortcuts. The app is
/// installed by now, so what fails here is only reported. Returns the rename, if one was made.
fn finish(dir: &Path, id: &str, options: &Options, links: &mut Vec<PathBuf>, notes: &mut Vec<String>) -> Option<(String, String)> {
    let Some(mut main) = main_name(dir, id) else {
        notes.push(tr("Could not tell which file is the program, so it was not renamed and has no shortcut."));
        return None;
    };
    let mut renamed = None;
    if !options.exe.is_empty() && options.exe != main {
        match fs::rename(dir.join(&main), dir.join(&options.exe)) {
            Ok(()) => {
                renamed = Some((main, options.exe.clone()));
                main = options.exe.clone();
            }
            Err(e) => notes.push(trf("{} was not renamed: {}", &[&main, &e])),
        }
    }
    let places = [(options.start_menu, crate::shortcuts::start_menu(), "Start menu"), (options.desktop, crate::shortcuts::desktop(), "desktop")];
    for (wanted, place, title) in places {
        if !wanted {
            continue;
        }
        let made = place
            .ok_or_else(|| trf("The {} folder was not found.", &[&title]))
            .map(|p| p.join(format!("{}.lnk", options.name)))
            .and_then(|link| crate::shortcuts::create(&link, &dir.join(&main)).map(|()| link));
        match made {
            Ok(link) => {
                links.push(link);
                notes.push(trf("Added to the {}.", &[&title]));
            }
            Err(error) => notes.push(error),
        }
    }
    renamed
}

/// Removes work folders that a crash left behind. One still holding the folder that was
/// being replaced is kept: it may be the only whole copy of that app.
fn clear_old_work(beside: &Path) {
    for entry in fs::read_dir(beside).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.strip_prefix(".pkgmngr-work-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        // A link is left alone: the type is the entry's own, not its target's.
        if ours && entry.file_type().is_ok_and(|t| t.is_dir()) && !entry.path().join("old").exists() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Installs, updates or removes one app; the text says what was done.
/// The release's file, checked, in `installers\owner_repo`. Nothing is installed.
fn fetch_installer(data: &Path, id: &str, stop: &AtomicBool, out: &mut impl FnMut(String)) -> Result<String, String> {
    pkgmngr_core::github::folder(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let found = latest(id, wants_pre(&pre_list(data).ok_or(tr(PRE_UNREADABLE))?, id))?;
    let asset = pick(&found.assets).ok_or(tr("This release has no portable Windows file (.zip, .7z or .exe)."))?;
    if !file_name_ok(&asset.name) {
        return Err(format!("The release's file name cannot be used: {:?}", asset.name));
    }
    crate::later::remove(data, "github", id);
    let dir = crate::later::folder(data, "github", id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Under its own name only once it is whole and checked.
    let part = dir.join(format!("{}.part", asset.name));
    let checked = download(asset, &part, stop, out).and_then(|()| verify(asset, &part));
    let file = dir.join(&asset.name);
    let done = checked.and_then(|checked| fs::rename(&part, &file).map(|()| checked).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&part);
    let checked = done?;
    let name = id.rsplit('/').next().unwrap_or(id).to_string();
    let saved = crate::later::Saved {
        source: "github".into(),
        id: id.into(),
        name,
        version: found.tag.clone(),
        file: asset.name.clone(),
        size: asset.size,
        sha256: sha256(&file)?,
    };
    crate::later::note(&dir, &saved).map_err(|e| e.to_string())?;
    Ok(trf("Downloaded {} {} ({}).\n{}", &[&id, &found.tag, &checked, &file.display()]))
}

/// `wanted` is the version the list offers: a download of it is used instead of the network.
pub fn run(
    data: &Path,
    action: Action,
    id: &str,
    wanted: &str,
    new: Option<&Options>,
    stop: &AtomicBool,
    mut out: impl FnMut(String),
) -> Result<String, String> {
    if action == Action::Download {
        return fetch_installer(data, id, stop, &mut out);
    }
    if is_self(id) {
        return crate::selfupdate::run(data, action, stop, out);
    }
    let dir = app_dir(data, id)?;
    let apps = tracked(data).ok_or(tr("github.json cannot be read"))?;
    if action == Action::Uninstall {
        let entry = apps.iter().find(|a| a.id.eq_ignore_ascii_case(id)).cloned();
        // A folder the user had before is theirs to keep.
        let own = entry.as_ref().is_some_and(|a| a.dir.is_some() && !a.owned);
        // A drive that cannot be read is not the same as a folder that is gone.
        let present = dir.try_exists().map_err(|e| trf("The folder cannot be checked, so nothing was done: {}", &[&e]))?;
        if !own && present {
            if entry.as_ref().is_some_and(|a| a.owned) {
                safe_location(&dir, data)?;
            }
            crate::leftovers::trash(&dir)?;
        }
        for link in entry.iter().flat_map(|a| &a.links).filter(|l| l.extension().is_some_and(|x| x == "lnk")) {
            // One the user has already deleted is fine.
            let _ = fs::remove_file(link);
        }
        change(data, |apps| {
            apps.retain(|a| !a.id.eq_ignore_ascii_case(id));
            Ok(())
        })?;
        return Ok(if own {
            trf("No longer tracked. Your folder was left as it is:\n{}", &[&dir.display()])
        } else if present {
            tr("Moved to the Recycle Bin.")
        } else {
            trf("The folder was not found, so nothing was moved to the Recycle Bin. No longer tracked:\n{}", &[&dir.display()])
        });
    }
    let saved = crate::later::find(data, "github", id).filter(|s| action == Action::Upgrade && s.version == wanted);
    let found = match &saved {
        Some(s) => {
            Release { tag: s.version.clone(), assets: vec![Asset { name: s.file.clone(), url: String::new(), size: s.size, sha256: Some(s.sha256.clone()) }] }
        }
        None => latest(id, wants_pre(&pre_list(data).ok_or(tr(PRE_UNREADABLE))?, id))?,
    };
    let asset = match &saved {
        Some(_) => &found.assets[0],
        None => pick(&found.assets).ok_or(tr("This release has no portable Windows file (.zip, .7z or .exe)."))?,
    };
    // Choices are checked before anything is downloaded.
    let new = new.filter(|_| !apps.iter().any(|a| a.id.eq_ignore_ascii_case(id)) && !dir.exists());
    if let Some(options) = new {
        check(data, id, options)?;
    }
    let dir = new.map_or(dir, |options| PathBuf::from(&options.dir));
    // The new folder is moved into place, which only works on the same drive.
    let beside = dir.parent().ok_or("unusable folder")?;
    if !file_name_ok(&asset.name) {
        return Err(format!("The release's file name cannot be used: {:?}", asset.name));
    }
    clear_old_work(beside);
    // A kept copy of an app is not written over: its folder's number is skipped.
    let mut number = u64::from(std::process::id());
    let work = loop {
        let work = beside.join(format!(".pkgmngr-work-{number}"));
        if !work.join("old").exists() {
            break work;
        }
        number += 1;
    };
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let file = work.join(&asset.name);
    let fetched = match &saved {
        Some(_) => fs::copy(crate::later::folder(data, "github", id).join(&asset.name), &file).map(drop).map_err(|e| e.to_string()),
        None => download(asset, &file, stop, &mut out),
    };
    let installed = fetched.and_then(|()| {
        let checked = verify(asset, &file)?;
        out(format!("{}: {checked}. Unpacking…", asset.name));
        let (_, notes) = apply(data, id, &found.tag, &file, &work, new)?;
        Ok((checked, notes))
    });
    if installed.is_ok() || !keeps_the_only_copy(&work, &dir) {
        let _ = fs::remove_dir_all(&work);
    }
    let (checked, notes) = installed?;
    crate::later::remove(data, "github", id);
    let mut said = trf("Installed {} {} ({}).\n{}", &[&id, &found.tag, &checked, &dir.display()]);
    for note in notes {
        said.push('\n');
        said.push_str(&note);
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        // One folder for all of these tests, so they do not crowd `test\\`.
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join(r"test\github").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zip(root: &Path, version: &str) -> PathBuf {
        let inside = root.join(format!("src{version}")).join(format!("tool-{version}"));
        fs::create_dir_all(&inside).unwrap();
        fs::write(inside.join("tool.txt"), version).unwrap();
        let file = root.join(format!("tool{version}.zip"));
        let status = system32("tar.exe")
            .unwrap()
            .arg("-a")
            .arg("-cf")
            .arg(&file)
            .arg("-C")
            .arg(inside.parent().unwrap())
            .arg(format!("tool-{version}"))
            .status()
            .unwrap();
        assert!(status.success());
        file
    }

    #[test]
    fn an_update_keeps_the_apps_own_files() {
        let root = fresh("update");
        let dir = root.join(r"apps\owner_tool");
        place(&zip(&root, "1"), &dir, &root.join("w1"), &[]).unwrap();
        assert_eq!(fs::read_to_string(dir.join("tool.txt")).unwrap(), "1", "the version folder is left out");
        fs::write(dir.join("settings.ini"), "mine").unwrap();
        place(&zip(&root, "2"), &dir, &root.join("w2"), &[]).unwrap();
        assert_eq!(fs::read_to_string(dir.join("tool.txt")).unwrap(), "2");
        assert_eq!(fs::read_to_string(dir.join("settings.ini")).unwrap(), "mine");
        fs::write(root.join("broken.zip"), "not a zip").unwrap();
        assert!(place(&root.join("broken.zip"), &dir, &root.join("w3"), &[]).is_err());
        assert_eq!(fs::read_to_string(dir.join("tool.txt")).unwrap(), "2");
    }

    #[test]
    fn an_update_keeps_the_name_shortcuts_point_at() {
        let root = fresh("exe");
        let exe = |name: &str, content: &str| {
            fs::write(root.join(name), content).unwrap();
            root.join(name)
        };
        let read = |file: PathBuf| fs::read_to_string(file).unwrap();
        // The version is in the name, and then the user renames it.
        for (number, yours) in ["tool-1.0.exe", "My Tool.exe"].into_iter().enumerate() {
            let dir = root.join(format!("app{number}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(yours), "old").unwrap();
            fs::write(dir.join("unins000.exe"), "keep").unwrap();
            let notes = place(&exe("tool-2.0.exe", "new"), &dir, &root.join(format!("w{number}")), &[]).unwrap();
            assert_eq!(read(dir.join(yours)), "new");
            assert!(!dir.join("tool-2.0.exe").exists());
            assert_eq!(read(dir.join("unins000.exe")), "keep");
            assert_eq!(notes.0.len(), 1);
        }
        // Two programs and neither alike: nothing of the user's is written over.
        let dir = root.join("unsure");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.exe"), "a").unwrap();
        fs::write(dir.join("b.exe"), "b").unwrap();
        place(&exe("tool-2.0.exe", "new"), &dir, &root.join("w9"), &[]).unwrap();
        assert_eq!((read(dir.join("a.exe")), read(dir.join("b.exe")), read(dir.join("tool-2.0.exe"))), ("a".into(), "b".into(), "new".into()));
    }

    #[test]
    fn a_copy_pkgmngr_installed_gives_way_to_your_folder() {
        let root = fresh("switch");
        let (data, own) = (root.join("data"), root.join("MyTool"));
        let copy = data.join(r"apps\owner_tool");
        for dir in [&copy, &own] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("tool.exe"), "x").unwrap();
        }
        let link = root.join("tool.lnk");
        fs::write(&link, "").unwrap();
        save(&data, &[Tracked { id: "owner/tool".into(), tag: "v1".into(), dir: None, owned: false, links: vec![link.clone()], files: Vec::new() }]).unwrap();

        assert_eq!(adopt(&data, "Owner/Tool", &own).unwrap(), Some(data.join("apps").join("Owner_Tool")));
        assert_eq!(app_dir(&data, "owner/tool").unwrap(), own);
        assert_eq!(list(&data, &Query::Installed).0.len(), 1);
        assert!(!link.exists() && copy.join("tool.exe").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_folder_is_not_said_to_be_in_the_recycle_bin() {
        let root = fresh("gone");
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        change(&data, |apps| {
            apps.push(Tracked { id: "owner/gone".into(), tag: "v1".into(), dir: None, owned: false, links: Vec::new(), files: Vec::new() });
            Ok(())
        })
        .unwrap();
        let said = run(&data, Action::Uninstall, "owner/gone", "", None, &AtomicBool::new(false), |_| {}).unwrap();
        assert!(said.starts_with("The folder was not found"), "{said}");
        assert_eq!(tracked(&data), Some(Vec::new()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_can_be_looked_at_changed_and_forgotten() {
        let root = fresh("places");
        let (data, first, second) = (root.join("data"), root.join("First"), root.join("Second"));
        fs::create_dir_all(&data).unwrap();
        for dir in [&first, &second] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("tool.exe"), "abc").unwrap();
        }
        let found = contents(&data, &first).unwrap();
        assert_eq!((found.programs, found.bytes), (vec!["tool.exe".to_string()], 3));
        assert!(contents(&data, &data).is_err());

        adopt(&data, "owner/tool", &first).unwrap();
        assert_eq!(adopt(&data, "owner/tool", &second).unwrap(), None, "the first was the user's own");
        let places = places(&data);
        assert_eq!((places.len(), places[0].own), (1, true));
        assert_eq!(places[0].dir, second.display().to_string());

        forget(&data, "Owner/Tool").unwrap();
        assert!(tracked(&data).unwrap().is_empty() && second.join("tool.exe").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_rollback_keeps_the_old_version() {
        let root = fresh("rollback");
        let (ready, dir, work) = (root.join("ready"), root.join("app"), root.join("work"));
        let old = work.join("old");
        fs::create_dir_all(&old).unwrap();
        let fail = |_: &Path, _: &Path| Err(std::io::Error::other("in use"));
        let error = swap_in(&ready, &dir, &old, fail).unwrap_err();
        assert!(error.contains(&old.display().to_string()), "{error}");
        assert!(keeps_the_only_copy(&work, &dir));
        // Put back: nothing to keep.
        fs::rename(&old, &dir).unwrap();
        assert!(!keeps_the_only_copy(&work, &dir));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_damaged_pre_release_list_is_not_written_over() {
        let data = fresh("pre");
        fs::write(data.join("github-pre.json"), "[\"owner/a\"").unwrap();
        assert!(set_prerelease(&data, "owner/b", true).is_err());
        assert_eq!(fs::read_to_string(data.join("github-pre.json")).unwrap(), "[\"owner/a\"");
        assert_eq!(list(&data, &Query::Updates).1, [tr(PRE_UNREADABLE)]);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn windows_curl_takes_the_retry_options() {
        assert!(curl().unwrap().args(RETRY).arg("--version").output().unwrap().status.success());
    }

    #[test]
    fn a_failed_download_says_why() {
        assert_eq!(unfinished("curl: (6) Could not resolve host\r\n"), "The download did not finish. curl: (6) Could not resolve host");
        assert_eq!(unfinished(""), "The download did not finish.");
    }

    #[test]
    fn a_folder_already_there_is_backed_up_updated_and_never_removed() {
        let root = fresh("own");
        let (data, own) = (root.join("data"), root.join("MyTool"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&own).unwrap();
        assert!(adopt(&data, "owner/tool", &own).is_err(), "no program in it");
        fs::write(own.join("tool-1.0.exe"), "old").unwrap();
        fs::write(own.join("settings.ini"), "mine").unwrap();
        adopt(&data, "owner/tool", &own).unwrap();
        assert_eq!(app_dir(&data, "owner/tool").unwrap(), own);
        assert_eq!(list(&data, &Query::Installed).0[0].version, UNKNOWN);

        let new = root.join("tool-2.0.exe");
        fs::write(&new, "new").unwrap();
        apply(&data, "owner/tool", "v2", &new, &root.join("work"), None).unwrap();
        assert_eq!(fs::read_to_string(own.join("tool-1.0.exe")).unwrap(), "new");
        assert!(!own.join("tool-2.0.exe").exists());
        assert_eq!(fs::read_to_string(own.join("settings.ini")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(data.join(r"app-backups\owner_tool\tool-1.0.exe")).unwrap(), "old");
        assert_eq!(list(&data, &Query::Installed).0[0].version, "v2");

        // The next update replaces the backup only once the new copy is whole.
        let newer = root.join("tool-3.0.exe");
        fs::write(&newer, "newer").unwrap();
        apply(&data, "owner/tool", "v3", &newer, &root.join("work-3"), None).unwrap();
        assert_eq!(fs::read_to_string(data.join(r"app-backups\owner_tool\tool-1.0.exe")).unwrap(), "new");
        assert!(!data.join(r"app-backups\owner_tool.new").exists(), "no half-made copy is left");

        run(&data, Action::Uninstall, "owner/tool", "", None, &AtomicBool::new(false), |_| {}).unwrap();
        assert!(own.join("tool-1.0.exe").is_file(), "the user's folder stays");
        assert_eq!(tracked(&data), Some(Vec::new()));
    }

    #[test]
    fn apps_tracked_at_the_same_time_are_all_listed() {
        let root = fresh("together");
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        let folders: Vec<PathBuf> = (0..8).map(|n| root.join(format!("app{n}"))).collect();
        for dir in &folders {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("tool.exe"), "x").unwrap();
        }
        thread::scope(|scope| {
            for (n, dir) in folders.iter().enumerate() {
                let data = &data;
                scope.spawn(move || adopt(data, &format!("owner/tool{n}"), dir).unwrap());
            }
        });
        assert_eq!(tracked(&data).unwrap().len(), folders.len());
    }

    #[test]
    fn a_releases_size_is_remembered_for_its_tag_only() {
        note_size("Owner/Sized", "v1", 10);
        note_size("owner/sized", "v2", 20);
        assert_eq!(size_of_release("owner/sized", "v2"), Some(20));
        assert_eq!(size_of_release("owner/sized", "v1"), None);
    }

    #[test]
    fn the_limit_is_said_once() {
        let mut errors = Vec::new();
        for error in [limit_message(Some(120), 0), limit_message(Some(60), 0), "owner/a is not on GitHub".into(), "owner/b is not on GitHub".into()] {
            say_once(&mut errors, error);
        }
        assert_eq!(errors.len(), 3, "{errors:?}");
    }

    #[test]
    fn pre_releases_are_wanted_by_id_in_any_case() {
        let ids = ["Owner/Tool".to_string()];
        assert!(wants_pre(&ids, "owner/tool"));
        assert!(!wants_pre(&ids, "owner/other"));
    }

    #[test]
    fn a_new_install_goes_where_chosen_under_the_chosen_name() {
        let root = fresh("new");
        let (data, chosen) = (root.join("data"), root.join(r"Apps\Tool"));
        fs::create_dir_all(&data).unwrap();
        let mut options = defaults(&data, "owner/tool").unwrap();
        assert_eq!((options.exe.as_str(), options.name.as_str()), ("tool.exe", "tool"));
        assert!(check(&data, "owner/tool", &options).is_ok(), "the usual place");
        (options.dir, options.start_menu) = (chosen.display().to_string(), false);

        let file = root.join("tool-1.0.exe");
        fs::write(&file, "new").unwrap();
        apply(&data, "owner/tool", "v1", &file, &root.join("work"), Some(&options)).unwrap();
        assert_eq!(fs::read_to_string(chosen.join("tool.exe")).unwrap(), "new");
        assert_eq!(app_dir(&data, "owner/tool").unwrap(), chosen);
        assert_eq!(program(&data, "owner/tool"), Some(chosen.join("tool.exe")));
        assert_eq!(program(&data, "owner/missing"), None);

        for (dir, exe, name) in [
            (root.clone(), "a.exe", "a"),
            (PathBuf::from(r"C:\Windows\x"), "a.exe", "a"),
            (root.join("b"), r"..\a.exe", "a"),
            (root.join("b"), "a.exe", r"a\b"),
            (root.join(r"b\..\c"), "a.exe", "a"),
        ] {
            let bad = Options { dir: dir.display().to_string(), exe: exe.into(), name: name.into(), ..Options::default() };
            assert!(check(&data, "owner/other", &bad).is_err(), "{bad:?}");
        }

        run(&data, Action::Uninstall, "owner/tool", "", None, &AtomicBool::new(false), |_| {}).unwrap();
        assert!(!chosen.exists(), "a folder PkgMngr made goes with the app");
    }

    #[test]
    fn a_shortcut_is_made_once_and_not_written_over() {
        let root = fresh("link");
        let (link, target) = (root.join("Tool.lnk"), root.join("tool.exe"));
        fs::write(&target, "x").unwrap();
        crate::shortcuts::create(&link, &target).unwrap();
        assert!(link.is_file());
        assert!(crate::shortcuts::create(&link, &target).is_err());
    }

    #[test]
    fn shared_folders_are_refused() {
        let data = fresh("guard");
        for name in ["SystemRoot", "ProgramFiles", "USERPROFILE", "APPDATA"] {
            let dir = PathBuf::from(std::env::var_os(name).unwrap());
            assert!(may_track(&dir, &data).is_err(), "{name}");
        }
        assert!(may_track(Path::new(r"C:\"), &data).is_err());
        assert!(may_track(data.parent().unwrap(), &data).is_err(), "holds the app's data");
    }

    #[test]
    fn an_update_drops_what_the_new_release_no_longer_has() {
        let root = fresh("dropped");
        let dir = root.join("app");
        for file in [r"plugins\old.dll", "old.dll", "kept.dll", "old.exe", "settings.ini"] {
            fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            fs::write(dir.join(file), "x").unwrap();
        }
        fs::write(root.join("outside.txt"), "x").unwrap();
        let before = [r"plugins\old.dll", "OLD.dll", "kept.dll", "old.exe", r"..\outside.txt"].map(String::from);
        let now = ["kept.dll"].map(String::from);
        remove_dropped(&dir, &before, &now).unwrap();
        assert!(!dir.join("plugins").exists() && !dir.join("old.dll").exists());
        assert!(dir.join("kept.dll").exists() && dir.join("settings.ini").exists(), "the user's own stay");
        assert!(dir.join("old.exe").exists(), "a shortcut may start it");
        assert!(root.join("outside.txt").exists());
    }

    #[test]
    fn old_work_folders_are_cleared() {
        let root = fresh("work");
        for folder in [r".pkgmngr-work-1\unpacked", r".pkgmngr-work-2\old", r".pkgmngr-work-mine", "Tool"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        clear_old_work(&root);
        assert!(!root.join(".pkgmngr-work-1").exists());
        assert!(root.join(".pkgmngr-work-2").exists(), "holds a replaced app");
        assert!(root.join(".pkgmngr-work-mine").exists() && root.join("Tool").exists());
    }

    #[test]
    fn a_wrong_download_is_refused() {
        let root = fresh("check");
        let file = root.join("a.exe");
        fs::write(&file, "abc").unwrap();
        let asset = |size, sha256: Option<&str>| Asset { name: "a.exe".into(), url: String::new(), size, sha256: sha256.map(String::from) };
        let right = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(verify(&asset(3, Some(right)), &file), Ok("SHA-256 matches".to_string()));
        assert!(verify(&asset(3, Some(&"0".repeat(64))), &file).is_err());
        assert!(verify(&asset(4, None), &file).is_err());
    }

    #[test]
    fn an_unreadable_list_is_not_written_over() {
        let root = fresh("list");
        assert_eq!(tracked(&root), Some(Vec::new()));
        fs::write(root.join("github.json"), "{broken").unwrap();
        assert_eq!(tracked(&root), None);
        assert!(run(&root, Action::Uninstall, "owner/tool", "", None, &AtomicBool::new(false), |_| {}).is_err());
    }

    /// Downloads a real release into `test\github\real` and removes it again:
    /// `cargo test -p pkgmngr real_install -- --ignored --nocapture`.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn real_install_and_uninstall() {
        let data = fresh("real");
        let stop = AtomicBool::new(false);
        let mut last = String::new();
        let done = run(&data, Action::Install, "sharkdp/bat", "", None, &stop, |text| last = text).unwrap();
        println!("{last}\n{done}");
        let dir = app_dir(&data, "sharkdp/bat").unwrap();
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            println!("  {} {}", entry.file_name().to_string_lossy(), entry.metadata().unwrap().len());
        }
        assert!(dir.join("bat.exe").is_file());
        println!("listed: {:?}", list(&data, &Query::Installed));
        println!("updates: {:?}", list(&data, &Query::Updates));
        println!("{}", run(&data, Action::Uninstall, "sharkdp/bat", "", None, &stop, |_| {}).unwrap());
        assert!(!dir.exists());
        assert_eq!(tracked(&data), Some(Vec::new()));
    }

    /// What a search offers: `cargo test -p pkgmngr probe_find -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_find() {
        for name in ["rufus", "ripgrep"] {
            let dir = fresh("find").join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(format!("{name}.exe")), "x").unwrap();
            let found = find(&dir).unwrap();
            println!("{}: {:?}", found.name, found.repos.iter().map(|r| (&r.id, r.stars)).collect::<Vec<_>>());
        }
    }

    /// Read-only look at the public pages: `cargo test -p pkgmngr probe_public -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks GitHub"]
    fn probe_public_tags() {
        let stable = public_tags("BurntSushi/ripgrep", false).expect("no stable tag");
        let recent = public_tags("SailHighSea/PkgMngr", true).expect("no feed tags");
        println!("{stable:?} {recent:?}");
    }

    /// Read-only look at a real release: `cargo test -p pkgmngr probe_github -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_github() {
        for id in ["BurntSushi/ripgrep", "sharkdp/bat", "pbatard/rufus"] {
            let found = latest(id, false).unwrap();
            println!("{id} {}: {:?}", found.tag, pick(&found.assets).map(|a| (&a.name, a.sha256.is_some())));
        }
    }
}
