//! What the window asks of the rest of PkgMngr. Nothing here knows how the window is drawn,
//! and everything that takes long is for the caller to put on its own thread.

use pkgmngr_core::i18n::{tr, trf};
use std::os::windows::process::CommandExt;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
};

use pkgmngr_core::{backup, developer, failure, genres, scoop, summary, tools::Tool, winget, Action, Package, Query};
use serde::{Deserialize, Serialize};

use crate::{
    admin, cache, collections, data, debug, drivers, github, history, icons, instance, leftovers, links, logos, meter, restart, selfupdate, settings, sizes,
    system, tools, unelevated,
};

/// Runs it here: the caller is already off the window's thread.
fn blocking<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    Ok(work())
}

pub static RUNNING: AtomicBool = AtomicBool::new(false);

pub static STOP: AtomicBool = AtomicBool::new(false);

/// Install folders noted before an uninstall, and the last search for leftovers.
pub static PLACES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub static LEFTOVERS: Mutex<Vec<leftovers::Leftover>> = Mutex::new(Vec::new());

/// The Cleanup tab's last scan, apart so that an uninstall cannot change what its rows mean.
pub static CLEANUP: Mutex<Vec<leftovers::Leftover>> = Mutex::new(Vec::new());

/// The last "Add to PkgMngr" link, until the page takes it.
pub static LINK: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub action: Action,
    pub id: String,
    pub source: String,
    /// Tell the installer to install for all users, after it refused to do otherwise.
    #[serde(default)]
    pub everyone: bool,
    #[serde(default)]
    pub name: Option<String>,
    /// The versions before and after, as the page shows them, for History.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    /// Close the app before this command and open it again after.
    #[serde(default)]
    pub reopen: bool,
    /// Where and how to install an app from GitHub.
    #[serde(default)]
    pub options: Option<github::Options>,
}

#[derive(Clone, Serialize)]
pub struct Event {
    /// "command", "screen" (all output of the command so far), "ok" or "fail".
    pub kind: &'static str,
    pub text: String,
    /// Position of the item in the list given to `execute`.
    pub index: usize,
    /// Only with "screen".
    pub summary: Option<summary::Summary>,
    /// Only with "fail": what went wrong, when more is known than the exit code.
    pub advice: Option<failure::Advice>,
}

pub struct Planned {
    /// An app from GitHub, which the app handles itself; `tool` and `args` then mean nothing.
    github: Option<(Action, String, Option<github::Options>)>,
    tool: Tool,
    args: Vec<String>,
    /// Installs Scoop itself; `args` is then empty.
    setup: bool,
    /// A Windows Update driver, by its update id; `tool` and `args` then mean nothing.
    driver: Option<String>,
    /// A downloaded installer to run: it, then the program and arguments that run it.
    local: Option<(crate::later::Saved, String, Vec<String>)>,
}

impl Planned {
    fn line(&self) -> String {
        if let Some((action, id, options)) = &self.github {
            // Not a program: PkgMngr does the work, so this only says what it will do.
            let verb = match action {
                Action::Install => "install",
                Action::Upgrade => "upgrade",
                Action::Uninstall => "uninstall",
                Action::Download => "download",
            };
            let mut args = vec![verb.to_string(), id.clone()];
            if let Some(o) = options.as_ref().filter(|_| *action == Action::Install) {
                args.extend(["--to".into(), o.dir.clone()]);
                if !o.exe.is_empty() {
                    args.extend(["--as".into(), o.exe.clone()]);
                }
                args.extend(o.start_menu.then(|| "--start-menu".to_string()));
                args.extend(o.desktop.then(|| "--desktop".to_string()));
            }
            return winget::command_line_for("github", &args);
        }
        if let Some(id) = &self.driver {
            // Not a program either: Windows Update's own interface does the work.
            return winget::command_line_for("windows-update", &["install".into(), id.clone()]);
        }
        if let Some((_, program, args)) = &self.local {
            return winget::command_line_for(&format!("& {}", winget::command_line_for("", std::slice::from_ref(program)).trim()), args);
        }
        if self.setup {
            return scoop::SETUP.into();
        }
        winget::command_line_for(self.tool.name(), &self.args)
    }
}

/// Where downloaded installers go, inside the data folder.
pub const INSTALLERS: &str = "installers";

pub fn plan(items: &[Item], data: Option<&std::path::Path>) -> Result<Vec<Planned>, String> {
    items
        .iter()
        .map(|i| {
            if i.source == "github" {
                pkgmngr_core::github::folder(&i.id).ok_or_else(|| format!("This id cannot be used: {:?}", i.id))?;
                return Ok(Planned {
                    github: Some((i.action, i.id.clone(), i.options.clone())),
                    tool: Tool::Winget,
                    args: Vec::new(),
                    setup: false,
                    driver: None,
                    local: None,
                });
            }
            if pkgmngr_core::drivers::from_windows(&i.source) {
                return match i.action {
                    Action::Upgrade if pkgmngr_core::drivers::install_script(&i.id).is_some() => {
                        Ok(Planned { github: None, tool: Tool::Winget, args: Vec::new(), setup: false, driver: Some(i.id.clone()), local: None })
                    }
                    _ => Err(format!("This id cannot be used: {:?}", i.id)),
                };
            }
            if i.source == "setup" {
                // Only this one thing can be set up this way; nothing from the UI reaches the script.
                return match (i.action, i.id.as_str()) {
                    (Action::Install, "scoop") => Ok(Planned { github: None, tool: Tool::Scoop, args: Vec::new(), setup: true, driver: None, local: None }),
                    _ => Err(format!("unknown setup: {}", i.id)),
                };
            }
            let tool = Tool::of(&i.source);
            let mut args = tool.action_args(i.action, &i.id, &i.source)?;
            if i.everyone && matches!(tool, Tool::Winget) && matches!(i.action, Action::Install | Action::Upgrade) {
                args.extend(["--custom".into(), "ALLUSERS=1".into()]);
            }
            // A download of the version on offer is installed from disk, network or not.
            if let (Action::Upgrade, "winget", Some(data)) = (i.action, i.source.as_str(), data) {
                if let Some((saved, program, args)) = saved_command(data, i) {
                    return Ok(Planned { github: None, tool, args: Vec::new(), setup: false, driver: None, local: Some((saved, program, args)) });
                }
            }
            if i.action == Action::Download {
                let data = data.ok_or(tr("There is no data folder."))?;
                let folder = match i.source.as_str() {
                    "winget" => crate::later::folder(data, &i.source, &i.id),
                    _ => data.join(INSTALLERS),
                };
                args.extend(["--download-directory".into(), folder.display().to_string()]);
                if i.source == "winget" && !i.to.is_empty() && !i.to.contains(' ') {
                    args.extend(["--version".into(), i.to.clone()]);
                }
            }
            Ok(Planned { github: None, tool, args, setup: false, driver: None, local: None })
        })
        .collect()
}

