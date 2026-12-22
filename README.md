<p align="center">
  <img src="docs/logo.svg" width="112" alt="PkgMngr logo">
</p>

<h1 align="center">PkgMngr</h1>

<p align="center">
  A small, fast Windows app that searches, installs, updates and removes packages from one place.<br>
  winget · Scoop · Chocolatey · pip · npm · cargo · GitHub releases
</p>

<p align="center">
  <a href="../../releases">Download</a> · <a href="#features">Features</a> · <a href="#build">Build</a> · <a href="PLAN.md">Plan</a> · <a href="LICENSE">MIT license</a>
</p>

## Features
This is an early version: several actions are built but not yet tried on a real PC. Check [Status](#status) before relying on one. The screenshots use made-up demo data.

### One list for every source
- **Sources:** winget, Scoop, Chocolatey, global pip, npm and cargo packages, and portable apps from GitHub releases. Each is used when it is found on the PC.
- **Search, Installed and Updates:** filter by source or by text. Installed and updates lists are cached, so they show at once while they refresh.
- **Commands you can read:** ticking packages writes the exact commands in the terminal. Nothing runs until you press Run, and uninstalling asks a second time. Commands can be shown in full or without the unattended options.
- **Live progress:** as cards, a checklist, a tidy log or the full log, with a total bar and a Stop button.

![Updates from several sources, with the commands for the ticked ones](docs/screenshots/updates.png)

### Portable apps from GitHub releases
- Search `owner/repo` or a github.com address, then choose the folder, names, and Start menu and desktop shortcuts.
- The Windows 64-bit portable file is picked, and its size and SHA-256 (when GitHub gives one) are checked.
- Updates keep your settings and file names, so shortcuts still work.
- Follow stable releases or pre-releases, app by app.
- Track a portable app folder you already have. It is backed up before every update.
- "Find the repo for a folder" suggests repositories from the program's name.

![Searching a GitHub repository, with the Stable and Pre-release switch](docs/screenshots/github.png)

### Scoop and Chocolatey
Used when installed. If they are missing, Settings has an Install button that puts the command in the terminal for you to run.

### Collections
Named lists of apps to install or remove. Make one from ticked packages, pasted commands or the right-click menu, and import or export it. Each list shows what is missing from this PC and what is already there.

![A collection grouped into what is missing and what is installed](docs/screenshots/lists.png)

### Backup before reinstalling Windows
Saves the list of your apps (not their files or settings), sorted into your own and those that came with Windows or the PC maker. Apps no package manager has are remembered as "install by hand".

![Choosing which apps to back up](docs/screenshots/backup.png)

### Restore and debloat
Open a backup on the new install to see what is missing and what came extra. Usual bloat can be ticked in one press. Software your hardware needs is only ticked one app at a time, and what Windows needs is kept. The choices go to the terminal for you to check and run.

![Restoring a backup, with bloat ticked for removal](docs/screenshots/restore.png)

### Uninstall leftovers and Cleanup
After an uninstall, leftover folders and registry keys are listed for you to pick. The Cleanup tab scans for what earlier removals left behind. Nothing starts ticked, folders go to the Recycle Bin and registry keys are saved to a `.reg` file first.

![Leftovers found by the Cleanup scan](docs/screenshots/cleanup.png)

### When something goes wrong
- A failed install or upgrade is explained in plain words and, where it can help, offers a retry for all users or as administrator.
- An updated app that needs it can be restarted with one button.
- A shield marks apps installed for all users, which usually need admin rights. Restart as administrator keeps your ticks and settings.

### Look and settings
- Light, dark or automatic theme, with Acrylic, Mica or Mica Alt.
- An idle terminal screen with system facts and, when the terminal is wide enough, live CPU, memory and network graphs.
- App icons, and logos from makers' websites for apps you do not have (can be turned off).
- Right-click menu, built-in title bar and status bar.
- Portable: everything is kept in `PkgMngrData` beside the exe.

![Settings, with every source](docs/screenshots/settings.png)

![Installed apps in the light theme](docs/screenshots/light.png)

## Download
Get `PkgMngr_v<version>.exe` from [Releases](../../releases). It is a single portable file and needs WebView2 (part of Windows 11) and winget.

## Status
| Feature | State |
|---|---|
| winget search, installed list, updates list | Working |
| Cached lists shown at start | Working |
| Tick packages, see the exact commands, run them with live output, stop | Working; no real install, upgrade or uninstall tried yet |
| Frosted glass window, light and dark | Working |
| Icon rail, package list and terminal on the right | Working |
| Uninstall button per app, then a leftover checklist | Built; not yet tried after a real uninstall |
| Cleanup tab: scan for leftovers of removed apps | Built; removal not yet tried on a real leftover |
| Right-click menu with Add to collection | Built |
| Acrylic, Mica or Mica Alt window material | Built |
| Restart an updated app | Built; applying a held-back Store update is not yet tried on a real app |
| Collections: app lists, backup, restore and clean-up | Built; not yet tried across a real reinstall |
| Shield on apps installed for all users (they usually need admin) | Working for installed apps; search results are not marked |
| Terminal idle screen (fetch) | Working |
| Failed installs explained, with a retry for all users or as admin | Built; the retry is not yet tried on a real app |
| Logos from makers' websites for apps not installed (can be turned off) | Built |
| Built-in title bar and status bar | Working |
| App icons for installed packages | Working where Windows has one; letters otherwise |
| Portable: data in `PkgMngrData` beside the exe (local app folder if that is not writable) | Working |
| Restart as administrator | Built; the elevated restart is not yet tried |
| Run output: cards, checklist, tidy log or full log | Built; not yet watched on a real run |
| Install buttons for Scoop and Chocolatey | Built; neither install has been run |
| Scoop and Chocolatey | Built from their documented output; not tried against a real install |
| Settings and ticks carried over to the admin restart | Built; the elevated restart is not yet tried |
| pip, npm and cargo global packages | Built; lists read from real pip and cargo, no install, upgrade or uninstall tried |
| Portable apps from GitHub releases | Built; bat installed and uninstalled by a test, a real update and the window not tried |

## Build
```powershell
.\build-test.ps1
```
Runs the tests and writes `test\PkgMngr_v0.0.1-dev-<n>.exe`. The exe needs WebView2 (part of Windows 11) and winget.

To run tests alone:
```powershell
. .\scripts\env.ps1
```
```powershell
cargo test --workspace
```

Cached lists are stored in `%LOCALAPPDATA%\com.pkgmngr.app`.

Opening `ui\index.html` in a browser shows the screens with made-up demo packages.

## Release
GitHub Actions ([.github/workflows/build.yml](.github/workflows/build.yml)) tests and builds every push to `main` and every pull request; the exe is attached to the run.

To publish a release, set `version` in `Cargo.toml` (and `src-tauri/tauri.conf.json`), commit, then push the tag `v<version>`, for example `v0.0.1`. The release gets `PkgMngr_v<version>.exe` and its SHA-256.

## Test by hand
1. Tick two packages on Updates: the terminal shows two commands joined by `;`.
2. Untick them: the commands go away.
3. On Installed, tick one package and press Run: it asks to confirm before uninstalling.
4. Press Run on a small package you do not mind changing and watch the output.

5. Search `requests` with pip present: one pip row (an exact name only). Search `ripgrep`: cargo rows appear.
6. Settings lists all six sources; one that is not found says Not installed.

7. Search `sharkdp/bat`: one github row. Tick it, press Run, then right-click it on Installed and choose Open folder.

8. Copy a portable app into a `test\` folder, search its `owner/repo`, choose that folder, confirm, then update it from Updates. Check `PkgMngrData\app-backups`.

9. On Search, press "Find the repo for a folder…" and choose a copy of an app folder. The right repository should be listed; choosing it still asks you to confirm.

"Find the repo" sends only the program's name to GitHub, which allows 10 searches a minute.

10. Search a repository that has pre-releases and press Pre-release: the version changes. Right-click a tracked one to switch back.

11. Tick a GitHub search result: the popup appears. Choose a `test\` folder, add to the terminal, run, then check the shortcut and uninstall.

12. Widen the terminal: CPU, RAM and network appear beside the facts and change every second. Narrow it: they hide.

GitHub allows 60 requests an hour without an account; each tracked app costs one on every Updates refresh.

pip, npm and cargo are found on PATH (cargo also in `%CARGO_HOME%` or `.cargo`). To look at what they answer, without changing anything: `cargo test -p pkgmngr probe_sources -- --ignored --nocapture`.

## Layout
| Path | Content |
|---|---|
| `core/` | Command building and output parsing for winget, Scoop, Chocolatey, pip, npm, cargo and GitHub releases, and the terminal screen; no UI |
| `src-tauri/` | App shell: runs winget, streams output, caches lists |
| `ui/` | HTML, CSS and JS; no npm packages |
| `scripts/env.ps1` | Toolchain environment |
| `docs/UI-DESIGN.md` | UI rules |
| `docs/logo.svg`, `docs/screenshots/` | Logo and pictures used in this README |
| `docs/mockup-*.html` | Design mockups for output styles, terminal, fetch screen, logo, settings, search and status bar, sample data |
| `docs/mockup.html`, `docs/mockup-v2.html` | Design mockups with sample data; C is the default, A is in Settings |

## Tools
| Tool | Version | Path |
|---|---|---|
| Rust (cargo) | 1.99.1 | `D:\apps\rust` |
| MSVC Build Tools | 2022 | `D:\apps\BuildTools` |
| winget | 1.30.320 | Windows |
| Git | 2.56.1 | on PATH |
| Firefox (headless, README screenshots) | | `C:\Program Files\Mozilla Firefox` |
| Python with pip (tried against) | 3.11 | `D:\apps\Python311` |
| Node with npm 11.20.0 (sample output) | | `D:\apps\node` |

## Dependencies
| Crate | Why |
|---|---|
| `tauri`, `tauri-build` | Window and web UI |
| `windows-sys` | Pseudoconsole, so winget draws its progress bar |
| `serde`, `serde_json` | Passing lists to the UI and caching them |
| `windows`, `png`, `base64` | Reading app icons from Windows |
| `unicode-width` | Column widths when names use wide characters |

## Changelog
See [CHANGELOG.md](CHANGELOG.md).

## License
[MIT](LICENSE)
