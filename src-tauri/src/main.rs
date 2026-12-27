#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod admin;
mod cache;
mod collections;
mod data;
mod debug;
mod github;
mod history;
mod icons;
mod instance;
mod leftovers;
mod links;
mod logos;
mod meter;
mod restart;
mod runner;
mod selfupdate;
mod settings;
mod shortcuts;
mod sizes;
mod system;
mod tools;
mod tray;
mod unelevated;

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
use tauri::{
    ipc::Channel,
    window::{Effect, EffectsBuilder},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, Theme, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows::core::Interface;

static RUNNING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// Closing the window hides it; the page says so once it has read the settings.
static TO_TRAY: AtomicBool = AtomicBool::new(false);
/// The window is in the tray.
static AWAY: AtomicBool = AtomicBool::new(false);
/// Set until "Close to tray" has been chosen: closing then has the page ask.
static ASK_TRAY: AtomicBool = AtomicBool::new(false);
/// Install folders noted before an uninstall, and the last search for leftovers.
static PLACES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static LEFTOVERS: Mutex<Vec<leftovers::Leftover>> = Mutex::new(Vec::new());
/// The Cleanup tab's last scan, apart so that an uninstall cannot change what its rows mean.
static CLEANUP: Mutex<Vec<leftovers::Leftover>> = Mutex::new(Vec::new());

/// The last "Add to PkgMngr" link, until the page takes it.
static LINK: Mutex<Option<String>> = Mutex::new(None);

#[derive(Deserialize)]
struct Item {
    action: Action,
    id: String,
    source: String,
    /// Tell the installer to install for all users, after it refused to do otherwise.
    #[serde(default)]
    everyone: bool,
    #[serde(default)]
    name: Option<String>,
    /// The versions before and after, as the page shows them, for History.
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
    /// Close the app before this command and open it again after.
    #[serde(default)]
    reopen: bool,
    /// Where and how to install an app from GitHub.
    #[serde(default)]
    options: Option<github::Options>,
}

#[derive(Clone, Serialize)]
struct Event {
    /// "command", "screen" (all output of the command so far), "ok" or "fail".
    kind: &'static str,
    text: String,
    /// Position of the item in the list given to `execute`.
    index: usize,
    /// Only with "screen".
    summary: Option<summary::Summary>,
    /// Only with "fail": what went wrong, when more is known than the exit code.
    advice: Option<failure::Advice>,
}

struct Planned {
    /// An app from GitHub, which the app handles itself; `tool` and `args` then mean nothing.
    github: Option<(Action, String, Option<github::Options>)>,
    tool: Tool,
    args: Vec<String>,
    /// Installs Scoop itself; `args` is then empty.
    setup: bool,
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
        if self.setup {
            return scoop::SETUP.into();
        }
        winget::command_line_for(self.tool.name(), &self.args)
    }
}

/// Where downloaded installers go, inside the data folder.
const INSTALLERS: &str = "installers";

fn plan(items: &[Item], data: Option<&std::path::Path>) -> Result<Vec<Planned>, String> {
    items
        .iter()
        .map(|i| {
            if i.source == "github" {
                pkgmngr_core::github::folder(&i.id).ok_or_else(|| format!("This id cannot be used: {:?}", i.id))?;
                return Ok(Planned { github: Some((i.action, i.id.clone(), i.options.clone())), tool: Tool::Winget, args: Vec::new(), setup: false });
            }
            if i.source == "setup" {
                // Only this one thing can be set up this way; nothing from the UI reaches the script.
                return match (i.action, i.id.as_str()) {
                    (Action::Install, "scoop") => Ok(Planned { github: None, tool: Tool::Scoop, args: Vec::new(), setup: true }),
                    _ => Err(format!("unknown setup: {}", i.id)),
                };
            }
            let tool = Tool::of(&i.source);
            let mut args = tool.action_args(i.action, &i.id, &i.source)?;
            if i.everyone && matches!(tool, Tool::Winget) && matches!(i.action, Action::Install | Action::Upgrade) {
                args.extend(["--custom".into(), "ALLUSERS=1".into()]);
            }
            if i.action == Action::Download {
                let folder = data.ok_or("There is no data folder.")?.join(INSTALLERS);
                args.extend(["--download-directory".into(), folder.display().to_string()]);
            }
            Ok(Planned { github: None, tool, args, setup: false })
        })
        .collect()
}

/// The installer's log, read only from the folder winget writes them in.
fn installer_log(screen: &str) -> Option<String> {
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
fn folders_of(data: Option<&std::path::Path>, id: &str, name: &str, source: &str, installed: &[pkgmngr_core::leftovers::Installed]) -> Vec<PathBuf> {
    if source == "github" {
        return data.and_then(|data| github::app_dir(data, id).ok()).into_iter().collect();
    }
    leftovers::locations(&[leftovers::App { id: id.into(), name: name.into() }], installed)
}

/// Closes an app for its update and opens it again when dropped, however the update went.
struct Reopen(String);

impl Drop for Reopen {
    fn drop(&mut self) {
        // It was updated either way; an app that will not start again is opened by hand.
        let _ = restart::reopen(&self.0);
    }
}

#[derive(Deserialize)]
struct Candidate {
    id: String,
    name: String,
    source: String,
}

/// The ids, of those about to be updated, whose app is open.
#[tauri::command]
async fn running_apps(app: AppHandle, apps: Vec<Candidate>) -> Result<Vec<String>, String> {
    let data = data_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let installed = leftovers::installed();
        let apps: Vec<_> = apps
            .iter()
            // PkgMngr replaces itself while it runs.
            .filter(|a| !(a.source == "github" && pkgmngr_core::selfupdate::is_self(&a.id)))
            .map(|a| (a.id.clone(), folders_of(data.as_deref(), &a.id, &a.name, &a.source, &installed)))
            .collect();
        restart::open_now(&apps)
    })
    .await
    .map_err(|e| e.to_string())
}