/// How to run the downloaded installer of exactly the version wanted, if it can be run
/// unattended.
fn saved_command(data: &std::path::Path, item: &Item) -> Option<(crate::later::Saved, String, Vec<String>)> {
    let saved = crate::later::find(data, "winget", &item.id).filter(|s| s.version == item.to)?;
    let folder = crate::later::folder(data, "winget", &item.id);
    let manifest = pkgmngr_core::later::manifest(&std::fs::read_to_string(yaml_in(&folder)?).ok()?);
    let (program, args) = pkgmngr_core::later::command(&manifest, &folder.join(&saved.file).display().to_string())?;
    let program = match program.as_str() {
        "msiexec" => admin::windows_dir()?.join(r"System32\msiexec.exe").display().to_string(),
        _ => program,
    };
    Some((saved, program, args))
}

fn yaml_in(folder: &std::path::Path) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("yaml")))
}

/// Notes what `winget download` left in the package's folder.
/// `false` when the installer is one PkgMngr cannot run itself; it is then not listed.
fn keep_download(data: &std::path::Path, item: &Item) -> Result<bool, String> {
    let folder = crate::later::folder(data, "winget", &item.id);
    let manifest = yaml_in(&folder).and_then(|p| std::fs::read_to_string(p).ok()).ok_or(tr("The download could not be kept."))?;
    let file = std::fs::read_dir(&folder)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| !["yaml", "json", "part"].iter().any(|x| e.path().extension().is_some_and(|y| y.eq_ignore_ascii_case(x))))
        .max_by_key(|e| e.metadata().map_or(0, |m| m.len()))
        .ok_or(tr("The download could not be kept."))?;
    let saved = crate::later::Saved {
        source: "winget".into(),
        id: item.id.clone(),
        name: item.name.clone().unwrap_or_else(|| item.id.clone()),
        // As the list writes it, so that the row is known again.
        version: if item.to.is_empty() { pkgmngr_core::later::manifest(&manifest).version } else { item.to.clone() },
        file: file.file_name().to_string_lossy().into_owned(),
        size: file.metadata().map_err(|e| e.to_string())?.len(),
        sha256: github::sha256(&file.path())?,
    };
    if pkgmngr_core::later::command(&pkgmngr_core::later::manifest(&manifest), &saved.file).is_none() {
        return Ok(false);
    }
    crate::later::note(&folder, &saved).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The downloads waiting to be installed.
pub fn saved_downloads() -> Vec<crate::later::Saved> {
    data_dir().map_or_else(Vec::new, |d| crate::later::list(&d))
}

pub fn remove_download(source: &str, id: &str) {
    if let Some(data) = data_dir() {
        crate::later::remove(&data, source, id);
    }
}

pub fn clear_downloads() {
    if let Some(data) = data_dir() {
        crate::later::clear(&data);
    }
}

