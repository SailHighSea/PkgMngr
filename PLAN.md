# PkgMngr plan

A small, fast Windows app that searches, installs, updates and removes packages from several sources in one place. The aim is to be lighter and quicker than UniGetUI.

## Stack
- `core/`: Rust library with no UI types, so `cargo test` runs headless.
- `backend/`: runs the processes and owns file I/O.
- `app/`: the window, drawn with Slint.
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

## Drivers (backup built; updates listed, not installed)
Driver backup and restore, and driver updates from Windows Update. No downloads from PC or chip makers, no BIOS or firmware. Own code only: nothing is copied from other driver tools (GPL).

### A. Back up
- Back up gains a Drivers list, read from `pnputil /enum-drivers /devices /format xml`. Ticked at first: packages a device is using, whether or not it is plugged in now. Network drivers are listed first and marked, as a new install may have no other way online. Graphics, printer and firmware packages are not ticked; get those fresh.
- Extension and software component packages are listed and ticked like other drivers in use; they are not tied to their parent driver.
- Each ticked package is exported with `pnputil /export-driver oemNN.inf <folder>\oemNN`, into `drivers-<date>\` beside the backup file. The Back up button does this itself, not the terminal, so the list is written only when the copies are done.
- The backup file gains a `drivers` list (folder, INF name, maker, class, version, SHA-256 of each file). Older files still load.
- Hash the copied files and write the list last, so there is no half-made backup. Free space is not checked first: a full drive shows as drivers not copied.
- Warn when the folder is on the Windows drive.

### B. Restore
- Restore lists the drivers in the backup and marks those this PC already has at the same or a newer version.
- For now "Copy install commands" gives a `pnputil /add-driver <folder>\<name>.inf /install` line for each ticked one, to run as administrator. Works offline. Run in the app comes once these have been tried.
- Paths from the backup file must stay inside its drivers folder. Windows' own signature check is left on.
- Before Run is added: copy a driver into a folder only administrators can change, check it there, and install from there, so it cannot be swapped in between. The SHA-256 list catches damage, not tampering.
- `pnputil` never puts an older driver over a newer one. Restore is for a new install, not for going back.

### C. Updates from Windows Update
- A "Windows drivers" source in Settings, Off until turned on.
- Search through the Windows Update Agent (`IUpdateSearcher`, `IsInstalled=0 and Type='Driver'`), in parallel with the other sources. Ask Windows Update itself (`ssWindowsUpdate`), as a company server may hold no drivers. Leave out firmware, hidden and replaced offers.
- Rows show the maker, the driver date, the size, and the version when the title has one (the API has no version field). Skip version and Ignore work as elsewhere.
- Run shows `drivers upgrade <update id>`, which PkgMngr does itself, as for `github`. Needs administrator. Download and install go through `IUpdateDownloader` and `IUpdateInstaller`.
- To go back, use Device Manager's Roll Back Driver. PkgMngr's own rollback would need `DiInstallDevice` and is not planned.
- History records it. A needed restart is reported, never forced.

### Order and checks
| Step | Content | Done when |
|---|---|---|
| D1 | Parser for the `pnputil` XML in `core/`, with saved samples and bad input | Tests pass |
| D2 | Back up | A real export lists and holds every ticked package |
| D3 | Restore | One driver installed from a backup on a spare PC or VM |
| D4 | Update search and rows | Offers seen on a PC that has some |
| D5 | Update install | One real driver update installed |

D1 and D2 are built. D4 is built but no offer has been seen yet: rows carry "Open Windows Update" in place of a tick box, so Windows does the installing until D5 is built and tried. D3 lists and checks, but no driver has been installed from a backup yet. Until D3 and D5 pass, their Run is left unavailable.

### Open points
- `/format xml` may be missing on Windows 10. Check before D1; if so, read the list another way.
- Exporting one package worked without administrator rights (Windows 11, build 26200). Exporting many, and large graphics packages, is not tried.
- A driver search took 12 s and found nothing on the development PC, so D4 and D5 need another PC, or a wait for an offer.
- DYDUŚ does not install through `IUpdateInstaller` (it takes drivers from the Microsoft Update Catalog), so D5 has no working example to compare with.
- New text needs all eight languages; `docs/UI-DESIGN.md` and the README change with each step.

## Windows security updates (planned, not built)
List and install only Windows' security updates, leaving a pause in Windows Update as it is.

### What it covers
- Monthly Windows and .NET security updates, and Microsoft Defender definitions.
- Not preview updates, feature upgrades, drivers (their own source) or other updates.
- A monthly security update is cumulative: it also brings that month's and earlier non-security fixes. Windows offers no way to take the security parts alone.

### How
- A "Windows security" source in Settings, Off until turned on. Rows on Updates show the title, KB number and size.
- Search: `IUpdateSearcher`, `ssWindowsUpdate`, `IsInstalled=0 and IsHidden=0 and Type='Software'`, then keep only the categories Security Updates (`0fa1201d-4330-4fa8-8ae9-b877473b6441`) and Definition Updates (`e0789628-ce08-4437-be74-2495b842f43b`), by ID, not by title.
- Install: ticked rows only, in the terminal, as administrator, through `IUpdateDownloader` and `IUpdateInstaller`. A needed restart is reported, never forced. History records it.
- PkgMngr never reads or changes the pause setting, services or update policy.
- One code path with driver installs (D5), if that is built.

### Order and checks
| Step | Content | Done when |
|---|---|---|
| S1 | Probe on a paused PC, as administrator: does a search list the update, and can it be downloaded and installed without the pause ending? | Both answered. If Windows refuses, S3 is dropped and rows open Windows Update |
| S2 | Source, search and rows | A monthly security update is seen listed (next due 12 Jan 2027) |
| S3 | Install | One real security update installed, pause still in place |

### Open points
- Not checked: the category of a monthly cumulative update. Windows' history leaves it empty; only Defender's offer was seen (Definition Updates). Read it from a real offer before S2.
- No pause was found on the development PC (2026-12-29), so S1 needs the pause set first. That is the user's to do.
- S3 stays unavailable until tried.

