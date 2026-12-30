<p align="center">
  <img src="docs/logo.svg" width="112" alt="PkgMngr logo">
</p>

<h1 align="center">PkgMngr</h1>

<h3 align="center">Every package manager, one window.</h3>

<p align="center">
  The free, open-source app for Windows that searches, installs, updates and removes packages from winget, Scoop, Chocolatey, pip, npm, cargo and GitHub releases.
</p>

<p align="center">
  <a href="https://github.com/SailHighSea/PkgMngr/releases"><img src="https://img.shields.io/github/v/release/SailHighSea/PkgMngr?include_prereleases&label=release" alt="Latest release"></a>
  <a href="https://github.com/SailHighSea/PkgMngr/actions/workflows/build-release.yml"><img src="https://img.shields.io/github/actions/workflow/status/SailHighSea/PkgMngr/build-release.yml?label=CI" alt="CI status"></a>
  <a href="#download"><img src="https://img.shields.io/badge/platform-Windows-555" alt="Platform: Windows"></a>
  <a href="#build"><img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Slint-dea584?logo=rust" alt="Built with Rust and Slint"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-yellow" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/screenshots/updates.png" width="760" alt="Updates from several sources, with the commands for the ticked ones">
</p>

<p align="center">
  <a href="https://github.com/SailHighSea/PkgMngr/releases"><b>Download</b></a> · <a href="#features">Features</a> · <a href="#build">Build</a> · <a href="PLAN.md">Plan</a>
</p>

