# PkgMngr plan

A small, fast Windows app that searches, installs, updates and removes packages from several sources in one place. The aim is to be lighter and quicker than UniGetUI.

## Stack
- `core/`: Rust library with no Tauri or UI types, so `cargo test` runs headless.
- `src-tauri/`: Tauri shell that runs the processes and owns file I/O.
- `ui/`: plain HTML, CSS and JS with no framework, to keep startup fast.
- Toolchain already on disk: Rust in `D:\apps\rust`, Node in `D:\apps\node`, MSVC in `D:\apps\BuildTools`.

## Design
Each source is an adapter with the same operations: `search`, `installed`, `updates`, `install`, `upgrade`, `uninstall`. An adapter builds a command and parses its output. Parsers are tested against saved sample output and never crash on bad input.

- Sources are queried in parallel, and results appear as each one answers.
- The last installed and updates lists are cached, so the app opens with data at once.
- A missing source (Scoop and Chocolatey are not installed here) shows as unavailable. The app does not install it unasked.
- Commands run one at a time with a live log. Installers ask for admin rights themselves.
- Package names are passed as separate process arguments, never through a shell.

## Phases
| Phase | Content | Status |
|---|---|---|
| 1 | Project skeleton, env and build scripts, winget adapter (search, installed, updates), list UI | Done |
| 2 | winget install, upgrade, uninstall with queue and log | Built; real changes not yet tried |
| 3 | Scoop and Chocolatey | Built from their documented output; not tried against a real install |
| 4 | pip, npm and cargo global packages | Built; lists tried for pip and cargo, npm only from real output; no changes tried |
| 5 | GitHub releases for portable apps: track a repo, pick an asset, verify, unpack | Built; bat installed and uninstalled in a test folder; not tried from the window |

PkgMngr's own releases are checked on every Updates refresh, without being tracked. The running exe is renamed to `<name>.pkgmngr-old`, the checked download takes its name, and the next start removes the old file.

GitHub releases comes last because it has no package manifest: asset choice, version comparison and safe unpacking are all ours to handle.

- Search takes `owner/repo` or a github.com address. Apps go to `PkgMngrData\apps\owner_repo`; `PkgMngrData\github.json` lists them.
- The portable 64-bit Windows `.zip`, `.7z` or `.exe` is picked by its name. Size and GitHub's SHA-256 (when given) must match.
- An update goes over a copy of the old folder, so the app's own settings stay; new programs take the file names already there (renamed, or with the version in them), so shortcuts keep working. Uninstall moves the folder to the Recycle Bin.
- A folder the user already has can be tracked: it is updated in place; every app is copied to `PkgMngrData\app-backups` before an update, and uninstall only stops tracking it. Shared folders, links and very large folders are refused.
- For a chosen folder, up to five repositories can be suggested from the program's name; the user picks and confirms.
- Each app follows stable releases (default) or also pre-releases, kept in `PkgMngrData\github-pre.json`.
- A new install opens a popup: folder, app name, program file name, Start menu and desktop shortcuts. It only fills the terminal. Uninstall removes a folder PkgMngr made, and its shortcuts. Taskbar pinning is not possible for apps.
- Downloading, checking and unpacking use Windows' `curl`, `certutil` and `tar`; no new dependencies.