/// The installer's log, read only from the folder winget writes them in.
pub fn installer_log(screen: &str) -> Option<String> {
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(r"Packages\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\LocalState\DiagOutputDir")
        .canonicalize()
        .ok()?;
    let file = PathBuf::from(failure::log_path(screen)?).canonicalize().ok()?;
    if !file.starts_with(folder) || std::fs::metadata(&file).ok()?.len() > 16 << 20 {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    // Windows Installer writes UTF-16 with a mark in front; others write bytes.
    Some(match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(wide) => String::from_utf16_lossy(&wide.as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes(*p)).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// Where an installed package's files are, to tell which running programs are its own.
pub fn folders_of(data: Option<&std::path::Path>, id: &str, name: &str, source: &str, installed: &[pkgmngr_core::leftovers::Installed]) -> Vec<PathBuf> {
    if source == "github" {
        return data.and_then(|data| github::app_dir(data, id).ok()).into_iter().collect();
    }
    leftovers::locations(&[leftovers::App { id: id.into(), name: name.into() }], installed)
}

/// Closes an app for its update and opens it again when dropped, however the update went.
pub struct Reopen(String);

impl Drop for Reopen {
    fn drop(&mut self) {
        // It was updated either way; an app that will not start again is opened by hand.
        let _ = restart::reopen(&self.0);
    }
}

#[derive(Deserialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub source: String,
}

/// The ids, of those about to be updated, whose app is open.
pub fn running_apps(apps: Vec<Candidate>) -> Result<Vec<String>, String> {
    let data = data_dir();
    blocking(move || {
        let installed = leftovers::installed();
        let apps: Vec<_> = apps
            .iter()
            // A driver is no app to close, though its name may match one.
            .filter(|a| !pkgmngr_core::drivers::from_windows(&a.source))
            // PkgMngr replaces itself while it runs.
            .filter(|a| !(a.source == "github" && pkgmngr_core::selfupdate::is_self(&a.id)))
            .map(|a| (a.id.clone(), folders_of(data.as_deref(), &a.id, &a.name, &a.source, &installed)))
            .collect();
        restart::open_now(&apps)
    })
    .map_err(|e| e.to_string())
}

/// The command lines `execute` would run, built by the same code.
pub fn preview(items: Vec<Item>) -> Result<Vec<String>, String> {
    Ok(plan(&items, data_dir().as_deref())?.iter().map(Planned::line).collect())
}

/// Runs one planned command and reports how it went.
/// `outcome` is left holding whether it worked, and what was said.
pub fn run_one(
    index: usize,
    item: &Item,
    planned: &Planned,
    data: Option<&std::path::Path>,
    events: &dyn Fn(Event),
    outcome: &RefCell<Option<(bool, String)>>,
) {
    let send = |kind, text: String| {
        if kind == "ok" || kind == "fail" {
            outcome.replace(Some((kind == "ok", text.clone())));
        }
        let summary = (kind == "screen").then(|| summary::summarize(&text));
        events(Event { kind, text, index, summary, advice: None });
    };
    if STOP.load(Ordering::SeqCst) {
        send("fail", tr("Skipped: stopped."));
        return;
    }
    send("command", planned.line());
    let _reopen = if item.reopen {
        let name = item.name.as_deref().unwrap_or(&item.id);
        let folders = folders_of(data, &item.id, name, &item.source, &leftovers::installed());
        send("screen", trf("Waiting for {} to close…", &[&name]));
        match restart::close(&item.id, &folders, &STOP) {
            Ok(open) => open.map(|(open, _)| Reopen(open)),
            Err(error) => {
                send("fail", error);
                return;
            }
        }
    } else {
        None
    };
    if let Some((action, id, options)) = &planned.github {
        let done = match data {
            Some(data) => github::run(data, *action, id, &item.to, options.as_ref(), &STOP, |text| send("screen", text)),
            None => Err(tr("There is no data folder.")),
        };
        match done {
            Ok(text) => send("ok", text),
            Err(error) => send("fail", error),
        }
        return;
    }
    if let Some(id) = &planned.driver {
        if !admin::is_elevated() {
            send("fail", tr("Installing Windows updates needs administrator rights. Restart PkgMngr as administrator."));
            return;
        }
        let mut screen = String::new();
        let done = drivers::install(id, &STOP, |text| {
            screen.clone_from(&text);
            send("screen", text);
        });
        match done {
            Ok(0) if screen.contains("Restart Windows to finish.") => send("ok", tr("Restart Windows to finish.")),
            Ok(0) => send("ok", tr("Succeeded.")),
            Ok(code) => {
                let said = screen.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
                send("fail", format!("Failed (exit {code:#010x}). {said}"));
            }
            Err(error) => send("fail", error),
        }
        return;
    }
    if let Some((saved, program, args)) = &planned.local {
        let file = data.map(|d| crate::later::folder(d, "winget", &item.id).join(&saved.file));
        if !file.is_some_and(|f| github::sha256(&f).is_ok_and(|h| h == saved.sha256)) {
            send("fail", tr("The downloaded file is damaged. Delete the download and try again."));
            return;
        }
        match crate::runner::stream(std::path::Path::new(program), args, &STOP, |text| send("screen", text)) {
            Ok(code) if pkgmngr_core::later::installed(code) => {
                if let Some(data) = data {
                    crate::later::remove(data, "winget", &item.id);
                }
                send("ok", if code == 0 { tr("Succeeded.") } else { tr("Restart Windows to finish.") });
            }
            Ok(code) => send("fail", format!("Failed (exit {code:#010x}).")),
            // ERROR_ELEVATION_REQUIRED
            Err(e) if e.raw_os_error() == Some(740) => {
                let advice = failure::Advice { text: "The installer needs administrator rights.", fix: Some(failure::Fix::Admin) };
                outcome.replace(Some((false, advice.text.to_string())));
                events(Event { kind: "fail", text: e.to_string(), index, summary: None, advice: Some(advice) });
            }
            Err(e) => send("fail", e.to_string()),
        }
        return;
    }
    let name = planned.tool.name();
    if planned.setup && admin::is_elevated() {
        send("fail", tr("Scoop's installer refuses to run as administrator. Start PkgMngr normally."));
        return;
    }
    let launch = if planned.setup { tools::scoop_setup() } else { tools::launch(planned.tool) };
    let Some(launch) = launch else {
        send("fail", trf("{} is not installed.", &[&name]));
        return;
    };
    // A file from an earlier try must not be taken for this one.
    if let (Action::Download, "winget", Some(data)) = (item.action, item.source.as_str(), data) {
        crate::later::remove(data, "winget", &item.id);
    }
    let mut screen = String::new();
    let mut show = |text: String| {
        screen.clone_from(&text);
        send("screen", text);
    };
    let mut finished = launch.stream(&planned.args, &STOP, &mut show);
    if matches!((planned.tool, &finished), (Tool::Winget, Ok(winget::USER_SCOPE_AS_ADMIN_EXIT))) {
        // winget's launch has no arguments of its own.
        if let Some(winget) = tools::winget_alias() {
            finished = unelevated::stream(&winget, &planned.args, &STOP, &mut show);
        }
    }
    match finished {
        // The installer's exit code says little; the installed script says it all.
        Ok(_) if planned.setup && tools::launch(Tool::Scoop).is_some() => send("ok", tr("Scoop is installed.")),
        Ok(code) if !planned.setup && planned.tool.succeeded(code, &screen) => match (item.action, item.source.as_str(), data) {
            (Action::Download, "winget", Some(data)) => match keep_download(data, item) {
                Ok(true) => send("ok", tr("Succeeded.")),
                Ok(false) => send("ok", tr("Downloaded, but this installer cannot be run offline: update it while online.")),
                Err(error) => send("fail", error),
            },
            _ => send("ok", tr("Succeeded.")),
        },
        Ok(_) if STOP.load(Ordering::SeqCst) => send(
            "fail",
            trf("Stopped {}. An install already handed to Windows (MSI or Store), or one running as administrator, carries on by itself.", &[&name]),
        ),
        Ok(code) => {
            let advice = failure::explain(code, &screen, &installer_log(&screen).unwrap_or_default());
            let text = format!("Failed (exit {code:#010x}).");
            outcome.replace(Some((false, advice.as_ref().map_or_else(|| text.clone(), |a| a.text.to_string()))));
            events(Event { kind: "fail", text, index, summary: None, advice });
        }
        Err(e) => send("fail", trf("Could not start {}: {}", &[&name, &e])),
    }
}

pub fn entry(item: &Item, ok: bool, note: String) -> pkgmngr_core::history::Entry {
    pkgmngr_core::history::Entry {
        time: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs()),
        action: item.action,
        id: item.id.clone(),
        name: item.name.clone().unwrap_or_else(|| item.id.clone()),
        source: item.source.clone(),
        from: item.from.clone(),
        to: item.to.clone(),
        ok,
        note: if ok { String::new() } else { note },
    }
}

/// What has been run, newest first.
pub fn run_history() -> Result<Vec<pkgmngr_core::history::Entry>, String> {
    let Some(data) = data_dir() else { return Ok(Vec::new()) };
    let mut list = history::load(&data.join("history.json"))?;
    list.reverse();
    Ok(list)
}

/// Opens a package's website, or what is new in it, in the browser. Says when there was
/// only the website to open.
pub fn open_page(id: String, source: String, news: bool) -> Result<Option<String>, String> {
    blocking(move || {
        let (url, asked_for) = match source.as_str() {
            "winget" => {
                winget::action_args(Action::Install, &id, "winget")?; // refuses an unusable id
                let program = tools::winget_path().ok_or(tr("winget was not found."))?;
                let shown = std::process::Command::new(program)
                    .args(["show", "--id", &id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
                    .creation_flags(tools::CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| e.to_string())?;
                pkgmngr_core::pages::from_show(&String::from_utf8_lossy(&shown.stdout), news).ok_or(tr("winget lists no website for this app."))?
            }
            _ => (pkgmngr_core::pages::page(&source, &id, news).ok_or(tr("There is no page for this package."))?, true),
        };
        open_url(&url)?;
        Ok((!asked_for).then(|| tr("No release notes listed, so the website was opened").to_string()))
    })
    .map_err(|e| e.to_string())?
}

fn open_url(url: &str) -> Result<(), String> {
    debug::note(|| format!("open {url}"));
    // Explorer starts the browser without administrator rights, but can mishandle an
    // address with a query, so Windows' own opener is used when there are none to drop.
    let opened = if admin::is_elevated() {
        tools::explorer()?.arg(url).spawn()
    } else {
        tools::system32("rundll32.exe")?.arg("url.dll,FileProtocolHandler").arg(url).spawn()
    };
    opened.map(drop).map_err(|e| e.to_string())
}

/// The day a pause of Windows Update ends, while one runs.
pub fn updates_paused_until() -> Option<String> {
    crate::pause::until()
}

/// Bytes of installers winget has left in the temporary folder.
pub fn temp_size() -> u64 {
    crate::temp::folder().map_or(0, |f| crate::temp::size(&f))
}

/// Removes those older than `days`; all of them for 0.
pub fn clear_temp(days: u64) {
    if let Some(folder) = crate::temp::folder() {
        crate::temp::clear(&folder, std::time::Duration::from_secs(days * 86400));
    }
}

pub fn online() -> bool {
    crate::online::online()
}

/// When the pause ends, to be kept so that it can be renewed.
pub fn pause_expiry() -> Option<String> {
    crate::pause::expiry()
}

/// Moves a pause kept until `kept` forward. `None` when it was resumed in Windows.
pub fn renew_pause(kept: &str) -> Result<Option<String>, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    if pkgmngr_core::pause::resumed_elsewhere(kept, pause_expiry().as_deref(), now) {
        return Ok(None);
    }
    if !admin::is_elevated() {
        return Err(tr("The Windows Update pause was not renewed. Restart PkgMngr as administrator."));
    }
    crate::pause::change(true)?;
    Ok(pause_expiry())
}

/// Pauses Windows Update until resumed, or resumes it.
pub fn pause_updates(paused: bool) -> Result<(), String> {
    if !admin::is_elevated() {
        return Err(tr("Pausing Windows Update needs administrator rights."));
    }
    crate::pause::change(paused)
}

/// Windows' own page, to check or change the pause there.
pub fn open_update_settings() -> Result<(), String> {
    open_url("ms-settings:windowsupdate")
}

/// Where Windows installs the driver updates it offers.
pub fn open_windows_update() -> Result<(), String> {
    open_url("ms-settings:windowsupdate-optionalupdates")
}

/// PkgMngr's own releases page, in the browser.
pub fn open_releases() -> Result<(), String> {
    open_url(&format!("https://github.com/{}/releases", pkgmngr_core::selfupdate::REPO))
}

pub fn clear_history() -> Result<(), String> {
    data_dir().map_or(Ok(()), |data| history::clear(&data.join("history.json")))
}

pub fn open_installers() -> Result<(), String> {
    let dir = data_dir().ok_or(tr("There is no data folder."))?.join(INSTALLERS);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// Turns the Debug setting on or off. Turning it on says where each tool was found.
pub fn set_debug(on: bool, echo: impl Fn(&str) + Send + 'static) {
    if !on {
        return debug::off();
    }
    let data = data_dir();
    debug::on(data.as_ref().map(|dir| dir.join("debug.log")), echo);
    let folder = data.map_or_else(|| "none".into(), |dir| dir.display().to_string());
    debug::note(|| format!("PkgMngr {}, administrator: {}, data: {folder}", version(), admin::is_elevated()));
    for tool in Tool::ALL {
        let found = tools::launch(tool).map_or_else(|| "not found".into(), |l| format!("{} {}", l.program.display(), l.prefix.join(" ")));
        debug::note(|| format!("{}: {found}", tool.name()));
    }
    debug::note(|| format!("PATH: {}", std::env::var("PATH").unwrap_or_default()));
}

/// Runs the commands one after another. A failure does not stop the ones after it.
pub fn execute(items: Vec<Item>, events: &dyn Fn(Event)) -> Result<(), String> {
    let data = data_dir();
    let commands = plan(&items, data.as_deref())?; // all checked before any runs
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(tr("Commands are already running."));
    }
    STOP.store(false, Ordering::SeqCst);
    let result = blocking(move || {
        for (index, planned) in commands.iter().enumerate() {
            let item = &items[index];
            // One skipped by Stop never ran, so it is not history.
            let stopped = STOP.load(Ordering::SeqCst);
            let outcome = RefCell::new(None);
            run_one(index, item, planned, data.as_deref(), events, &outcome);
            if let (false, Some(data), Some((ok, note))) = (stopped, &data, outcome.into_inner()) {
                if let Err(error) = history::record(&data.join("history.json"), entry(item, ok, note)) {
                    // Said under the command it belongs to; the command itself is not affected.
                    events(Event { kind: "screen", text: error, index, summary: None, advice: None });
                }
            }
        }
    })
    .map_err(|e| e.to_string());
    // A command may have updated one of the tools.
    tools::forget_versions();
    RUNNING.store(false, Ordering::SeqCst);
    result
}

/// A panic elsewhere cannot leave these lists half written.
pub fn lock<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(|e| e.into_inner())
}

/// Call before uninstalling: afterwards Windows no longer says where the program was.
pub fn note_places(apps: Vec<leftovers::App>) -> Result<(), String> {
    blocking(move || *lock(&PLACES) = leftovers::locations(&apps, &leftovers::installed())).map_err(|e| e.to_string())
}

pub fn find_leftovers(apps: Vec<leftovers::App>) -> Result<leftovers::Found, String> {
    blocking(move || {
        let known = lock(&PLACES).clone();
        let places = leftovers::Places::of_this_computer();
        let found = leftovers::scan(&apps, &known, &places, &leftovers::installed(), admin::is_elevated());
        *lock(&LEFTOVERS) = found.items.clone();
        found
    })
    .map_err(|e| e.to_string())
}

/// Closes an updated app and opens it again.
pub fn restart_app(app: leftovers::App) -> Result<String, String> {
    blocking(move || {
        let folders = leftovers::locations(std::slice::from_ref(&app), &leftovers::installed());
        restart::restart(&app.id, &folders)
    })
    .map_err(|e| e.to_string())?
}

/// Searches for an app by a typed name, when it was removed earlier or elsewhere.
pub fn find_leftovers_named(text: String) -> Result<leftovers::Found, String> {
    let id = pkgmngr_core::leftovers::typed_id(&text);
    find_leftovers(vec![leftovers::App { id, name: text.trim().into() }])
}

/// A ticked row. The path says what was ticked, in case a newer search has taken its place.
#[derive(Deserialize)]
pub struct Pick {
    pub index: usize,
    pub path: String,
}

/// The rows the picks mean, or nothing at all when the list is no longer the one ticked in.
pub fn picked<'a>(found: &'a [leftovers::Leftover], picks: &[Pick]) -> Result<Vec<(usize, &'a leftovers::Leftover)>, String> {
    picks
        .iter()
        .map(|p| found.get(p.index).filter(|l| l.path == p.path).map(|l| (p.index, l)))
        .collect::<Option<_>>()
        .ok_or_else(|| tr("The list has changed, so nothing was removed. Search again."))
}