/// The command lines `execute` would run, built by the same code.
#[tauri::command]
fn preview(app: AppHandle, items: Vec<Item>) -> Result<Vec<String>, String> {
    Ok(plan(&items, data_dir(&app).as_deref())?.iter().map(Planned::line).collect())
}

/// Runs one planned command and reports how it went.
/// `outcome` is left holding whether it worked, and what was said.
fn run_one(index: usize, item: &Item, planned: &Planned, data: Option<&std::path::Path>, events: &Channel<Event>, outcome: &RefCell<Option<(bool, String)>>) {
    let send = |kind, text: String| {
        if kind == "ok" || kind == "fail" {
            outcome.replace(Some((kind == "ok", text.clone())));
        }
        // A closed window only loses the display; the commands carry on.
        let summary = (kind == "screen").then(|| summary::summarize(&text));
        let _ = events.send(Event { kind, text, index, summary, advice: None });
    };
    if STOP.load(Ordering::SeqCst) {
        send("fail", "Skipped: stopped.".into());
        return;
    }
    send("command", planned.line());
    let _reopen = if item.reopen {
        let name = item.name.as_deref().unwrap_or(&item.id);
        let folders = folders_of(data, &item.id, name, &item.source, &leftovers::installed());
        send("screen", format!("Waiting for {name} to close…"));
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
            Some(data) => github::run(data, *action, id, options.as_ref(), &STOP, |text| send("screen", text)),
            None => Err("There is no data folder.".into()),
        };
        match done {
            Ok(text) => send("ok", text),
            Err(error) => send("fail", error),
        }
        return;
    }
    let name = planned.tool.name();
    if planned.setup && admin::is_elevated() {
        send("fail", "Scoop's installer refuses to run as administrator. Start PkgMngr normally.".into());
        return;
    }
    let launch = if planned.setup { tools::scoop_setup() } else { tools::launch(planned.tool) };
    let Some(launch) = launch else {
        send("fail", format!("{name} is not installed."));
        return;
    };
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
        Ok(_) if planned.setup && tools::launch(Tool::Scoop).is_some() => send("ok", "Scoop is installed.".into()),
        Ok(code) if !planned.setup && planned.tool.succeeded(code, &screen) => send("ok", "Succeeded.".into()),
        Ok(_) if STOP.load(Ordering::SeqCst) => {
            send("fail", format!("Stopped {name}. An install already handed to Windows (MSI or Store), or one running as administrator, carries on by itself."))
        }
        Ok(code) => {
            let advice = failure::explain(&screen, &installer_log(&screen).unwrap_or_default());
            let text = format!("Failed (exit {code:#010x}).");
            outcome.replace(Some((false, advice.as_ref().map_or_else(|| text.clone(), |a| a.text.to_string()))));
            let _ = events.send(Event { kind: "fail", text, index, summary: None, advice });
        }
        Err(e) => send("fail", format!("Could not start {name}: {e}")),
    }
}