## Features
This is an early version: several actions are built but not yet tried on a real PC. Check [Status](#status) before relying on one. The screenshots use made-up demo data.

### One list for every source
- **Sources:** winget, Scoop, Chocolatey, global pip, npm and cargo packages, and portable apps from GitHub releases. Each is used when it is found on the PC.
- **Search, Installed and Updates:** filter by source or by text. Installed and updates lists are cached, so they show at once while they refresh.
- **Commands you can read:** ticking packages writes the exact commands in the terminal. Nothing runs until you press Run, and uninstalling asks a second time. Commands can be shown in full or without the unattended options.
- **Live progress:** as cards, a checklist, a tidy log or the full log, with a total bar and a Stop button, which also ends the installers the tool started.

### Languages
English, German, Spanish, French, Japanese, Korean, Portuguese (Brazil), Russian and Simplified Chinese. PkgMngr uses the language Windows is shown in and falls back to English; there is no setting. Traditional Chinese systems get English. Package names, commands, the package managers' own output and descriptions from their searches stay as they are. The translations were written by an AI; corrections are welcome in `translations/<language>/LC_MESSAGES/pkgmngr.po`.

### Turn sources off
**Settings → Sources** has an On/Off switch for each one that is found. Off hides it from Search, Installed, Updates, the badge and the notification, and it is no longer searched or checked for updates. Nothing is uninstalled, and Collections, Back up and Cleanup still see its apps. winget also provides the categories on Search.

### History
What PkgMngr installed, updated or removed, by day, with why a run failed and a **Retry** that puts it back in the terminal. Filter by Installed, Updated, Removed or Failed. An app removed another way, through Windows Settings or Control Panel say, is listed as **Removed outside PkgMngr** the next time the Installed list is read; there is no pop-up. **Clear history** (the bin, then Confirm) empties it. The last 500 are kept in `PkgMngrData\history.json`. It starts empty; installs and updates made outside PkgMngr are not listed.

### Debug
**Settings → Troubleshooting → Debug** (off by default) writes to the terminal where each package manager was found, every command it was given, how it ended and how long it took. The same lines are kept in `PkgMngrData\debug.log` (1 MB, then moved to `debug.old.log`). GitHub downloads are not included. The log holds folder paths, with your user name, and the search text, so read it before sharing.

### Welcome screen
A first ever start shows a two-page popup over the app: theme, mode, material, the tray options and the sources; then temporary downloads, logos and Windows Update. Every choice is saved as you click it and is the same one as in Settings. **Skip** leaves the defaults, and the first close still asks about the tray. Until you press **Get started** or **Skip**, no logo is fetched and no temporary download is removed. Someone who has used PkgMngr before does not see it. To see it again, move the `PkgMngrData` folder away, and `%LOCALAPPDATA%\com.pkgmngr.app\settings.json` if an earlier build left one.

### Keyboard
| Keys | Does |
|---|---|
| Ctrl+F | Puts the cursor in the search or filter box; from a page without one, opens Search |
| F5 or Ctrl+R | Refreshes the list, History, or scans again on Cleanup |
| Ctrl+Enter | Presses Run. An uninstall still needs a second press. It never stops a run |

### Temporary downloads
winget leaves the installers it downloads in `%TEMP%\\WinGet`. **Settings → Downloads** keeps them for one week (the default; older ones are removed at start) or indefinitely, and **Clear temporary downloads** removes them all. winget's source cache and logs stay. GitHub downloads are removed once installed; installers saved with the download button are not touched.

### Download an installer without installing
Updates can also be fetched now and installed later. **Download**, beside Run, fetches the ticked winget and GitHub updates; a downloaded row offers **Update now** (puts the command in the terminal; Run installs from the saved file, with or without internet) and a delete button, and **Clear downloads** removes them all. They are kept in `PkgMngrData\\installers\\later`. A winget installer is run directly, so only MSI, Inno, Nullsoft, Burn and `.exe` installers with a silent switch can be used; others update from the internet as usual. The saved file is checked against its own note for damage, which does not show nobody changed it on purpose. **Not yet tried on a PC.**

The down-arrow button on a winget or GitHub row puts a download in the terminal. Run saves the installer under `PkgMngrData\installers` (winget and GitHub in its `later` folder) and installs nothing; History then has **Open folder**. Microsoft Store, Scoop, Chocolatey, pip, npm and cargo packages have no such button.

### What's new and website
Right-click a package: **What's new** opens its release notes and **Open website** its page. winget apps go to the maker's addresses (the website when no notes are listed); GitHub, PyPI, npm, crates.io and Chocolatey to the package's page there; Scoop to a search on scoop.sh. Microsoft Store apps have neither.

### Row height
**Settings → Appearance → Row height**: Compact, Normal or Comfortable rows in the package lists and History.

### Browse by category
- Before you type, Search shows categories. Each opens a short picked list of well-known apps (winget), and **Show more from winget** adds what carries the category's tags, up to 200 per tag. winget does not rank them, so they are in name order.
- The picked lists are in `core/src/genres.rs`.

### Ignore updates and see their size
- Right-click an update to **Skip version** (the next release is offered again) or **Ignore all updates**. Ignored apps leave the list, the badge and the notification; the **Ignored** chip shows them, with **Stop ignoring**. This is PkgMngr's own list, so `winget` outside PkgMngr is not affected.
- The download size is inside the new-version pill, and the terminal header totals the ticked ones. winget sizes come from the installer's website (asked for its length only, so the maker sees the request), pip from PyPI, GitHub from the release. npm, cargo, Scoop and Chocolatey show the version only. Dependencies are not counted.

### Portable apps from GitHub releases
- Search `owner/repo` or a github.com address, then choose the folder, names, and Start menu and desktop shortcuts.
- The Windows 64-bit portable file is picked, and its size and SHA-256 (when GitHub gives one) are checked.
- Updates keep your settings and file names, so shortcuts still work. Files an earlier release shipped and the new one dropped are removed; programs are not.
- Follow stable releases or pre-releases, app by app.
- Getting an app from GitHub asks whether you already have it. Your folder is updated where it is, after a backup, and can be changed or no longer tracked from Installed.
- "Find the repo for a folder" suggests repositories from the program's name.

![Searching a GitHub repository, with the Stable and Pre-release switch](docs/screenshots/github.png)

### What's new
The first start after an update shows a short list of what changed, with measurements against the web view version, with a link to all release notes. **Got it** closes it for good. It is written in `app/src/news.rs`; change it for a release that has something to tell.

### Updates itself
When a newer release is published, PkgMngr is always on **Installed** (it cannot be uninstalled from there). When a newer one is out it shows it on Updates, on About and on the terminal's idle screen. **Update PkgMngr** puts `github upgrade SailHighSea/PkgMngr` in the terminal; Run downloads the zip, checks its size and SHA-256 (a release with no SHA-256 is not installed), and puts the exe inside where the running one is, under the same file name. **Restart PkgMngr** then starts the new version. Settings and data stay in `PkgMngrData`. In a folder that needs admin rights, restart as administrator first.

### "Add to PkgMngr" badge
Developers can put this in a README or release notes, with their own `owner/repo`:

```markdown
[![Add to PkgMngr](https://img.shields.io/badge/Add%20to-PkgMngr-blue)](https://sailhighsea.github.io/PkgMngr/add/?repo=owner/repo)
```

It looks like this:

[![Add to PkgMngr](https://img.shields.io/badge/Add%20to-PkgMngr-blue)](https://sailhighsea.github.io/PkgMngr/add/?repo=SailHighSea/PkgMngr)

Right-clicking a GitHub row in PkgMngr copies it ready-made. The badge leads to [docs/add](docs/add/index.html), which opens `pkgmngr://add/owner/repo`. PkgMngr comes to the front and searches for the repo; nothing is installed until you tick it and press Run. A warning above the results says a web link opened the search.

Windows learns about these links when PkgMngr starts (an entry under `HKCU\Software\Classes\pkgmngr`; the copy started last takes them). **Settings → Add to PkgMngr → Off** removes it.

The page needs GitHub Pages: repo **Settings → Pages → Deploy from a branch**, `main`, folder `/docs`.

### Updating an open app
If an app you are about to update is open, the terminal asks first: **Close, update and reopen**, **Update anyway** or **Cancel**. The app is asked to close as its close button would, so it can still ask you to save. One that only hides in the tray is ended after a few seconds.

### In the tray
The first time you close the window, PkgMngr asks whether to stay beside the clock ("Close to tray" in Settings, Off until chosen). There it waits without a window: click its icon to open it, right-click for **Check for updates** and **Exit**. It checks for updates every 6 hours and shows a Windows notification when new ones appear; clicking it opens Updates. **Start with Windows** starts it in the tray when you sign in. All three are under **Settings → Windows**; turn **Close to tray** off to make the close button quit.

Only one PkgMngr runs at a time for each signed-in user. Starting it again, from any folder, shows the window that is already open; to try another build, exit the running one first. If that one runs as administrator, a normal start can only say that it is running.

### Scoop, Chocolatey and npm
Used when installed. If they are missing, Settings has an Install button that puts the command in the terminal for you to run; for npm it installs Node.js (LTS).

### Collections
Named lists of apps to install or remove. Make one from ticked packages, pasted commands or the right-click menu, and import or export it. Each list shows what is missing from this PC and what is already there.

![A collection grouped into what is missing and what is installed](docs/screenshots/lists.png)

### Backup before reinstalling Windows
Saves the list of your apps (not their files or settings), sorted into your own and those that came with Windows or the PC maker. Apps no package manager has are remembered as "install by hand".

![Choosing which apps to back up](docs/screenshots/backup.png)

### Windows security and driver updates
Turn on **Settings → Windows Update → Security updates** or **Windows drivers** (each off by default) and Updates also asks Windows Update for them, which takes some seconds longer. Firmware and other kinds of update are left out. When there are none, the line under **Updates** says "Windows Update offers no security or driver updates". Tick one and press **Run**, run as administrator, and PkgMngr downloads and installs it through Windows Update's own interface; no pause setting is changed, so a paused Windows Update stays paused. The terminal shows it as `windows-update install <id>`. **Installing is not yet tried on a PC**, nor is it known whether Windows allows it while paused. The right-click menu still has **Open Windows Update**. Seeing a real offer in the list is not yet tried.

### Pausing Windows Update
**Settings → Windows Update** shows whether updates are paused, and until when. Run as administrator, it has **Pause updates** and **Resume updates**; otherwise it offers to restart as administrator. A pause made here reaches five weeks ahead, the most Windows' own page offers, and PkgMngr moves it forward each time it starts as administrator, until you press **Resume updates**. Without administrator rights the terminal says it was not renewed; if you resume in Windows instead, PkgMngr leaves it resumed. A pause made in Windows, or by an earlier build, is not renewed: resume and pause again here. It writes the values Windows' own page writes; Microsoft does not document them. **Not yet tried**: check Windows' page (the **Open Windows Update** button) after using it. While paused, no updates are installed, security fixes included.

### Drivers in a backup
Back up has a **Drivers** chip listing the third-party drivers on this PC. Those a device uses are ticked, except graphics, printer and firmware drivers, which are better fetched fresh. Network drivers come first. **Back up** copies the ticked ones with Windows' `pnputil` into a `drivers-<date>` folder beside the backup file, one `.7z` each, named like `Net - Maker - netcard 1.2.3.7z` and packed with Windows' own `tar.exe`, and writes the file only after that. On the Drivers chip, **Compression** switches between **off** (about the drivers' own size, quickest), **normal** (the default) and **smallest** (a little smaller, several times slower). It applies to the whole backup too. On one laptop with 45 drivers: off 735 MB in 15 seconds, normal 274 MB in under 2 minutes, smallest 243 MB in about 5 minutes. Keep both off the Windows drive. Deleting a backup in the app also sends its drivers folder to the Recycle Bin.

While drivers are copied, the Terminal lists each one as it finishes, with a bar, the count, the time and the size so far; the status bar shows the count too, and the **Run** button becomes **Stop**, which ends the backup and keeps nothing of it. Commands run from the Terminal show their count in the status bar the same way.

**Only my apps**, **Only Windows apps** or **Only drivers**, beside **Back up**, saves just what that chip has ticked, as `backup-<date>-mine`, `-windows` or `-drivers.json`, so the whole backup of that day is left alone. Restoring one without the Windows apps lists none of them as extra. The folder button still saves everything. The **[x] Drivers** tick beside them leaves drivers out of the whole backup when unticked (the folder button too).

After opening a backup, **Restore → Drivers** checks each copy against the file and marks what this PC already has. PkgMngr does not install them yet, as that has not been tried: **Copy install commands** gives you lines to run in an administrator PowerShell. The check finds damaged files; it does not show that nobody changed them on purpose.

### Restore and debloat
Open a backup on the new install to see what is missing and what came extra. Usual bloat can be ticked in one press. Software your hardware needs is only ticked one app at a time, and what Windows needs is kept. The choices go to the terminal for you to check and run.

![Restoring a backup, with bloat ticked for removal](docs/screenshots/restore.png)

### Uninstall leftovers and Cleanup
After an uninstall, leftover folders and registry keys are listed for you to pick; **Find leftovers** on a Removed entry in History searches again. The Cleanup tab scans for what earlier removals left behind. Nothing starts ticked, folders go to the Recycle Bin and registry keys are saved to a `.reg` file first.

![Leftovers found by the Cleanup scan](docs/screenshots/cleanup.png)

### When something goes wrong
- A failed install or upgrade is explained in plain words and, where it can help, offers a retry for all users or as administrator.
- Running as administrator, an app installed for just you is still uninstalled: that one command runs without the admin rights.
- An updated app that needs it can be restarted with one button.
- A shield marks apps installed for all users, which usually need admin rights. Restart as administrator keeps your ticks and settings; Run then asks you to confirm them.

### Running as administrator
The elevated copy does not trust what any program of yours can change:
- winget is started from its App Installer package under `Program Files`, and Windows' own programs from the folder Windows reports.
- pip, npm, cargo and Scoop are yours alone, so they run without the administrator rights (when UAC is on). A package that needs them, such as one in an all-users Python, fails there; change it from an administrator terminal. If you elevate with a different account's password, these four may not run at all.
- Chocolatey's folder comes from the computer-wide setting only, and variables that load code into WebView2 or .NET are removed.

This narrows the risk and does not remove it: a portable `PkgMngr.exe` in a folder you can write to can itself be replaced before you elevate, releases are checked by checksum but not signed, and the list of GitHub apps (`github.json`) is still taken as it is.

### Look and settings
- Default or Terminal theme, each with Acrylic, Mica, Mica Alt or a solid window, in light, dark or automatic.
- An idle terminal screen with system facts and, when the terminal is wide enough, live CPU, memory and network graphs.
- App icons, and logos from makers' websites for apps you do not have (can be turned off).
- Right-click menu, built-in title bar and status bar.
- Portable: everything is kept in `PkgMngrData` beside the exe.

![Settings, with every source](docs/screenshots/settings.png)

![Installed apps in the light theme](docs/screenshots/light.png)

## Download
Get `PkgMngr_v<version>.zip` from [Releases](../../releases), unzip it anywhere and run `PkgMngr\PkgMngr.exe`. It is a single portable program and needs winget. It no longer needs WebView2: after updating from an earlier version, the `webview` and `webview-admin` folders in `PkgMngrData` are not used and can be deleted.

<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" width="160" alt="Made with Slint"></a>

## Status
The window was rewritten without a web view. A state below that says Working was last seen in the web view version unless the row says otherwise, and **Run has not yet been tried in the new window**.

| Feature | State |
|---|---|
| winget search, installed list, updates list | Working |
| Eight languages besides English, following Windows | Built; main pages drawn off-screen in each, not yet tried in the window |
| Cached lists shown at start | Working |
| Tick packages, see the exact commands, run them with live output, stop | Working |
| Frosted glass window, light and dark | Working |
| Icon rail, package list and terminal on the right | Working |
| Uninstall button per app, then a leftover checklist | Working |
| Cleanup tab: scan for leftovers of removed apps | Working |
| Right-click menu with Add to collection | Package menu tried; the terminal and leftover menus not yet |
| Browse by category | Working |
| What's new and website | What's new tried; Open website not yet |
| Download an installer only | Working |
| Debug log | Built; the file is tested, not yet switched on in the window |
| Turn sources on or off | Built; tried in the browser with demo data |
| History of installs, updates and removals | Working |
| Ignore updates (one version or all) | Built; tried in the browser with demo data |
| Update sizes and the total for ticked apps | Working |
| Acrylic, Mica, Mica Alt or Solid window | Built; Mica and Mica Alt not yet looked at |
| Restart an updated app | Working |
| Collections: app lists, backup, restore and clean-up | Built; not yet tried across a real reinstall |
| Drivers: back up | Built; the export is tried on a real PC, the buttons not yet in the window |
| Security and driver updates installed from the terminal | Built; the search runs while updates are paused, installing not yet tried |
| Windows Update pause renewed at each start | Built; not yet tried |
| Welcome screen on a first start | Built; the saved choices are tested, both pages and Next seen in the window; Skip and Get started not yet tried |
| Temporary downloads: keep or clear | Built; tested on a test folder, not yet in the window |
| Drivers: restore | Lists and checks only; installing is not available until tried |
| Shield on apps installed for all users (they usually need admin) | Working for installed apps; search results are not marked |
| Terminal idle screen (fetch) | Working |
| Failed installs explained, with a retry for all users or as admin | Working |
| Logos from makers' websites for apps not installed (can be turned off) | Working |
| Built-in title bar and status bar | Working |
| App icons for installed packages | Working where Windows has one; letters otherwise |
| Portable: data in `PkgMngrData` beside the exe (local app folder if that is not writable) | Working |
| Restart as administrator | Built; not yet tried |
| Elevated copy takes safe tool paths and drops rights for pip, npm, cargo and Scoop | Built; lists tried as administrator, no install or upgrade tried |
| Run output: cards, checklist, tidy log or full log | Working |
| Install buttons for Scoop, Chocolatey and npm | Built; none of the installs has been run |
| Scoop and Chocolatey | Built from their documented output; not tried against a real install |
| Settings and ticks carried over to the admin restart | Built; the saved note is tested, the restart not yet tried |
| pip, npm and cargo global packages | Built; lists read from real pip and cargo, no install, upgrade or uninstall tried |
| PkgMngr updates itself | Built; the offer was seen, not yet run |
| Tray, notifications and Start with Windows | Closing to the tray tried; the icon's menu, notifications and Start with Windows not yet |
| One copy at a time | Built; the lock is tested, the administrator message is not yet tried |
| "Add to PkgMngr" links | Built; hand-over between copies tested, not yet opened from a browser |
| Portable apps from GitHub releases | Built; the popups were tried up to the command |

## Build
```powershell
.\build-test.ps1
```
Runs the tests and writes `test\PkgMngr_v<next version>-dev-<n>.exe`. The exe needs winget. The window is drawn by Slint's software renderer: it starts fast and uses little memory, and the Windows backdrop shows through.

To run tests alone:
```powershell
. .\scripts\env.ps1
```
```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Cached lists are stored in `%LOCALAPPDATA%\com.pkgmngr.app`.

## Release
GitHub Actions ([.github/workflows/build-release.yml](.github/workflows/build-release.yml)) tests, builds, tags and publishes. No tag is made by hand.

| Push to | Release |
|---|---|
| `main` | stable: `v0.0.1`, `v0.0.2`, … |
| `dev` | pre-release: `v0.0.1-dev-1`, `v0.0.1-dev-2`, …; numbering restarts after each stable release |
| a `v*` tag | that tag |

Pull requests and manual runs only check, test and build. Every run also fails on unformatted code, on a clippy warning or on a dependency with a known advisory (`cargo audit`), and the workflow pins its actions by commit. A push that changes only docs releases nothing. The version comes from [scripts/next-version.sh](scripts/next-version.sh) (change `MAJOR_MINOR` there, and in `build-test.ps1`, for a new line); each release gets `PkgMngr_<tag>.zip` (a `PkgMngr` folder holding `PkgMngr.exe`) and its SHA-256. Its title ends in (Dev build) or (Stable), and its notes say which, followed by the pushed commit's summary and description.

A stable copy is offered stable releases. A dev or test build is offered the newest of both, also after it updates to a stable one. For any app set to Pre-release, the highest version of both is offered.

## Test by hand
1. Tick two packages on Updates: the terminal shows two commands joined by `;`.
2. Untick them: the commands go away.
3. On Installed, tick one package and press Run: it asks to confirm before uninstalling.
4. Press Run on a small package you do not mind changing and watch the output.

5. Search `requests` with pip present: one pip row (an exact name only). Search `ripgrep`: cargo rows appear.
0. Quit any running PkgMngr, move `PkgMngrData` from beside the exe (and the old `%LOCALAPPDATA%\com.pkgmngr.app\settings.json`, if there) and start it: the welcome screen shows. **Next** and **Back** move between its two pages; **Get started** opens the app, and a second start does not show it again.
6. Settings lists all six sources; one that is not found says Not installed.

7. Search `sharkdp/bat`: one github row. Tick it, press Run, then right-click it on Installed and choose Open folder.

8. Copy a portable app into a `test\` folder, search its `owner/repo`, choose that folder, confirm, then update it from Updates. Check `PkgMngrData\app-backups`.

9. On Search, press "Find the repo for a folder…" and choose a copy of an app folder. The right repository should be listed; choosing it still asks you to confirm.

"Find the repo" sends only the program's name to GitHub, which allows 10 searches a minute.

10. Search a repository that has pre-releases and press Pre-release: the version changes. Right-click a tracked one to switch back.

11. Tick a GitHub search result: the popup appears. Choose a `test\` folder, add to the terminal, run, then check the shortcut and uninstall.

12. Widen the terminal: CPU, RAM and network appear beside the facts and change every second. Narrow it: they hide.

13. Once a release newer than the running copy is published, copy the exe into a `test\` folder and start it: Updates, About and the terminal offer it. Update, press Run, then Restart PkgMngr: About shows the new version.

14. With Pages on, open `https://sailhighsea.github.io/PkgMngr/add/?repo=sharkdp/bat` while PkgMngr is open, then while it is closed: it shows the search for bat both times. Switch the setting off: the link no longer opens it.

15. Close the window: the icon stays by the clock and clicking it brings the window back. With something in Updates, choose Check for updates from the icon while the window is closed: a notification appears once. Turn on Start with Windows, sign out and in: PkgMngr is in the tray with no window. Exit from the icon ends it.

16. With PkgMngr open (or in the tray), start it again, also from another folder: the first window comes to the front and no second one opens.

17. On Updates, right-click a package and choose Skip version: it leaves the list and the badge, and an Ignored chip appears. Open the chip and press Stop ignoring: it returns. Sizes appear in the new-version pills a few seconds after the list; tick two and check the total above Run.

18. On Search, before typing, press Browsers: a short list appears. Tick one and check the command. Press Show more from winget, then Categories to return.

19. In Settings turn pip off: its rows leave Installed and Updates and the badge drops. Search `requests`: no pip row. Turn it on: they return.

20. Run one small update, then open History: it is listed with the time. A failed one says why and offers Retry, which only fills the terminal.

21. Press Ctrl+F on Settings: Search opens with the cursor in the box. Press F5 on Updates: it refreshes without reloading the window. Tick an uninstall and press Ctrl+Enter: it asks to confirm.

22. Start a copy with data from an earlier version: "What's new" comes up. Press Got it and start it again: it does not. A copy with an empty data folder never shows it.

23. Set `PKGMNGR_LANG` to `de`, `es`, `fr`, `ja`, `ko`, `pt_BR`, `ru` or `zh_CN` in a PowerShell window and start a `test\` copy from it: the window, the messages and the tray menu are in that language. Without it, the Windows display language decides.

GitHub allows 60 API requests an hour without an account, counted for your whole internet connection. An Updates refresh first reads each repo's public release page (or feed, for pre-releases), which does not count; the API is asked only when something there is new. An update that is waiting still costs one request per refresh, as do searching and installing.

pip, npm and cargo are found on PATH (cargo also in `%CARGO_HOME%` or `.cargo`). To look at what they answer, without changing anything: `cargo test -p pkgmngr-backend probe_sources -- --ignored --nocapture`.

## Layout
| Path | Content |
|---|---|
| `backend/` | Running the package managers, files and Windows; no UI |
| `core/` | Command building and output parsing for winget, Scoop, Chocolatey, pip, npm, cargo and GitHub releases, and the terminal screen; no UI |
| `translations/` | One `.po` file per language; the English sentence is the key |
| `app/` | The window: Slint pages in `ui/`, what drives them in `src/`, the icon in `icons/` |
| `scripts/env.ps1` | Toolchain environment |
| `docs/UI-DESIGN.md` | UI rules |
| `docs/add/` | Web page behind the "Add to PkgMngr" badge |
| `docs/logo.svg`, `docs/screenshots/` | Logo and pictures used in this README |
| `docs/mockup-*.html` | Design mockups for output styles, terminal, fetch screen, logo, settings, search and status bar, sample data |
| `docs/mockup.html`, `docs/mockup-v2.html` | Design mockups with sample data; C is the default, A is in Settings |

## Tools
| Tool | Version | Path |
|---|---|---|
| Rust (cargo) | 1.99.1 | `D:\apps\rust` |
| rustfmt | 1.10.0 | `D:\apps\rust` |
| MSVC Build Tools | 2022 | `D:\apps\BuildTools` |
| winget | 1.30.320 | Windows |
| Git | 2.56.1 | on PATH |
| Python with pip (tried against) | 3.11 | `D:\apps\Python311` |
| Node with npm 11.20.0 (sample output) | | `D:\apps\node` |

## Dependencies
| Crate | Why |
|---|---|
| `slint`, `slint-build` (1.19.1) | Window and drawing. Used under Slint's Royalty-free licence, which asks for Slint's badge on a public page (the one under [Download](#download); keep it there) |
| `image` | Decoding app pictures |
| `tauri-winres` | The exe's icon, manifest and version details |
| `windows-sys` | Pseudoconsole, so winget draws its progress bar |
| `serde`, `serde_json` | Reading what the tools answer, and caching the lists |
| `windows`, `png`, `base64` | Reading app icons from Windows |
| `unicode-width` | Column widths when names use wide characters |

## Changelog
See [CHANGELOG.md](CHANGELOG.md).

## License
[MIT](LICENSE)