/// Removes entries of the last search; `None` for each one that went.
pub fn remove_leftovers(picks: Vec<Pick>) -> Result<Vec<(usize, Option<String>)>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish."));
    }
    let backups = data_dir().ok_or("no folder for the backup")?.join("backups");
    blocking(move || {
        let found = lock(&LEFTOVERS);
        Ok(picked(&found, &picks)?.into_iter().map(|(i, item)| (i, leftovers::remove(item, &backups).err())).collect())
    })
    .map_err(|e| e.to_string())?
}

/// Shows a found folder in Explorer.
pub fn open_leftover(index: usize) -> Result<(), String> {
    show_folder(&lock(&LEFTOVERS), index)
}

pub fn show_folder(found: &[leftovers::Leftover], index: usize) -> Result<(), String> {
    let item = found.get(index).filter(|l| l.kind == "folder").ok_or("not a folder")?;
    tools::explorer()?.arg(&item.path).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn is_admin() -> bool {
    admin::is_elevated()
}

/// `data:` PNGs by package id, for the installed packages that have an icon.
/// A logo from the app maker's website, for one that is not installed.
pub fn web_logo(id: String) -> Result<Option<String>, String> {
    let Some(data) = data_dir() else { return Ok(None) };
    blocking(move || logos::logo(&id, &data)).map_err(|e| e.to_string())
}

pub fn data_info() -> Option<data::Contents> {
    data_dir().map(|dir| data::contents(&dir))
}

pub fn open_data_folder() -> Result<(), String> {
    let dir = data_dir().ok_or(tr("There is no data folder."))?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn app_icons(mut rows: Vec<icons::Row>) -> Result<std::collections::HashMap<String, String>, String> {
    let data = data_dir();
    blocking(move || {
        if let Some(data) = &data {
            for row in rows.iter_mut().filter(|r| r.source == "github") {
                row.program = github::program(data, &row.id);
            }
        }
        icons::for_rows(rows)
    })
    .map_err(|e| e.to_string())
}

/// The categories Search offers before anything is typed.
pub fn categories() -> &'static [genres::Genre] {
    genres::GENRES
}

/// All that winget has in one category.
pub fn browse(genre: String) -> Result<Vec<Package>, String> {
    let genre = genres::GENRES.iter().find(|g| g.id == genre).ok_or("no such category")?;
    blocking(move || tools::browse(genre)).map_err(|e| e.to_string())?
}

/// The download size of each update, where its source says.
pub fn update_sizes(rows: Vec<sizes::Row>) -> Result<Vec<Option<u64>>, String> {
    blocking(move || sizes::of(&rows)).map_err(|e| e.to_string())
}

pub fn system_info() -> system::Info {
    system::info()
}

/// (name, version) for every source; `None` when it is missing or does not answer.
pub fn versions() -> Result<Vec<(&'static str, Option<String>)>, String> {
    blocking(|| {
        let workers = Tool::ALL.map(|tool| (tool.name(), std::thread::spawn(move || tools::version(tool))));
        workers.map(|(name, worker)| (name, worker.join().ok().flatten())).to_vec()
    })
    .map_err(|e| e.to_string())
}

/// Starts an elevated copy and closes this one.
pub fn restart_as_admin() -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish, or stop them first."));
    }
    admin::start_elevated().map_err(|e| trf("Not restarted: {}", &[&e]))?;
    Ok(())
}

