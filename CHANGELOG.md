# Changelog

## [Unreleased]
### Changed
- The app icon has a transparent background instead of a black box.
- Far less memory while in the tray: the window and its page are closed, and built again when opened. Ticks and the terminal output are kept.
- "Close to tray" starts Off, and the first close asks whether to keep PkgMngr in the tray.
- Before updating an app that is open, the terminal offers to close, update and reopen it. An app that only hides in the tray is ended (not yet tried on a real app).
- Lighter work: versions are asked for after the lists load, only the running command is redrawn, and hidden usage graphs are not read.
- The terminal's "While running" starts as Tidy log, and "Commands" as Short.
### Fixed
- "Retry for everyone" starts the install, for that package only. It used to change the command without running it (not yet tried in the window).
- Checking for updates no longer uses up GitHub's hourly limit when nothing is new, and the limit message appears once, with when to try again.
- After uninstalling several apps, the leftovers list names each one with what was found for it, or says nothing was.
- Uninstalling an app installed for just you now works while PkgMngr runs as administrator (not yet tried elevated).
- The network totals under the usage graphs are no longer cut off: download and upload each have their own line.
### Added
- PkgMngr is listed on Installed without being added.
- Releases are a zip holding a `PkgMngr` folder, and self-update unpacks it.
- Close to tray (on by default), Start with Windows (off by default) and a notification when new updates appear, checked every 6 hours (not yet tried in the window).
- "Add to PkgMngr" links: a badge developers can put on a release page opens PkgMngr and searches for their repo (on by default, off in Settings; not yet tried from a browser).
- Pushes to `main` release the next stable version and pushes to `dev` a pre-release, tagged automatically (not yet run on GitHub). Dev builds update to newer dev builds.
- PkgMngr updates itself: a newer release shows on Updates, on About and in the terminal, and Run replaces the exe where it is (not yet tried against a real release).
- MIT license.
- Status bar redrawn as terminal-style segments.
- README with the logo, every feature described, and screenshots.
- Demo data in the browser view covers every source, collections, backup, restore and clean-up.
- GitHub Actions workflow that tests and builds the app, and publishes a release for a `v*` tag (not yet run on GitHub).
- Installed GitHub apps show the icon of their program.
- CPU, memory and network use beside the system facts on the terminal's idle screen, when the terminal is wide enough.
- An install popup for GitHub apps (folder, names, Start menu and desktop shortcuts), not yet tried in the window.
- A channel pill on rows: stable or pre for GitHub apps, or the word in the version (beta, rc, dev and the like).
- A Stable / Pre-release switch for GitHub apps, on Search and in the right-click menu.
- "Find the repo for a folder…" on Search suggests GitHub repositories from the program's name.
- Track a portable app folder you already have: search its `owner/repo`, choose the folder, and update it in place, with a backup first (not yet tried on a real app).
- Portable apps from GitHub releases: search `owner/repo`, install, update (a renamed or versioned `.exe` keeps its name, so shortcuts still work), uninstall, and "Open folder" from the right-click menu (install and uninstall tried once from a test, not from the window).
- pip, npm and cargo global packages as sources, used when found on PATH (cargo also in `.cargo`): search, installed, updates, install, upgrade and uninstall (not yet tried with a real change). pip search finds an exact name only. No leftover search, pictures or restart button for their packages.
### Removed
- The Hyper Glass material. Acrylic, Mica and Mica Alt remain.
- The Dashboard and Login message styles of the empty terminal, and their setting.
### Added
- Collections are picked from a row above the apps, not a side list, so the list gets the full width.
- One layout across pages: a line under every title, filters and select all above each list, list cards as tall as their rows, the same app rows in Back up as in Collections, and "Scan again" beside the title.
- The backup list is plain cards, with "Choose a backup file…" as its last card.
- Scrollbars float over the content and no longer keep a strip of space.
- A collection is grouped into what is not on this PC, what is to be removed and what is installed. Each app can be taken out of the collection, with Undo.
- Tooltips follow the app theme.
- Right-clicking a Cleanup row offers "Open folder" and "Copy path".
- Restore lists backups as cards that say how many apps are missing on this PC, with buttons to open one, show its file, or delete it to the Recycle Bin.
- A shield beside the app name while running as administrator.
- Removing a registry leftover that holds an entry only Windows may delete now removes the rest and says what stayed, instead of "Access is denied".
- Secondary buttons (select all, unselect all, export, delete, refresh and the like) are icons with tooltips, and "Run collection" is now "Add to terminal".
- Select all and Unselect all on Updates and on the Collections, Back up and Restore lists.
- A right-click menu in the app's own colours, in place of the browser's: select, uninstall, add to a collection (or a new one), copy name or ID; copy and clear in the terminal. Text fields keep the Windows menu.
- Cleanup tab: one scan for what removed apps left behind (folders and registry keys under their names, program folders with no program in them, and programs Windows noted as run whose files are gone). Nothing starts ticked. PkgMngr remembers the apps it has listed in `PkgMngrData\seen.json`.
- About is redesigned, with the app data folder: its path, Open, Copy and what it holds.
- A failed install or upgrade says why in plain words and, where it can help, offers a retry: for all users, or as administrator.
- Restore lists every backup kept in PkgMngrData, newest first, with its date and number of apps.
- Short animations when opening a tab, when search results arrive, on switches and on button presses; none when Windows animations are off.
- Search fetches logos for apps you do not have from their makers' websites and keeps them in PkgMngrData; Settings can turn it off.
- The terminal is light in the light theme.
- Restart as admin button.
- While commands run, the bottom of the terminal shows one block per package and a total bar.
- Each command's progress is drawn as text, `[####----] 64%`.
- A button to restart an updated app that asks for it. It closes the app's windows without forcing, then opens it again.
- Find leftovers of an app removed earlier: type its name in the Installed filter. Nothing found is ticked for you.
- Collections tab: app lists (from ticked packages or pasted commands, with import and export), backup of installed apps, and restore with clean-up suggestions.
- Every setting with a choice uses the same segmented buttons.
- Uninstalling Chrome is no longer reported as failed, and its leftovers are searched for by name.
- Settings rows use the full width of the list.
- The status bar confirms Copy and Clear.
- Material setting: Acrylic, Mica or Mica Alt.
- New terminal toolbar: Clear (eraser) and Copy in one capsule, a rounded Run button.
- The terminal is frosted glass like the rest of the window.
- Uninstall button on each installed row.
- After an uninstall, leftover folders and registry keys are listed in the terminal to remove (folders to the Recycle Bin, keys saved to a .reg file first).
- New app icon: a block-character parcel on black, also on the fetch screen.
- The idle screen stays while packages are ticked and commands run, and lists only installed sources.
- New block-letter PKG MNGR logo on the fetch screen.
- Settings redesigned as grouped rows.
- Choosing an output or command style in Settings shows a sample in the terminal.
- The idle screen shows the version of winget, Scoop and Chocolatey.
- Portable: settings, cached lists and the browser profile are kept in `PkgMngrData` beside the exe.
- Install buttons for Scoop and Chocolatey in Settings; the command appears in the terminal and waits for Run.
- Run output as cards, a checklist, a tidy log or the full log, chosen in Settings.
- Icons for TeraCopy and Python Launcher.
- Scoop and Chocolatey sources, used when installed (not yet tried against a real install).
- Settings, ticked packages and the open page carry over to the admin restart.
- The empty terminal shows system facts.
- Smaller, compact rows and buttons.
- Built-in title bar and a status bar; the search box sits above the list.
- App icons for installed packages.
- New layout: icon rail, package list, terminal on the right.
- Settings page with the theme.
- Short commands setting hides the unattended options in the terminal.
- A shield marks apps installed for all users.
- The terminal shows how long commands have been running.

### Fixed
- The status bar lists every found source with its version, not only winget.
- The Install buttons on the Restore page are no longer stretched by the GitHub install popup's styles.
- Every tab leaves the same space before the terminal.
- Lists on Collections and other pages use the theme's thin scrollbar, not the Windows one.
- About fills the space up to the terminal, the divider grip shows only on hover, and the logo inside the window has no black box.
- Installed apps Windows has no picture for show the maker's logo (winget) or the Windows installer icon.
- Search results that are not installed show a letter, not the blank page a removed program leaves behind.
- Applying a held-back Store update is no longer blocked by the app's right-click menu helper.
- Pointing at a running job in the light theme no longer covers its text with a white box.
- Restarting a Store app now also applies the update Windows held back while it was open, including when the app has already been closed.
- Settings rows no longer pick up the package list's corners, hand cursor and highlight; the button groups line up and Material's note fits one line.
- winget's progress bar now shows while a package downloads and installs.

### Added
- winget search, installed list and updates list, with filtering.
- Installed and updates lists are cached and shown at start.
- Tick packages to build the winget commands, then run or stop them, with live output.
- Uninstall asks for a second click.
- Frosted glass window, light and dark themes, hover scroll bars and a resizable terminal.
