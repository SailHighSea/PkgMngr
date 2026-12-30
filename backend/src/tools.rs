//! Finds each package manager and runs its list commands.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use pkgmngr_core::{cargo, genres, scoop, tools::Tool, winget, Package, Query};
use serde::Serialize;

use crate::{admin, debug, runner, unelevated};

pub struct Launch {
    pub program: PathBuf,
    /// Arguments that come before the tool's own.
    pub prefix: Vec<String>,
    /// Run without the administrator rights PkgMngr has: the tool is the user's own, and what
    /// it loads from their folders must not get them.
    pub limited: bool,
}

impl Launch {
    fn new(program: PathBuf, prefix: Vec<String>) -> Launch {
        Launch { program, prefix, limited: false }
    }

    fn is_winget(&self) -> bool {
        self.program.file_name().is_some_and(|name| name.eq_ignore_ascii_case("winget.exe"))
    }

    /// An update of winget itself moves it, and Windows refuses to start it for a moment.
    fn waits(&self) -> &'static [u64] {
        if self.is_winget() {
            &[2, 4, 8]
        } else {
            &[]
        }
    }

    /// Where the program is now: winget's folder is named after its version.
    fn current(&self) -> PathBuf {
        let moved = self.is_winget().then(winget_path).flatten();
        moved.unwrap_or_else(|| self.program.clone())
    }

    /// Runs the tool without a window; `args` follow the prefix.
    fn output(&self, args: &[String]) -> std::io::Result<Output> {
        let args: Vec<String> = self.prefix.iter().chain(args).cloned().collect();
        let started = Instant::now();
        let output = patiently(self.waits(), || {
            let program = self.current();
            if self.limited {
                unelevated::output(&program, &args)
            } else {
                Command::new(&program).args(&args).creation_flags(CREATE_NO_WINDOW).output()
            }
        });
        debug::note(|| {
            let outcome = match &output {
                Ok(output) if output.status.success() => "exit 0".to_string(),
                Ok(output) => {
                    let said = String::from_utf8_lossy(&output.stderr);
                    format!("exit {:?} {}", output.status.code(), said.trim().chars().take(500).collect::<String>())
                }
                Err(error) => format!("not started: {error}"),
            };
            format!("{} {} -> {outcome} ({} ms)", self.program.display(), args.join(" "), started.elapsed().as_millis())
        });
        output
    }

    /// Runs the tool as a terminal shows it; `args` follow the prefix.
    pub fn stream(&self, args: &[String], stop: &AtomicBool, mut out: impl FnMut(String)) -> std::io::Result<i32> {
        let args: Vec<String> = self.prefix.iter().chain(args).cloned().collect();
        debug::note(|| format!("run {} {}{}", self.program.display(), args.join(" "), if self.limited { " (without admin rights)" } else { "" }));
        let started = Instant::now();
        let code = patiently(self.waits(), || {
            let program = self.current();
            if self.limited {
                unelevated::stream(&program, &args, stop, &mut out)
            } else {
                runner::stream(&program, &args, stop, &mut out)
            }
        });
        debug::note(|| format!("run ended {code:?} ({} ms)", started.elapsed().as_millis()));
        code
    }
}

/// Tries again, after each of `waits` seconds, while Windows says access is denied.
pub fn patiently<T>(waits: &[u64], mut run: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut result = run();
    for &wait in waits {
        if !matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied) {
            break;
        }
        thread::sleep(Duration::from_secs(wait));
        result = run();
    }
    result
}

/// Installed wherever the user likes and set up by files of theirs.
fn per_user(tool: Tool) -> bool {
    matches!(tool, Tool::Pip | Tool::Npm | Tool::Cargo | Tool::Scoop)
}

#[derive(Serialize)]
pub struct Listing {
    pub packages: Vec<Package>,
    /// One message for each source that failed.
    pub errors: Vec<String>,
}