pub fn classify(apps: Vec<backup::App>) -> Vec<Option<backup::Info>> {
    apps.iter()
        .map(|a| {
            if developer(&a.source) {
                return Some(backup::Info { group: "mine", needed: None, bloat: false });
            }
            (!backup::add_on(&a.id)).then(|| backup::describe(&a.id, &a.name))
        })
        .collect()
}

pub fn compare_backup(apps: Vec<backup::App>, installed: Vec<Package>) -> backup::Comparison {
    backup::compare(&apps, &installed)
}

pub fn parse_commands(text: String) -> Vec<backup::Step> {
    backup::parse_commands(&text)
}

/// Keeps `seen.json`: every app listed as installed, so Cleanup knows the ones that went.
pub fn remember(dir: &std::path::Path, now: &[Package]) -> Vec<backup::App> {
    let file = dir.join("seen.json");
    let seen: Vec<backup::App> = if file.exists() {
        match collections::read(&file) {
            Some(seen) => seen,
            None => return Vec::new(), // unreadable: keep it as it is
        }
    } else {
        // The backups already say what was here.
        collections::backups(dir).into_iter().flat_map(|(_, b)| b.apps).filter(|a| !developer(&a.source)).collect()
    };
    let seen = pkgmngr_core::leftovers::remember(seen, now);
    // Losing this only means fewer apps are recognised later.
    let _ = collections::write(&file, &seen);
    seen
}