fn entry(item: &Item, ok: bool, note: String) -> pkgmngr_core::history::Entry {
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
#[tauri::command(async)]
fn run_history(app: AppHandle) -> Result<Vec<pkgmngr_core::history::Entry>, String> {
    let Some(data) = data_dir(&app) else { return Ok(Vec::new()) };
    let mut list = history::load(&data.join("history.json"))?;
    list.reverse();
    Ok(list)
}

/// Opens a package's website, or what is new in it, in the browser. Says when there was
/// only the website to open.
#[tauri::command]
async fn open_page(id: String, source: String, news: bool) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (url, asked_for) = match source.as_str() {
            "winget" => {
                winget::action_args(Action::Install, &id, "winget")?; // refuses an unusable id
                let program = tools::winget_path().ok_or("winget was not found.")?;
                let shown = std::process::Command::new(program)
                    .args(["show", "--id", &id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
                    .creation_flags(tools::CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| e.to_string())?;
                pkgmngr_core::pages::from_show(&String::from_utf8_lossy(&shown.stdout), news).ok_or("winget lists no website for this app.")?
            }
            _ => (pkgmngr_core::pages::page(&source, &id, news).ok_or("There is no page for this package.")?, true),
        };
        debug::note(|| format!("open {url}"));
        // Explorer starts the browser without administrator rights, but can mishandle an
        // address with a query, so Windows' own opener is used when there are none to drop.
        let opened = if admin::is_elevated() {
            tools::explorer()?.arg(&url).spawn()
        } else {
            tools::system32("rundll32.exe")?.arg("url.dll,FileProtocolHandler").arg(&url).spawn()
        };
        opened.map_err(|e| e.to_string())?;
        Ok((!asked_for).then(|| "No release notes listed, so the website was opened".to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn clear_history(app: AppHandle) -> Result<(), String> {
    data_dir(&app).map_or(Ok(()), |data| history::clear(&data.join("history.json")))
}

#[tauri::command]
fn open_installers(app: AppHandle) -> Result<(), String> {
    let dir = data_dir(&app).ok_or("There is no data folder.")?.join(INSTALLERS);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// Turns the Debug setting on or off. Turning it on says where each tool was found.
#[tauri::command(async)]
fn set_debug(app: AppHandle, on: bool) {
    if !on {
        return debug::off();
    }
    let data = data_dir(&app);
    let page = app.clone();
    // A page that has gone only misses the line; the file still has it.
    debug::on(data.as_ref().map(|dir| dir.join("debug.log")), move |line| drop(page.emit("debug", line)));
    let folder = data.map_or_else(|| "none".into(), |dir| dir.display().to_string());
    debug::note(|| format!("PkgMngr {}, administrator: {}, data: {folder}", version(), admin::is_elevated()));
    for tool in Tool::ALL {
        let found = tools::launch(tool).map_or_else(|| "not found".into(), |l| format!("{} {}", l.program.display(), l.prefix.join(" ")));
        debug::note(|| format!("{}: {found}", tool.name()));
    }
    debug::note(|| format!("PATH: {}", std::env::var("PATH").unwrap_or_default()));
}

/// Runs the commands one after another. A failure does not stop the ones after it.
#[tauri::command]
async fn execute(app: AppHandle, items: Vec<Item>, events: Channel<Event>) -> Result<(), String> {
    let data = data_dir(&app);
    let commands = plan(&items, data.as_deref())?; // all checked before any runs
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Commands are already running.".into());
    }
    STOP.store(false, Ordering::SeqCst);
    let result = tauri::async_runtime::spawn_blocking(move || {
        for (index, planned) in commands.iter().enumerate() {
            let item = &items[index];
            // One skipped by Stop never ran, so it is not history.
            let stopped = STOP.load(Ordering::SeqCst);
            let outcome = RefCell::new(None);
            run_one(index, item, planned, data.as_deref(), &events, &outcome);
            if let (false, Some(data), Some((ok, note))) = (stopped, &data, outcome.into_inner()) {
                if let Err(error) = history::record(&data.join("history.json"), entry(item, ok, note)) {
                    // Said under the command it belongs to; the command itself is not affected.
                    let _ = events.send(Event { kind: "screen", text: error, index, summary: None, advice: None });
                }
            }
        }
    })
    .await
    .map_err(|e| e.to_string());
    // A command may have updated one of the tools.
    tools::forget_versions();
    RUNNING.store(false, Ordering::SeqCst);
    result
}

/// A panic elsewhere cannot leave these lists half written.
fn lock<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(|e| e.into_inner())
}

/// Call before uninstalling: afterwards Windows no longer says where the program was.
#[tauri::command]
async fn note_places(apps: Vec<leftovers::App>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || *lock(&PLACES) = leftovers::locations(&apps, &leftovers::installed())).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn find_leftovers(apps: Vec<leftovers::App>) -> Result<leftovers::Found, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = lock(&PLACES).clone();
        let places = leftovers::Places::of_this_computer();
        let found = leftovers::scan(&apps, &known, &places, &leftovers::installed(), admin::is_elevated());
        *lock(&LEFTOVERS) = found.items.clone();
        found
    })
    .await
    .map_err(|e| e.to_string())
}

/// Closes an updated app and opens it again.
#[tauri::command]
async fn restart_app(app: leftovers::App) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folders = leftovers::locations(std::slice::from_ref(&app), &leftovers::installed());
        restart::restart(&app.id, &folders)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Searches for an app by a typed name, when it was removed earlier or elsewhere.
#[tauri::command]
async fn find_leftovers_named(text: String) -> Result<leftovers::Found, String> {
    let id = pkgmngr_core::leftovers::typed_id(&text);
    find_leftovers(vec![leftovers::App { id, name: text.trim().into() }]).await
}

/// A ticked row. The path says what was ticked, in case a newer search has taken its place.
#[derive(Deserialize)]
struct Pick {
    index: usize,
    path: String,
}

/// The rows the picks mean, or nothing at all when the list is no longer the one ticked in.
fn picked<'a>(found: &'a [leftovers::Leftover], picks: &[Pick]) -> Result<Vec<(usize, &'a leftovers::Leftover)>, String> {
    picks
        .iter()
        .map(|p| found.get(p.index).filter(|l| l.path == p.path).map(|l| (p.index, l)))
        .collect::<Option<_>>()
        .ok_or_else(|| "The list has changed, so nothing was removed. Search again.".into())
}