fn dir(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Keeps a console program from flashing a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn windows_dir() -> Result<PathBuf, String> {
    admin::windows_dir().ok_or_else(|| "Windows folder unknown".to_string())
}

/// A program of Windows' own, by its full path and without a window.
pub fn system32(program: &str) -> Result<Command, String> {
    let mut command = Command::new(windows_dir()?.join("System32").join(program));
    command.creation_flags(CREATE_NO_WINDOW);
    Ok(command)
}

/// Explorer, which also starts things with the user's normal rights.
pub fn explorer() -> Result<Command, String> {
    Ok(Command::new(windows_dir()?.join("explorer.exe")))
}

/// Only ever the full path: given a bare name, Windows looks beside this portable app first,
/// and would run a `winget.exe` dropped there. `None` when the user has no winget.
/// Elevated, it comes from its package, not from the user's folder.
pub fn winget_path() -> Option<PathBuf> {
    if admin::is_elevated() {
        admin::winget_package()
    } else {
        winget_alias()
    }
}

/// The entry in the user's own folder, for running winget with their rights only.
pub fn winget_alias() -> Option<PathBuf> {
    winget_in(&dir("LOCALAPPDATA")?)
}

fn winget_in(local: &Path) -> Option<PathBuf> {
    let path = local.join(r"Microsoft\WindowsApps\winget.exe");
    // The entry itself is looked at: an app execution alias cannot be followed like a file.
    path.symlink_metadata().is_ok().then_some(path)
}

fn powershell() -> Option<PathBuf> {
    Some(admin::windows_dir()?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
}

/// Runs exactly the line shown in the terminal. The policy applies to this process only.
pub fn scoop_setup() -> Option<Launch> {
    let prefix = ["-NoProfile", "-ExecutionPolicy", "RemoteSigned", "-Command", scoop::SETUP].map(String::from).to_vec();
    Some(Launch::new(powershell()?, prefix))
}

/// The first of these folders that holds `file`. Relative folders, the app's own folder
/// and Windows' Store stand-ins are passed over, so nothing dropped beside the app runs.
fn find_in(folders: impl Iterator<Item = PathBuf>, file: &str, own: Option<&Path>) -> Option<PathBuf> {
    folders
        .filter(|folder| folder.is_absolute() && Some(folder.as_path()) != own)
        .filter(|folder| !folder.ends_with(r"Microsoft\WindowsApps"))
        .map(|folder| folder.join(file))
        .find(|path| path.is_file())
}

/// pip, npm and cargo are installed wherever the user chose, so PATH says where.
fn on_path(file: &str) -> Option<PathBuf> {
    let own = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    find_in(std::env::split_paths(&std::env::var_os("PATH")?), file, own.as_deref())
}

/// Node's usual folder is looked in too: one installed while PkgMngr runs is not on the PATH
/// it started with.
fn node(on_path: Option<PathBuf>, program_files: Option<PathBuf>) -> Option<PathBuf> {
    on_path.or_else(|| find_in(program_files.map(|folder| folder.join("nodejs")).into_iter(), "node.exe", None))
}

/// `None` when the tool is not installed. winget, Scoop and Chocolatey are used only from
/// their standard locations.
pub fn launch(tool: Tool) -> Option<Launch> {
    let launch = find(tool)?;
    Some(Launch { limited: per_user(tool) && admin::can_drop_rights(), ..launch })
}

fn find(tool: Tool) -> Option<Launch> {
    match tool {
        Tool::Winget => Some(Launch::new(winget_path()?, Vec::new())),
        Tool::Choco => {
            let root = dir("ChocolateyInstall").or_else(|| Some(dir("ProgramData")?.join("chocolatey")))?;
            let program = root.join(r"bin\choco.exe");
            program.exists().then(|| Launch::new(program, Vec::new()))
        }
        Tool::Pip => {
            let prefix = ["-m", "pip", "--disable-pip-version-check", "--no-input"].map(String::from).to_vec();
            Some(Launch::new(on_path("python.exe")?, prefix))
        }
        // npm.cmd would pass the package name through cmd.exe, so node runs npm's script.
        Tool::Npm => {
            let node = node(on_path("node.exe"), dir("ProgramFiles"))?;
            let script = node.parent()?.join(r"node_modules\npm\bin\npm-cli.js");
            script.is_file().then(|| Launch::new(node, vec![script.to_string_lossy().into_owned()]))
        }
        Tool::Cargo => {
            let program = dir("CARGO_HOME")
                .or_else(|| Some(dir("USERPROFILE")?.join(".cargo")))
                .map(|home| home.join(r"bin\cargo.exe"))
                .filter(|path| path.is_file())
                .or_else(|| on_path("cargo.exe"))?;
            Some(Launch::new(program, Vec::new()))
        }
        Tool::Scoop => {
            let root = dir("SCOOP").or_else(|| Some(dir("USERPROFILE")?.join("scoop")))?;
            let script = root.join(r"shims\scoop.ps1");
            if !script.exists() {
                return None;
            }
            // -File passes each argument as it is; nothing is read as PowerShell code.
            let program = powershell()?;
            let prefix = ["-NoProfile", "-ExecutionPolicy", "RemoteSigned", "-File"]
                .map(String::from)
                .into_iter()
                .chain([script.to_string_lossy().into_owned()])
                .collect();
            Some(Launch::new(program, prefix))
        }
    }
}

/// Versions already asked for, with the program and its date when asked: asking starts
/// every tool again (Chocolatey takes seconds), so it is done once until something changes.
type Known = (&'static str, PathBuf, Option<SystemTime>, String);
static VERSIONS: Mutex<Vec<Known>> = Mutex::new(Vec::new());

/// Forgets the versions, after commands that may have updated a tool.
pub fn forget_versions() {
    VERSIONS.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

pub fn version(tool: Tool) -> Option<String> {
    let launch = launch(tool)?;
    let date = fs::metadata(&launch.program).and_then(|m| m.modified()).ok();
    let known = VERSIONS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((.., version)) = known.iter().find(|(name, program, at, _)| *name == tool.name() && *program == launch.program && *at == date) {
        return Some(version.clone());
    }
    drop(known);
    let found = ask_version(&launch)?;
    let mut known = VERSIONS.lock().unwrap_or_else(PoisonError::into_inner);
    known.retain(|(name, ..)| *name != tool.name());
    known.push((tool.name(), launch.program, date, found.clone()));
    Some(found)
}

fn ask_version(launch: &Launch) -> Option<String> {
    let ask = || {
        let output = launch.output(&["--version".into()]).ok()?;
        Tool::version_in(&String::from_utf8_lossy(&output.stdout)).filter(|_| output.status.success())
    };
    // winget now and then fails a call made while others are starting, so try twice.
    ask().or_else(|| {
        thread::sleep(Duration::from_secs(3));
        ask()
    })
}

/// Where Scoop keeps its buckets: its own `SCOOP` variable, or its default folder.
fn scoop_root() -> Option<std::path::PathBuf> {
    let set = std::env::var_os("SCOOP").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    set.or_else(|| std::env::var_os("USERPROFILE").map(|home| std::path::PathBuf::from(home).join("scoop")))
}

fn run(tool: Tool, launch: &Launch, query: &Query, args: &[String]) -> Result<Vec<Package>, String> {
    let name = tool.name();
    let output = launch.output(args).map_err(|e| trf("{} is unavailable: {}", &[&name, &e]))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    let mut packages = tool.parse(query, &text);
    if tool == Tool::Scoop && matches!(query, Query::Search(_)) {
        if let Some(root) = scoop_root() {
            scoop::describe(&root, &mut packages);
        }
    }
    let code = output.status.code().unwrap_or(-1);
    // Finding nothing is reported as a failure by some of them.
    let nothing = match tool {
        Tool::Winget => code == winget::NO_MATCH_EXIT,
        Tool::Scoop => text.contains("No matches") || text.contains("Everything is ok"),
        Tool::Choco => code == 2,
        Tool::Pip => errors.contains("No matching distribution"),
        // `npm outdated` exits with 1 whenever it lists something.
        Tool::Npm | Tool::Cargo => false,
    };
    if packages.is_empty() && !output.status.success() && !nothing {
        // npm prints its error as JSON; the plain words are on the other stream.
        let said = if text.trim().is_empty() || tool == Tool::Npm { &errors } else { &text };
        let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no output");
        return Err(trf("{} failed (exit {}): {}", &[&name, &format!("{code:#010x}"), &last.trim()]));
    }
    // Scoop can exit 0 and still print no list: that is not "nothing installed".
    if tool == Tool::Scoop && *query == Query::Installed && packages.is_empty() && !scoop::export_readable(&text) {
        let last = text.lines().chain(errors.lines()).rev().find(|l| !l.trim().is_empty()).unwrap_or("no output");
        return Err(trf("{} gave no list it could read: {}", &[&name, &last.trim()]));
    }
    if tool == Tool::Cargo && *query == Query::Updates {
        return cargo_updates(launch, packages);
    }
    Ok(packages)
}

/// Lookups made at once: enough to be quick, few enough not to flood a website.
pub const AT_ONCE: usize = 6;

/// `work` on every item, `workers` at a time. The answers keep the items' order.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], workers: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let take = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else { return done };
            done.push((at, work(item)));
        }
    };
    let mut done: Vec<(usize, R)> = thread::scope(|scope| {
        let running: Vec<_> = (0..workers.clamp(1, items.len().max(1))).map(|_| scope.spawn(take)).collect();
        running.into_iter().flat_map(|worker| worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, answer)| answer).collect()
}

/// Cargo cannot say what is outdated, so each installed crate is looked up.
fn cargo_updates(launch: &Launch, installed: Vec<Package>) -> Result<Vec<Package>, String> {
    let found = in_parallel(&installed, AT_ONCE, |package| {
        let Some(args) = Tool::Cargo.query_args(&Query::Search(package.name.clone())) else { return Ok(None) };
        let output = launch.output(&args).map_err(|e| trf("cargo is unavailable: {}", &[&e]))?;
        if !output.status.success() {
            return Err(format!("cargo could not look up {}", package.name));
        }
        let latest = cargo::newer(package, &String::from_utf8_lossy(&output.stdout));
        Ok(latest.map(|latest| Package { available: Some(latest), ..package.clone() }))
    });
    found.into_iter().filter_map(Result::transpose).collect()
}

/// Everything winget has in one category, asked tag by tag, side by side.
pub fn browse(genre: &genres::Genre) -> Result<Vec<Package>, String> {
    let winget = winget_path().ok_or(tr("winget was not found."))?;
    let answers = in_parallel(genre.tags, AT_ONCE, |tag| {
        let output = Command::new(&winget).args(genres::args(tag)).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
        match output.status.code() {
            Some(0 | winget::NO_MATCH_EXIT) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            _ => Err(tr("winget could not list this category.").to_string()),
        }
    });
    Ok(genres::found(&answers.into_iter().collect::<Result<Vec<_>, _>>()?))
}

/// One source's packages, sent as soon as it answers so the page need not wait for the slowest.
#[derive(Serialize)]
pub struct Answered {
    pub source: &'static str,
    pub packages: Vec<Package>,
}

/// Asks every installed tool at the same time. `answered` hears each source that
/// succeeds as it finishes; the listing returned holds them all.
pub fn list(query: &Query, off: &[String], mut answered: impl FnMut(Answered)) -> Listing {
    let (sent, received) = mpsc::channel();
    let mut asked = 0;
    let wanted = Tool::ALL.into_iter().filter(|tool| !tool.skipped(query, off));
    for (tool, launch, args) in wanted.filter_map(|tool| Some((tool, launch(tool)?, tool.query_args(query)?))) {
        let (query, sent) = (query.clone(), sent.clone());
        thread::spawn(move || {
            let _ = sent.send((tool, run(tool, &launch, &query, &args)));
        });
        asked += 1;
    }
    drop(sent);
    let mut listing = Listing { packages: Vec::new(), errors: Vec::new() };
    // Said, so that a list without it is not taken for the whole of this computer.
    if !Tool::Winget.skipped(query, off) && winget_path().is_none() {
        listing.errors.push(tr("winget was not found. It comes with App Installer from the Microsoft Store."));
    }
    let mut heard = 0;
    // Ends when every worker has answered or stopped.
    for (tool, result) in received {
        heard += 1;
        match result {
            Ok(packages) => {
                answered(Answered { source: tool.name(), packages: packages.clone() });
                listing.packages.extend(packages);
            }
            Err(error) => listing.errors.push(error),
        }
    }
    for _ in heard..asked {
        listing.errors.push(tr("A source stopped unexpectedly."));
    }
    listing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_not_taken_from_unsafe_folders() {
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let find = |folders: Vec<PathBuf>, own: Option<&Path>| find_in(folders.into_iter(), "cmd.exe", own);
        assert_eq!(find(vec![windows.clone()], None), Some(windows.join("cmd.exe")));
        assert_eq!(find(vec![windows.clone()], Some(&windows)), None);
        assert_eq!(find(vec![PathBuf::from("."), PathBuf::from(r"C:\x\Microsoft\WindowsApps")], None), None);
    }

    /// Asks the real winget: `cargo test -p pkgmngr probe_browse -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks winget"]
    fn probe_browse() {
        for genre in genres::GENRES {
            let found = browse(genre).unwrap();
            println!("{}: {}", genre.title, found.len());
            assert!(!found.is_empty(), "{}", genre.id);
        }
    }

    #[test]
    fn lookups_run_side_by_side_and_keep_their_order() {
        let (running, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let items: Vec<u64> = (0..12).collect();
        let answers = in_parallel(&items, 4, |n| {
            most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            // The first ones take longest, so they finish out of order.
            thread::sleep(Duration::from_millis(20 + (12 - n) * 5));
            running.fetch_sub(1, Ordering::SeqCst);
            n * 2
        });
        assert_eq!(answers, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert!((2..=4).contains(&most.load(Ordering::SeqCst)));
        assert!(in_parallel(&[] as &[u64], 4, |n| *n).is_empty());
    }

    #[test]
    fn only_the_users_own_tools_drop_the_administrator_rights() {
        let dropped: Vec<Tool> = Tool::ALL.into_iter().filter(|&tool| per_user(tool)).collect();
        assert!(dropped.iter().all(|t| !matches!(t, Tool::Winget | Tool::Choco)));
        assert_eq!(dropped.len(), 4);
    }

    #[test]
    fn node_is_found_after_an_install_that_path_does_not_show_yet() {
        let root = std::env::temp_dir().join(format!("pkgmngr-node-{}", std::process::id()));
        let usual = root.join("nodejs").join("node.exe");
        assert_eq!(node(None, Some(root.clone())), None);
        fs::create_dir_all(root.join("nodejs")).unwrap();
        fs::write(&usual, b"").unwrap();
        assert_eq!(node(None, Some(root.clone())), Some(usual));
        let chosen = PathBuf::from(r"D:\node\node.exe");
        assert_eq!(node(Some(chosen.clone()), Some(root.clone())), Some(chosen), "PATH comes first");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn winget_is_never_looked_up_by_its_bare_name() {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\no-winget");
        assert_eq!(winget_in(&local), None);
        let apps = local.join(r"..\with-winget\Microsoft\WindowsApps");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("winget.exe"), "").unwrap();
        let found = winget_in(&local.join(r"..\with-winget")).unwrap();
        assert!(found.is_absolute() && found.ends_with("winget.exe"));
    }

    /// Read-only look at what the real tools answer: `cargo test -p pkgmngr probe -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_sources() {
        for query in [Query::Installed, Query::Updates, Query::Search("requests".into())] {
            let listing = list(&query, &[], |_| {});
            for source in ["pip", "npm", "cargo"] {
                let found: Vec<_> = listing.packages.iter().filter(|p| p.source == source).map(|p| p.id.as_str()).collect();
                println!("{query:?} {source}: {} {:?}", found.len(), found.iter().take(5).collect::<Vec<_>>());
            }
            println!("errors: {:?}", listing.errors);
        }
    }
}

#[cfg(test)]
mod patience {
    use super::patiently;
    use std::io::{Error, ErrorKind};

    #[test]
    fn only_a_refusal_is_tried_again() {
        let mut tries = 0;
        let done = patiently(&[0, 0, 0], || {
            tries += 1;
            if tries < 3 {
                Err(Error::from(ErrorKind::PermissionDenied))
            } else {
                Ok(tries)
            }
        });
        assert_eq!(done.unwrap(), 3);
        let mut tries = 0;
        let gone: std::io::Result<()> = patiently(&[0, 0], || {
            tries += 1;
            Err(Error::from(ErrorKind::NotFound))
        });
        assert!(gone.is_err() && tries == 1);
    }
}