/// Looks for what every removed app left behind.
pub fn scan_cleanup() -> Result<Vec<leftovers::Leftover>, String> {
    let dir = data_dir().ok_or("no data folder")?;
    blocking(move || {
        let now = cache::load(&dir.join("installed.json")).unwrap_or_default();
        let seen = remember(&dir, &now);
        let places = leftovers::Places::of_this_computer();
        let mut gone: Vec<leftovers::App> =
            pkgmngr_core::leftovers::gone(&seen, &now).into_iter().map(|a| leftovers::App { id: a.id.clone(), name: a.name.clone() }).collect();
        // Removed before PkgMngr ever listed them: Windows still notes that they ran.
        let listed = |name: &str| now.iter().any(|p| pkgmngr_core::leftovers::key(&p.name) == pkgmngr_core::leftovers::key(name));
        gone.extend(leftovers::removed(&leftovers::ran_before(), &places).into_iter().filter(|a| !listed(&a.name)));
        let found = leftovers::cleanup(&gone, &places, &leftovers::installed(), admin::is_elevated());
        *lock(&CLEANUP) = found.clone();
        found
    })
    .map_err(|e| e.to_string())
}

/// Removes entries of the last Cleanup scan; `None` for each one that went.
pub fn clean_leftovers(picks: Vec<Pick>) -> Result<Vec<(usize, Option<String>)>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish."));
    }
    let backups = data_dir().ok_or("no folder for the backup")?.join("backups");
    blocking(move || {
        let found = lock(&CLEANUP);
        Ok(picked(&found, &picks)?.into_iter().map(|(i, item)| (i, leftovers::remove(item, &backups).err())).collect())
    })
    .map_err(|e| e.to_string())?
}

/// Shows a folder the Cleanup scan found.
pub fn open_cleanup(index: usize) -> Result<(), String> {
    show_folder(&lock(&CLEANUP), index)
}

pub fn data_file(name: &str) -> Result<PathBuf, String> {
    Ok(data_dir().ok_or("no folder for the file")?.join(name))
}

pub fn load_collections() -> Result<Vec<collections::Collection>, String> {
    let file = data_file("collections.json")?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    // Saving an empty list over a file that did not read would lose it.
    collections::read(&file).ok_or_else(|| trf("{} cannot be read", &[&file.display()]))
}

pub fn save_collections(lists: Vec<collections::Collection>) -> Result<(), String> {
    collections::write(&data_file("collections.json")?, &lists)
}

/// Saves beside the exe, or where the user says. `None` when the dialog is cancelled.
/// Returns the file and the drivers that could not be copied; `None` when the dialog is cancelled.
static STOP_BACKUP: AtomicBool = AtomicBool::new(false);

/// Ends a driver backup that is running; nothing of it is kept.
pub fn stop_backup() {
    STOP_BACKUP.store(true, Ordering::SeqCst);
}

/// Opens the folder with this file picked out.
pub fn show_file(file: &str) -> Result<(), String> {
    tools::explorer()?
        .raw_arg(format!("/select,\"{file}\"")) // a path holds no quotes
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[allow(clippy::too_many_arguments)] // one per choice on the page
pub fn save_backup(
    owner: isize,
    apps: Vec<backup::App>,
    chosen: Vec<pkgmngr_core::drivers::Driver>,
    created: String,
    part: String,
    level: pkgmngr_core::drivers::Level,
    choose: bool,
    progress: impl FnMut(drivers::Progress),
) -> Result<Option<(String, Vec<String>)>, String> {
    STOP_BACKUP.store(false, Ordering::SeqCst);
    if created.len() != 10 || !created.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("unusable date".into());
    }
    if !["", "mine", "windows", "drivers"].contains(&part.as_str()) {
        return Err("unusable part".into());
    }
    let name = collections::backup_name(&created, &part);
    let file = if choose {
        match blocking(move || collections::pick(owner, Some(&name))).map_err(|e| e.to_string())? {
            Some(file) => file,
            None => return Ok(None),
        }
    } else {
        data_file(&name)?
    };
    let mut backup = collections::Backup { kind: collections::KIND.into(), created, part, apps, drivers_folder: String::new(), drivers: Vec::new() };
    let mut failed = Vec::new();
    if !chosen.is_empty() {
        // The drivers first: the list is written only once their copies are complete.
        let beside = file.parent().ok_or("no folder for the backup")?;
        let done = drivers::back_up_here(&chosen, beside, &backup.created, level, &STOP_BACKUP, progress)?;
        (backup.drivers_folder, backup.drivers, failed) = (done.folder, done.saved, done.failed);
    }
    collections::write(&file, &backup)?;
    Ok(Some((file.display().to_string(), failed)))
}

#[derive(serde::Serialize)]
pub struct Saved {
    pub name: String,
    pub created: String,
    pub apps: usize,
    pub drivers: usize,
    /// As in the file: what was saved on its own.
    pub part: String,
    /// How many are not installed now; unknown before the installed list was ever read.
    pub missing: Option<usize>,
}

/// The backups kept beside the exe, newest first.
pub fn list_backups() -> Vec<Saved> {
    let Some(dir) = data_dir() else { return Vec::new() };
    let installed = cache::load(&dir.join("installed.json"));
    let missing = |apps: &[backup::App]| {
        installed.as_deref().map(|now| {
            let gone = backup::compare(apps, now);
            gone.install.len() + gone.by_hand.len()
        })
    };
    collections::backups(&dir)
        .into_iter()
        .map(|(name, b)| Saved { name, missing: missing(&b.apps), apps: b.apps.len(), drivers: b.drivers.len(), created: b.created, part: b.part })
        .collect()
}

/// To the Recycle Bin, and only a backup that is beside the exe.
pub fn delete_backup(name: String) -> Result<(), String> {
    let dir = data_dir().ok_or("no data folder")?;
    let file = collections::backup_in(&dir, &name)?;
    // Its drivers go with it, unless another backup there lists the same folder.
    let folder = collections::read_backup(&file).map(|b| b.drivers_folder).unwrap_or_default();
    let shared = collections::backups(&dir).iter().any(|(other, b)| *other != name && b.drivers_folder == folder);
    let folder = (folder.starts_with("drivers-") && pkgmngr_core::drivers::plain(&folder) && !shared).then(|| dir.join(folder));
    blocking(move || {
        leftovers::trash(&file)?;
        folder.filter(|f| f.is_dir()).map_or(Ok(()), |f| leftovers::trash(&f))
    })
    .map_err(|e| e.to_string())?
}