/// Removes entries of the last search; `None` for each one that went.
#[tauri::command]
async fn remove_leftovers(app: AppHandle, picks: Vec<Pick>) -> Result<Vec<(usize, Option<String>)>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish.".into());
    }
    let backups = data_dir(&app).ok_or("no folder for the backup")?.join("backups");
    tauri::async_runtime::spawn_blocking(move || {
        let found = lock(&LEFTOVERS);
        Ok(picked(&found, &picks)?.into_iter().map(|(i, item)| (i, leftovers::remove(item, &backups).err())).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Shows a found folder in Explorer.
#[tauri::command]
fn open_leftover(index: usize) -> Result<(), String> {
    show_folder(&lock(&LEFTOVERS), index)
}

fn show_folder(found: &[leftovers::Leftover], index: usize) -> Result<(), String> {
    let item = found.get(index).filter(|l| l.kind == "folder").ok_or("not a folder")?;
    tools::explorer()?.arg(&item.path).spawn().map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn is_admin() -> bool {
    admin::is_elevated()
}

/// `data:` PNGs by package id, for the installed packages that have an icon.
/// A logo from the app maker's website, for one that is not installed.
#[tauri::command]
async fn web_logo(app: AppHandle, id: String) -> Result<Option<String>, String> {
    let Some(data) = data_dir(&app) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || logos::logo(&id, &data)).await.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn data_info(app: AppHandle) -> Option<data::Contents> {
    data_dir(&app).map(|dir| data::contents(&dir))
}

#[tauri::command]
fn open_data_folder(app: AppHandle) -> Result<(), String> {
    let dir = data_dir(&app).ok_or("There is no data folder.")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
async fn app_icons(app: AppHandle, mut rows: Vec<icons::Row>) -> Result<std::collections::HashMap<String, String>, String> {
    let data = data_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(data) = &data {
            for row in rows.iter_mut().filter(|r| r.source == "github") {
                row.program = github::program(data, &row.id);
            }
        }
        icons::for_rows(rows)
    })
    .await
    .map_err(|e| e.to_string())
}

/// The categories Search offers before anything is typed.
#[tauri::command]
fn categories() -> &'static [genres::Genre] {
    genres::GENRES
}

/// All that winget has in one category.
#[tauri::command]
async fn browse(genre: String) -> Result<Vec<Package>, String> {
    let genre = genres::GENRES.iter().find(|g| g.id == genre).ok_or("no such category")?;
    tauri::async_runtime::spawn_blocking(move || tools::browse(genre)).await.map_err(|e| e.to_string())?
}

/// The download size of each update, where its source says.
#[tauri::command]
async fn update_sizes(rows: Vec<sizes::Row>) -> Result<Vec<Option<u64>>, String> {
    tauri::async_runtime::spawn_blocking(move || sizes::of(&rows)).await.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn system_info() -> system::Info {
    system::info()
}

/// (name, version) for every source; `None` when it is missing or does not answer.
#[tauri::command]
async fn versions() -> Result<Vec<(&'static str, Option<String>)>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let workers = Tool::ALL.map(|tool| (tool.name(), std::thread::spawn(move || tools::version(tool))));
        workers.map(|(name, worker)| (name, worker.join().ok().flatten())).to_vec()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Starts an elevated copy and closes this one.
#[tauri::command]
async fn restart_as_admin(app: AppHandle) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish, or stop them first.".into());
    }
    admin::start_elevated().map_err(|e| format!("Not restarted: {e}"))?;
    quit(&app);
    Ok(())
}

/// The acrylic backdrop takes its tint from the window theme.
#[tauri::command]
fn set_theme(window: WebviewWindow, dark: Option<bool>) -> Result<(), String> {
    let theme = dark.map(|dark| if dark { Theme::Dark } else { Theme::Light });
    window.set_theme(theme).map_err(|e| e.to_string())
}

/// The Windows backdrop behind the window.
#[tauri::command]
fn set_material(window: WebviewWindow, material: &str) -> Result<(), String> {
    let effect = match material {
        "solid" => None,
        "acrylic" => Some(Effect::Acrylic),
        "mica" => Some(Effect::Mica),
        "micaalt" => Some(Effect::Tabbed),
        _ => return Err(format!("unknown material: {material}")),
    };
    // One backdrop at a time: the old one would otherwise stay on top.
    window.set_effects(None).map_err(|e| e.to_string())?;
    match effect {
        Some(effect) => window.set_effects(EffectsBuilder::new().effect(effect).build()).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
fn classify(apps: Vec<backup::App>) -> Vec<Option<backup::Info>> {
    apps.iter()
        .map(|a| {
            if developer(&a.source) {
                return Some(backup::Info { group: "mine", needed: None, bloat: false });
            }
            (!backup::add_on(&a.id)).then(|| backup::describe(&a.id, &a.name))
        })
        .collect()
}

#[tauri::command]
fn compare_backup(apps: Vec<backup::App>, installed: Vec<Package>) -> backup::Comparison {
    backup::compare(&apps, &installed)
}

#[tauri::command]
fn parse_commands(text: String) -> Vec<backup::Step> {
    backup::parse_commands(&text)
}

/// Keeps `seen.json`: every app listed as installed, so Cleanup knows the ones that went.
fn remember(dir: &std::path::Path, now: &[Package]) -> Vec<backup::App> {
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
#[tauri::command]
async fn scan_cleanup(app: AppHandle) -> Result<Vec<leftovers::Leftover>, String> {
    let dir = data_dir(&app).ok_or("no data folder")?;
    tauri::async_runtime::spawn_blocking(move || {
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
    .await
    .map_err(|e| e.to_string())
}

/// Removes entries of the last Cleanup scan; `None` for each one that went.
#[tauri::command]
async fn clean_leftovers(app: AppHandle, picks: Vec<Pick>) -> Result<Vec<(usize, Option<String>)>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish.".into());
    }
    let backups = data_dir(&app).ok_or("no folder for the backup")?.join("backups");
    tauri::async_runtime::spawn_blocking(move || {
        let found = lock(&CLEANUP);
        Ok(picked(&found, &picks)?.into_iter().map(|(i, item)| (i, leftovers::remove(item, &backups).err())).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Shows a folder the Cleanup scan found.
#[tauri::command]
fn open_cleanup(index: usize) -> Result<(), String> {
    show_folder(&lock(&CLEANUP), index)
}

fn data_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    Ok(data_dir(app).ok_or("no folder for the file")?.join(name))
}

#[tauri::command(async)]
fn load_collections(app: AppHandle) -> Result<Vec<collections::Collection>, String> {
    let file = data_file(&app, "collections.json")?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    // Saving an empty list over a file that did not read would lose it.
    collections::read(&file).ok_or_else(|| format!("{} cannot be read", file.display()))
}

#[tauri::command]
fn save_collections(app: AppHandle, lists: Vec<collections::Collection>) -> Result<(), String> {
    collections::write(&data_file(&app, "collections.json")?, &lists)
}

fn owner(window: &WebviewWindow) -> Result<isize, String> {
    Ok(window.hwnd().map_err(|e| e.to_string())?.0 as isize)
}

/// Saves beside the exe, or where the user says. `None` when the dialog is cancelled.
#[tauri::command]
async fn save_backup(app: AppHandle, window: WebviewWindow, apps: Vec<backup::App>, created: String, choose: bool) -> Result<Option<String>, String> {
    if created.len() != 10 || !created.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("unusable date".into());
    }
    let name = format!("backup-{created}.json");
    let file = if choose {
        let owner = owner(&window)?;
        match tauri::async_runtime::spawn_blocking(move || collections::pick(owner, Some(&name))).await.map_err(|e| e.to_string())? {
            Some(file) => file,
            None => return Ok(None),
        }
    } else {
        data_file(&app, &name)?
    };
    let backup = collections::Backup { kind: collections::KIND.into(), created, apps };
    collections::write(&file, &backup)?;
    Ok(Some(file.display().to_string()))
}

#[derive(serde::Serialize)]
struct Saved {
    name: String,
    created: String,
    apps: usize,
    /// How many are not installed now; unknown before the installed list was ever read.
    missing: Option<usize>,
}

/// The backups kept beside the exe, newest first.
#[tauri::command(async)]
fn list_backups(app: AppHandle) -> Vec<Saved> {
    let Some(dir) = data_dir(&app) else { return Vec::new() };
    let installed = cache::load(&dir.join("installed.json"));
    let missing = |apps: &[backup::App]| {
        installed.as_deref().map(|now| {
            let gone = backup::compare(apps, now);
            gone.install.len() + gone.by_hand.len()
        })
    };
    collections::backups(&dir).into_iter().map(|(name, b)| Saved { name, missing: missing(&b.apps), created: b.created, apps: b.apps.len() }).collect()
}

/// To the Recycle Bin, and only a backup that is beside the exe.
#[tauri::command]
async fn delete_backup(app: AppHandle, name: String) -> Result<(), String> {
    let file = collections::backup_in(&data_dir(&app).ok_or("no data folder")?, &name)?;
    tauri::async_runtime::spawn_blocking(move || leftovers::trash(&file)).await.map_err(|e| e.to_string())?
}

/// Opens the folder with the backup picked out.
#[tauri::command]
fn show_backup(app: AppHandle, name: String) -> Result<(), String> {
    let file = collections::backup_in(&data_dir(&app).ok_or("no data folder")?, &name)?;
    tools::explorer()?
        .raw_arg(format!("/select,\"{}\"", file.display())) // a path holds no quotes
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// A backup from beside the exe by its file name, or without one a file the user picks.
#[tauri::command]
async fn open_backup(app: AppHandle, window: WebviewWindow, name: Option<String>) -> Result<Option<(String, collections::Backup)>, String> {
    let file = match name {
        Some(name) if collections::is_backup_name(&name) => Some(data_file(&app, &name)?),
        Some(_) => return Err("not a backup".into()),
        None => {
            let owner = owner(&window)?;
            tauri::async_runtime::spawn_blocking(move || collections::pick(owner, None)).await.map_err(|e| e.to_string())?
        }
    };
    let Some(file) = file else { return Ok(None) };
    let backup = collections::read_backup(&file).ok_or_else(|| format!("{} is not a PkgMngr backup", file.display()))?;
    Ok(Some((file.display().to_string(), backup)))
}

#[tauri::command]
async fn export_collection(window: WebviewWindow, list: collections::Collection) -> Result<Option<String>, String> {
    let owner = owner(&window)?;
    let name: String = list.name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let file = tauri::async_runtime::spawn_blocking(move || collections::pick(owner, Some(&format!("{name}.json")))).await.map_err(|e| e.to_string())?;
    let Some(file) = file else { return Ok(None) };
    collections::write(&file, &list)?;
    Ok(Some(file.display().to_string()))
}

#[tauri::command]
async fn import_collection(window: WebviewWindow) -> Result<Option<collections::Collection>, String> {
    let owner = owner(&window)?;
    let file = tauri::async_runtime::spawn_blocking(move || collections::pick(owner, None)).await.map_err(|e| e.to_string())?;
    let Some(file) = file else { return Ok(None) };
    collections::read(&file).map(Some).ok_or_else(|| format!("{} is not a collection", file.display()))
}

fn to_query(kind: &str, text: String) -> Result<Query, String> {
    match kind {
        "search" => Ok(Query::Search(text)),
        "installed" => Ok(Query::Installed),
        "updates" => Ok(Query::Updates),
        "machine" => Ok(Query::Machine),
        _ => Err(format!("unknown list: {kind}")),
    }
}

/// Beside the exe, or in the app's local folder when that cannot be written.
fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    data::portable_dir().or_else(|| app.path().app_local_data_dir().ok())
}

fn cache_file(app: &AppHandle, query: &Query) -> Option<PathBuf> {
    let name = match query {
        Query::Search(_) => return None,
        Query::Installed => "installed.json",
        Query::Updates => "updates.json",
        Query::Machine => "machine.json",
    };
    Some(data_dir(app)?.join(name))
}

#[tauri::command(async)]
fn cached(app: AppHandle, kind: String) -> Option<Vec<Package>> {
    let mut packages = cache::load(&cache_file(&app, &to_query(&kind, String::new()).ok()?)?)?;
    packages.retain(|p| p.available.is_none() || selfupdate::still_wanted(p));
    if kind == "installed" {
        selfupdate::put_first(&mut packages);
    }
    Some(packages)
}

#[tauri::command]
async fn query(app: AppHandle, kind: String, text: String, off: Vec<String>, answered: Channel<tools::Answered>) -> Result<tools::Listing, String> {
    let query = to_query(&kind, text)?;
    if let Query::Search(_) = query {
        winget::args(&query)?; // reports an unusable search text
    }
    let file = cache_file(&app, &query);
    let data = data_dir(&app);
    let dir = data.clone().filter(|_| matches!(query, Query::Installed));
    tauri::async_runtime::spawn_blocking(move || {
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
        let mut listing = tools::list(&query, &off, |source| {
            managers.push(source.source);
            // A page that has gone only misses the early rows.
            let _ = answered.send(source);
        });
        if let Some(data) = &data {
            let (packages, errors) = match github.map(std::thread::JoinHandle::join) {
                Some(Ok(found)) => found,
                _ => (Vec::new(), vec!["GitHub apps could not be listed.".to_string()]),
            };
            listing.packages.extend(packages);
            listing.errors.extend(errors);
            match query {
                Query::Updates => listing.packages.extend(selfupdate::check(data)),
                Query::Installed => selfupdate::put_first(&mut listing.packages),
                _ => {}
            }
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
    .await
    .map_err(|e| e.to_string())
}

/// Puts apps removed by other means on the History page.
fn note_removed(file: &std::path::Path, before: &[Package], now: &[Package], managers: &[&str], since: u64) {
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
#[tauri::command]
fn open_github(app: AppHandle, id: String) -> Result<(), String> {
    // PkgMngr is wherever it is run from.
    let dir = if pkgmngr_core::selfupdate::is_self(&id) {
        std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("unusable folder")?.into()
    } else {
        github::app_dir(&data_dir(&app).ok_or("no data folder")?, &id)?
    };
    if !dir.is_dir() {
        return Err("It is not installed.".into());
    }
    tools::explorer()?.arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

/// What is known about a newer PkgMngr, and where this one is.
#[tauri::command(async)]
fn self_status() -> selfupdate::Status {
    selfupdate::status()
}

/// Starts the exe again, which after an update is the new one, and closes this copy.
#[tauri::command]
fn restart_self(app: AppHandle) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish, or stop them first.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg("--restart").spawn().map_err(|e| format!("Not restarted: {e}"))?;
    quit(&app);
    Ok(())
}

/// Asks for the folder of an app the user already has; `None` when cancelled.
#[tauri::command]
async fn pick_app_folder(app: AppHandle, window: WebviewWindow) -> Result<Option<String>, String> {
    let data = data_dir(&app).ok_or("no data folder")?;
    let owner = owner(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = collections::pick_folder(owner) else { return Ok(None) };
        github::may_track(&dir, &data)?;
        Ok(Some(dir.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for a folder and suggests where its program comes from; `None` when cancelled.
#[tauri::command]
async fn find_repo(app: AppHandle, window: WebviewWindow) -> Result<Option<github::Found>, String> {
    let data = data_dir(&app).ok_or("no data folder")?;
    let owner = owner(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = collections::pick_folder(owner) else { return Ok(None) };
        github::may_track(&dir, &data)?;
        github::find(&dir).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn tracked_apps(app: AppHandle) -> Vec<github::Place> {
    data_dir(&app).map(|dir| github::places(&dir)).unwrap_or_default()
}

#[tauri::command]
fn forget_app(app: AppHandle, id: String) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish.".into());
    }
    github::forget(&data_dir(&app).ok_or("no data folder")?, &id)
}

#[tauri::command]
async fn check_folder(app: AppHandle, path: String) -> Result<github::Contents, String> {
    let data = data_dir(&app).ok_or("no data folder")?;
    tauri::async_runtime::spawn_blocking(move || github::contents(&data, std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}

/// Tracks a chosen folder. It is checked again here, not taken on trust from the page.
#[tauri::command]
async fn track_app(app: AppHandle, id: String, path: String) -> Result<Option<std::path::PathBuf>, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("Wait for the commands to finish.".into());
    }
    let data = data_dir(&app).ok_or("no data folder")?;
    tauri::async_runtime::spawn_blocking(move || github::adopt(&data, &id, std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}

#[tauri::command(async)]
fn prereleases(app: AppHandle) -> Vec<String> {
    data_dir(&app).map(|dir| github::prereleases(&dir)).unwrap_or_default()
}

#[tauri::command]
fn set_prerelease(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    github::set_prerelease(&data_dir(&app).ok_or("no data folder")?, &id, on)
}

/// What the install popup starts with.
#[tauri::command]
fn install_defaults(app: AppHandle, id: String) -> Result<github::Options, String> {
    github::defaults(&data_dir(&app).ok_or("no data folder")?, &id)
}

/// So the popup can say what is wrong before anything is downloaded.
#[tauri::command]
fn check_install(app: AppHandle, id: String, options: github::Options) -> Result<(), String> {
    github::check(&data_dir(&app).ok_or("no data folder")?, &id, &options)
}

/// The folder to make the app's folder in; `None` when cancelled.
#[tauri::command]
async fn pick_location(window: WebviewWindow) -> Result<Option<String>, String> {
    let owner = owner(&window)?;
    tauri::async_runtime::spawn_blocking(move || collections::pick_folder(owner).map(|dir| dir.display().to_string())).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn usage() -> Result<meter::Usage, String> {
    tauri::async_runtime::spawn_blocking(meter::usage).await.map_err(|e| e.to_string())
}

/// Which package managers were found.
#[tauri::command(async)]
fn sources() -> Vec<(&'static str, bool)> {
    Tool::ALL.iter().map(|&t| (t.name(), tools::launch(t).is_some())).collect()
}

fn settings_file(app: &AppHandle) -> Option<PathBuf> {
    Some(data_dir(app)?.join("settings.json"))
}

#[tauri::command(async)]
fn load_settings(app: AppHandle) -> Result<Option<settings::Settings>, String> {
    // Earlier builds kept the file in the local app folder; it moves on the next save.
    let old = || settings::load(&app.path().app_local_data_dir().ok()?.join("settings.json")).ok().flatten();
    let Some(file) = settings_file(&app) else { return Ok(old()) };
    Ok(settings::load(&file)?.or_else(old))
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: settings::Settings) -> Result<(), String> {
    let file = settings_file(&app).ok_or("no settings folder")?;
    settings::save(&file, &settings).map_err(|e| e.to_string())
}

#[tauri::command]
fn version() -> String {
    selfupdate::version()
}

/// The repository a link asked for; empty when the link was not understood.
#[tauri::command]
fn take_link() -> Option<String> {
    lock(&LINK).take().map(|link| pkgmngr_core::link::repo(&link).unwrap_or_default())
}

/// Whether Windows opens `pkgmngr://` links with this exe.
#[tauri::command]
fn set_links(on: bool) -> Result<(), String> {
    links::register(links::KEY, &std::env::current_exe().map_err(|e| e.to_string())?, on)
}

/// The icon would otherwise stay until the pointer passes over it.
fn quit(app: &AppHandle) {
    tray::remove();
    app.exit(0);
}

/// While nothing of the window shows, WebView2 is told to hold less in memory. Its
/// scripts keep running, so the regular update check carries on. Older runtimes without
/// this setting are left as they are.
fn save_memory(app: &AppHandle, hidden: bool) {
    let Some(window) = app.get_webview_window("main") else { return };
    let _ = window.with_webview(move |webview| {
        let level = if hidden { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        // SAFETY: called on the window's own thread, with the controller it gave.
        unsafe {
            let controller = webview.controller();
            let _ = controller.SetIsVisible(!hidden);
            if let Ok(view) = controller.CoreWebView2().and_then(|view| view.cast::<ICoreWebView2_19>()) {
                let _ = view.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

/// Where the window was before it was closed for the tray, and whether it was maximized.
static PLACE: Mutex<Option<Place>> = Mutex::new(None);
type Place = (PhysicalPosition<i32>, PhysicalSize<u32>, bool);
/// Set when the page being built should open on Updates.
static SHOW_UPDATES: AtomicBool = AtomicBool::new(false);
/// As often as the page itself checks.
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

#[tauri::command]
fn session() -> u32 {
    std::process::id()
}

#[tauri::command]
fn take_updates() -> bool {
    SHOW_UPDATES.swap(false, Ordering::SeqCst)
}

/// Closes the window and its page while in the tray, which frees nearly all their memory.
#[tauri::command]
async fn unload(app: AppHandle) {
    if !AWAY.load(Ordering::SeqCst) || RUNNING.load(Ordering::SeqCst) {
        return;
    }
    let Some(window) = app.get_webview_window("main") else { return };
    if !window.is_minimized().unwrap_or(true) {
        if let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) {
            *lock(&PLACE) = Some((position, size, window.is_maximized().unwrap_or(false)));
        }
    }
    let _ = window.destroy();
}

/// Builds the window again, hidden, if it was closed. Its page then loads as at a start,
/// checking for updates on the way. Never call this on the main thread.
fn ensure_window(app: &AppHandle) {
    if app.get_webview_window("main").is_some() {
        return;
    }
    let Some(config) = app.config().app.windows.first() else { return };
    let Ok(window) = WebviewWindowBuilder::from_config(app, config).and_then(|builder| builder.build()) else { return };
    if let Some((position, size, maximized)) = *lock(&PLACE) {
        let _ = window.set_position(position);
        let _ = window.set_size(size);
        if maximized {
            let _ = window.maximize();
        }
    }
}

/// Brings the window back from the tray, or to the front.
fn open_window(app: &AppHandle) {
    AWAY.store(false, Ordering::SeqCst);
    ensure_window(app);
    save_memory(app, false);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let _ = app.emit("shown", ());
}

#[tauri::command]
fn is_away() -> bool {
    AWAY.load(Ordering::SeqCst)
}

#[tauri::command]
fn set_tray(on: bool, ask: bool) {
    TO_TRAY.store(on, Ordering::SeqCst);
    ASK_TRAY.store(ask, Ordering::SeqCst);
}

#[tauri::command]
fn set_startup(on: bool) -> Result<(), String> {
    links::autostart(links::RUN, &std::env::current_exe().map_err(|e| e.to_string())?, on)
}

#[tauri::command]
fn notify(title: String, text: String) {
    tray::notify(&title, &text);
}

/// What a second copy does before it leaves: passes its link on, or has the window shown.
fn hand_over(link: Option<&str>, hidden: bool) {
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

/// Tells WebView2 where to keep its data. Called before any window is made.
fn set_webview_folder() {
    // WebView2 cannot share its data folder between an elevated and a normal process,
    // and the normal one may still be closing when the elevated one starts.
    let admin = admin::is_elevated();
    let local = || Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("com.pkgmngr.app"));
    let folder = match data::portable_dir() {
        Some(dir) => Some(dir.join(if admin { "webview-admin" } else { "webview" })),
        None => local().filter(|_| admin).map(|dir| dir.join("admin-webview")),
    };
    if let Some(folder) = folder {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", folder);
    }
}

/// The tray icon, the first window, the regular check and the link pipe.
fn start(app: AppHandle, hidden: bool) {
    let asked = app.clone();
    tray::start(move |ask| match ask {
        tray::Ask::Open => open_window(&asked),
        tray::Ask::Updates => {
            SHOW_UPDATES.store(true, Ordering::SeqCst);
            open_window(&asked);
            let _ = asked.emit("updates", ());
        }
        tray::Ask::Check if asked.get_webview_window("main").is_some() => {
            let _ = asked.emit("check", ());
        }
        tray::Ask::Check => ensure_window(&asked),
        // Not in the middle of an install: show what is running instead.
        tray::Ask::Exit if RUNNING.load(Ordering::SeqCst) => open_window(&asked),
        tray::Ask::Exit => quit(&asked),
    });
    if hidden {
        save_memory(&app, true);
    } else {
        open_window(&app);
    }
    let checking = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(CHECK_EVERY);
        ensure_window(&checking);
    });
    // What later copies hand over before they leave.
    std::thread::spawn(move || {
        links::listen(&links::pipe_name(), |text| match text.as_str() {
            "ping" => {}
            "show" => open_window(&app),
            _ => {
                *lock(&LINK) = Some(text);
                open_window(&app);
                let _ = app.emit("link", ());
            }
        })
    });
}

/// Closing the window: to the tray, not at all while commands run, or for good.
fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if ASK_TRAY.load(Ordering::SeqCst) {
            api.prevent_close();
            let _ = window.emit("ask-tray", ());
        } else if TO_TRAY.load(Ordering::SeqCst) {
            api.prevent_close();
            AWAY.store(true, Ordering::SeqCst);
            let _ = window.hide();
            let _ = window.emit("hidden", ());
            save_memory(window.app_handle(), true);
        } else if RUNNING.load(Ordering::SeqCst) {
            // Closing mid-run could leave a package half installed. Stop first.
            api.prevent_close();
        } else {
            tray::remove();
        }
    }
}

fn main() {
    // Started by an elevated copy, only to run winget without its rights.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, report, rest @ ..] = &args[..] {
        if flag == unelevated::FLAG {
            std::process::exit(unelevated::serve(std::path::Path::new(report), rest));
        }
    }
    // Before WebView2 is first asked anything, and before there are other threads.
    if admin::is_elevated() {
        admin::clean_environment();
    }
    // Without it there is no window, and the failure would pass without a word.
    if instance::no_webview(&tauri::webview_version()) {
        instance::say_no_webview();
        std::process::exit(1);
    }
    let link = std::env::args().nth(1).filter(|a| pkgmngr_core::link::is_link(a));
    let flag = |name: &str| std::env::args().skip(1).any(|a| a == name);
    let hidden = flag("--tray");
    AWAY.store(hidden, Ordering::SeqCst);
    // One copy at a time: a second one hands over its link, or has the window shown, and is
    // done. After a restart the old copy is still closing, so that is waited for.
    let wait = std::time::Duration::from_secs(if flag("--restart") { 10 } else { 0 });
    let Some(_instance) = instance::claim_within(&instance::name(), wait) else {
        hand_over(link.as_deref(), hidden);
        return;
    };
    *lock(&LINK) = link;
    selfupdate::clean_up();
    // `python -m pip` and npm read files from the folder they are started in, which for a
    // portable app may be Downloads.
    if let Some(windows) = std::env::var_os("SystemRoot") {
        // If this fails the folder simply stays what it was.
        let _ = std::env::set_current_dir(PathBuf::from(windows).join("System32"));
    }
    set_webview_folder();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            cached,
            query,
            version,
            preview,
            execute,
            stop,
            set_theme,
            set_material,
            is_admin,
            restart_as_admin,
            app_icons,
            web_logo,
            data_info,
            open_data_folder,
            run_history,
            set_debug,
            open_installers,
            open_page,
            clear_history,
            versions,
            system_info,
            sources,
            load_settings,
            save_settings,
            note_places,
            find_leftovers,
            remove_leftovers,
            open_leftover,
            find_leftovers_named,
            scan_cleanup,
            clean_leftovers,
            open_cleanup,
            restart_app,
            classify,
            compare_backup,
            parse_commands,
            load_collections,
            save_collections,
            save_backup,
            list_backups,
            delete_backup,
            show_backup,
            open_backup,
            export_collection,
            import_collection,
            open_github,
            pick_app_folder,
            track_app,
            tracked_apps,
            forget_app,
            check_folder,
            find_repo,
            prereleases,
            set_prerelease,
            install_defaults,
            check_install,
            pick_location,
            usage,
            self_status,
            restart_self,
            take_link,
            set_links,
            is_away,
            set_tray,
            set_startup,
            notify,
            session,
            take_updates,
            unload,
            running_apps,
            update_sizes,
            categories,
            browse
        ])
        .setup(move |app| {
            start(app.handle().clone(), hidden);
            Ok(())
        })
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .unwrap_or_else(|error| {
            instance::say_cannot_start(&error.to_string());
            std::process::exit(1)
        })
        .run(|_, event| {
            // Closing the last window for the tray must not end the app.
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                if AWAY.load(Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_from_an_older_list_removes_nothing() {
        let row = |path: &str| leftovers::Leftover { app: "A".into(), kind: "folder", path: path.into(), size: None, sure: false, note: "", admin: false };
        let found = [row(r"C:\a"), row(r"C:\b")];
        let pick = |index, path: &str| Pick { index, path: path.into() };
        assert_eq!(picked(&found, &[pick(1, r"C:\b")]).unwrap()[0].0, 1);
        // One row that no longer matches refuses the lot.
        assert!(picked(&found, &[pick(0, r"C:\a"), pick(1, r"C:\gone")]).is_err());
        assert!(picked(&found, &[pick(2, r"C:\a")]).is_err());
    }
}