/// Opens the folder with the backup picked out.
pub fn show_backup(name: String) -> Result<(), String> {
    let file = collections::backup_in(&data_dir().ok_or("no data folder")?, &name)?;
    tools::explorer()?
        .raw_arg(format!("/select,\"{}\"", file.display())) // a path holds no quotes
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// A backup from beside the exe by its file name, or without one a file the user picks.
pub fn open_backup(owner: isize, name: Option<String>) -> Result<Option<(String, collections::Backup)>, String> {
    let file = match name {
        Some(name) if collections::is_backup_name(&name) => Some(data_file(&name)?),
        Some(_) => return Err("not a backup".into()),
        None => blocking(move || collections::pick(owner, None)).map_err(|e| e.to_string())?,
    };
    let Some(file) = file else { return Ok(None) };
    let backup = collections::read_backup(&file).ok_or_else(|| trf("{} is not a PkgMngr backup", &[&file.display()]))?;
    Ok(Some((file.display().to_string(), backup)))
}

pub fn list_drivers() -> Result<Vec<pkgmngr_core::drivers::Driver>, String> {
    drivers::list()
}

/// The drivers of the backup at `file`, checked against the folder beside it.
pub fn check_drivers(file: &str, folder: &str, saved: &[pkgmngr_core::drivers::Saved]) -> Vec<drivers::Found> {
    let installed = drivers::list().unwrap_or_default();
    let beside = std::path::Path::new(file).parent().unwrap_or(std::path::Path::new(""));
    drivers::check(beside, folder, saved, &installed)
}

pub fn export_collection(owner: isize, list: collections::Collection) -> Result<Option<String>, String> {
    let name: String = list.name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let file = blocking(move || collections::pick(owner, Some(&format!("{name}.json")))).map_err(|e| e.to_string())?;
    let Some(file) = file else { return Ok(None) };
    collections::write(&file, &list)?;
    Ok(Some(file.display().to_string()))
}

pub fn import_collection(owner: isize) -> Result<Option<collections::Collection>, String> {
    let file = blocking(move || collections::pick(owner, None)).map_err(|e| e.to_string())?;
    let Some(file) = file else { return Ok(None) };
    collections::read(&file).map(Some).ok_or_else(|| trf("{} is not a collection", &[&file.display()]))
}

pub fn to_query(kind: &str, text: String) -> Result<Query, String> {
    match kind {
        "search" => Ok(Query::Search(text)),
        "installed" => Ok(Query::Installed),
        "updates" => Ok(Query::Updates),
        "machine" => Ok(Query::Machine),
        _ => Err(format!("unknown list: {kind}")),
    }
}

/// The app's folder under %LOCALAPPDATA%, the same one earlier versions used.
fn local_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("com.pkgmngr.app"))
}

/// Beside the exe, or in the app's local folder when that cannot be written.
pub fn data_dir() -> Option<PathBuf> {
    data::portable_dir().or_else(local_dir)
}

pub fn cache_file(query: &Query) -> Option<PathBuf> {
    let name = match query {
        Query::Search(_) => return None,
        Query::Installed => "installed.json",
        Query::Updates => "updates.json",
        Query::Machine => "machine.json",
    };
    Some(data_dir()?.join(name))
}

pub fn cached(kind: String) -> Option<Vec<Package>> {
    let mut packages = cache::load(&cache_file(&to_query(&kind, String::new()).ok()?)?)?;
    packages.retain(|p| p.available.is_none() || selfupdate::still_wanted(p));
    if kind == "installed" {
        selfupdate::put_first(&mut packages);
    }
    Some(packages)
}

pub fn query(kind: String, text: String, off: Vec<String>, mut answered: impl FnMut(tools::Answered)) -> Result<tools::Listing, String> {
    let query = to_query(&kind, text)?;
    if let Query::Search(_) = query {
        winget::args(&query)?; // reports an unusable search text
    }
    let file = cache_file(&query);
    let data = data_dir();
    let dir = data.clone().filter(|_| matches!(query, Query::Installed));
    blocking(move || {
        // The last list, and when it was saved, to notice what has gone since.
        let last = file.as_ref().filter(|_| dir.is_some()).and_then(|file| {
            let saved = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
            Some((cache::load(file)?, saved.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
        });
        let mut managers = Vec::new();
        // GitHub is asked beside the package managers, not after them.
        let github = data.clone().map(|data| {
            let query = query.clone();
            std::thread::spawn(move || github::list(&data, &query))
        });
        // Windows Update is slow to answer, so it is asked beside the others too.
        let on = |name: &str| !off.iter().any(|o| o == name);
        let wanted = matches!(query, Query::Updates) && (on(pkgmngr_core::drivers::SOURCE) || on(pkgmngr_core::drivers::SECURITY));
        let offered = wanted.then(|| std::thread::spawn(drivers::offers));
        let mut listing = tools::list(&query, &off, |source| {
            managers.push(source.source);
            answered(source);
        });
        if let Some(data) = &data {
            let (packages, errors) = match github.map(std::thread::JoinHandle::join) {
                Some(Ok(found)) => found,
                _ => (Vec::new(), vec![tr("GitHub apps could not be listed.").to_string()]),
            };
            listing.packages.extend(packages);
            listing.errors.extend(errors);
            match query {
                Query::Updates => listing.packages.extend(selfupdate::check(data)),
                Query::Installed => selfupdate::put_first(&mut listing.packages),
                _ => {}
            }
        }
        match offered.map(std::thread::JoinHandle::join) {
            Some(Ok(Ok(found))) => listing.packages.extend(found.into_iter().filter(|p| !off.contains(&p.source))),
            Some(Ok(Err(error))) => listing.errors.push(error),
            Some(Err(_)) => listing.errors.push(tr("Windows Update could not be searched.")),
            None => {}
        }
        // A partial list would hide a source's packages at the next start.
        if let Some(file) = file.filter(|_| listing.errors.is_empty()) {
            // A cache that cannot be written only costs the instant start next time.
            let _ = cache::save(&file, &listing.packages);
        }
        if let Some(dir) = dir.filter(|_| listing.errors.is_empty()) {
            remember(&dir, &listing.packages);
            if let Some((before, since)) = &last {
                note_removed(&dir.join("history.json"), before, &listing.packages, &managers, *since);
            }
        }
        listing
    })
    .map_err(|e| e.to_string())
}

/// Puts apps removed by other means on the History page.
pub fn note_removed(file: &std::path::Path, before: &[Package], now: &[Package], managers: &[&str], since: u64) {
    let Ok(done) = history::load(file) else { return };
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    for entry in pkgmngr_core::history::removed_outside(before, now, managers, &done, since, time) {
        debug::note(|| format!("gone since the last list: {}", entry.id));
        if let Err(error) = history::record(file, entry) {
            debug::note(|| error);
        }
    }
}

/// Shows the folder of an app installed from GitHub, where it is started from.
pub fn open_github(id: String) -> Result<(), String> {
    // PkgMngr is wherever it is run from.
    let dir = if pkgmngr_core::selfupdate::is_self(&id) {
        std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("unusable folder")?.into()
    } else {
        github::app_dir(&data_dir().ok_or("no data folder")?, &id)?
    };
    if !dir.is_dir() {
        return Err(tr("It is not installed."));
    }
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// What is known about a newer PkgMngr, and where this one is.
pub fn self_status() -> selfupdate::Status {
    selfupdate::status()
}

/// Starts the exe again, which after an update is the new one, and closes this copy.
pub fn restart_self() -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish, or stop them first."));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg("--restart").spawn().map_err(|e| trf("Not restarted: {}", &[&e]))?;
    Ok(())
}

/// Asks for the folder of an app the user already has; `None` when cancelled.
pub fn pick_app_folder(owner: isize) -> Result<Option<String>, String> {
    let data = data_dir().ok_or("no data folder")?;
    blocking(move || {
        let Some(dir) = collections::pick_folder(owner) else { return Ok(None) };
        github::may_track(&dir, &data)?;
        Ok(Some(dir.display().to_string()))
    })
    .map_err(|e| e.to_string())?
}

/// Asks for a folder and suggests where its program comes from; `None` when cancelled.
pub fn find_repo(owner: isize) -> Result<Option<github::Found>, String> {
    let data = data_dir().ok_or("no data folder")?;
    blocking(move || {
        let Some(dir) = collections::pick_folder(owner) else { return Ok(None) };
        github::may_track(&dir, &data)?;
        github::find(&dir).map(Some)
    })
    .map_err(|e| e.to_string())?
}

pub fn tracked_apps() -> Vec<github::Place> {
    data_dir().map(|dir| github::places(&dir)).unwrap_or_default()
}

pub fn forget_app(id: String) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish."));
    }
    github::forget(&data_dir().ok_or("no data folder")?, &id)
}

pub fn check_folder(path: String) -> Result<github::Contents, String> {
    let data = data_dir().ok_or("no data folder")?;
    blocking(move || github::contents(&data, std::path::Path::new(&path))).map_err(|e| e.to_string())?
}

/// Tracks a chosen folder. It is checked again here, not taken on trust from the page.
pub fn track_app(id: String, path: String) -> Result<Option<std::path::PathBuf>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(tr("Wait for the commands to finish."));
    }
    let data = data_dir().ok_or("no data folder")?;
    blocking(move || github::adopt(&data, &id, std::path::Path::new(&path))).map_err(|e| e.to_string())?
}

pub fn prereleases() -> Vec<String> {
    data_dir().map(|dir| github::prereleases(&dir)).unwrap_or_default()
}

pub fn set_prerelease(id: String, on: bool) -> Result<(), String> {
    github::set_prerelease(&data_dir().ok_or("no data folder")?, &id, on)
}

/// What the install popup starts with.
pub fn install_defaults(id: String) -> Result<github::Options, String> {
    github::defaults(&data_dir().ok_or("no data folder")?, &id)
}

/// So the popup can say what is wrong before anything is downloaded.
pub fn check_install(id: String, options: github::Options) -> Result<(), String> {
    github::check(&data_dir().ok_or("no data folder")?, &id, &options)
}

/// The folder to make the app's folder in; `None` when cancelled.
pub fn pick_location(owner: isize) -> Result<Option<String>, String> {
    blocking(move || collections::pick_folder(owner).map(|dir| dir.display().to_string())).map_err(|e| e.to_string())
}

pub fn usage() -> Result<meter::Usage, String> {
    blocking(meter::usage).map_err(|e| e.to_string())
}

/// Which package managers were found.
pub fn sources() -> Vec<(&'static str, bool)> {
    // Windows Update is always there; it is off until turned on.
    let windows = [pkgmngr_core::drivers::SOURCE, pkgmngr_core::drivers::SECURITY].map(|name| (name, true));
    Tool::ALL.iter().map(|&t| (t.name(), tools::launch(t).is_some())).chain(windows).collect()
}

pub fn settings_file() -> Option<PathBuf> {
    Some(data_dir()?.join("settings.json"))
}

pub fn load_settings() -> Result<Option<settings::Settings>, String> {
    // Earlier builds kept the file in the local app folder; it moves on the next save.
    let old = || settings::load(&local_dir()?.join("settings.json")).ok().flatten();
    let Some(file) = settings_file() else { return Ok(old()) };
    Ok(settings::load(&file)?.or_else(old))
}

pub fn save_settings(settings: settings::Settings) -> Result<(), String> {
    let file = settings_file().ok_or("no settings folder")?;
    settings::save(&file, &settings).map_err(|e| e.to_string())
}

pub fn version() -> String {
    selfupdate::version()
}

/// The repository a link asked for; empty when the link was not understood.
pub fn take_link() -> Option<String> {
    lock(&LINK).take().map(|link| pkgmngr_core::link::repo(&link).unwrap_or_default())
}

/// Whether Windows opens `pkgmngr://` links with this exe.
pub fn set_links(on: bool) -> Result<(), String> {
    links::register(links::KEY, &std::env::current_exe().map_err(|e| e.to_string())?, on)
}

/// What a second copy does before it leaves: passes its link on, or has the window shown.
pub fn hand_over(link: Option<&str>, hidden: bool) {
    let message = link.unwrap_or(if hidden { "ping" } else { "show" });
    // The other copy may still be starting, so it is given a moment to listen.
    let taken = (0..30).any(|_| {
        links::forward(&links::pipe_name(), message) || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            false
        }
    });
    // One run as administrator cannot be reached from a normal one.
    if !taken && !hidden {
        instance::say_already_running();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_from_an_older_list_removes_nothing() {
        let row =
            |path: &str| leftovers::Leftover { app: "A".into(), kind: "folder", path: path.into(), size: None, sure: false, note: String::new(), admin: false };
        let found = [row(r"C:\a"), row(r"C:\b")];
        let pick = |index, path: &str| Pick { index, path: path.into() };
        assert_eq!(picked(&found, &[pick(1, r"C:\b")]).unwrap()[0].0, 1);
        // One row that no longer matches refuses the lot.
        assert!(picked(&found, &[pick(0, r"C:\a"), pick(1, r"C:\gone")]).is_err());
        assert!(picked(&found, &[pick(2, r"C:\a")]).is_err());
    }
}
