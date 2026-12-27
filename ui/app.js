'use strict';

const TABS = { search: 'Search', installed: 'Installed', updates: 'Updates', collections: 'Collections', cleanup: 'Cleanup', history: 'History', settings: 'Settings', about: 'About' };
// Fixed drawings, never built from package data.
const ICONS = {
  history: '<path d="M4 12a8 8 0 1 0 2.5-5.800L4 8.500M4 4v4.500h4.500M12 8v4l3 2"/>',
  debug: '<path d="M8 9a4 4 0 0 1 8 0v6a4 4 0 0 1-8 0zM12 11v8M4 13h4M16 13h4M5 7l3 3M19 7l-3 3M5 20l3.500-3M19 20l-3.500-3"/>',
  download: '<path d="M12 4v11M8 11l4 4 4-4M5 19h14"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  collections: '<rect x="4" y="9" width="16" height="11" rx="2"/><path d="M7 6h10M9 3h6"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  restore: '<path d="M4 7h16v3H4zM6 10v9h12v-9M10 14h4"/>',
  material: '<path d="m12 3 9 5-9 5-9-5 9-5ZM3 13l9 5 9-5"/>',
  rows: '<path d="M4 6h16M4 12h16M4 18h16"/>',
  logos: '<rect x="4" y="4" width="16" height="16" rx="3"/><circle cx="9" cy="9" r="1.5"/><path d="m5 18 5-5 3 3 3-3 3 3"/>',
  cleanup: '<path d="m7 21-4-4a2 2 0 0 1 0-3L13 4a2 2 0 0 1 3 0l5 5a2 2 0 0 1 0 3l-9 9H7zM22 21H12M8 9l7 7"/>',
  database: '<path d="M20 6c0 1.7-3.6 3-8 3S4 7.7 4 6s3.6-3 8-3 8 1.3 8 3zM4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"/>',
  selectAll: '<path d="M8 8h11a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1zM16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3M11 14l2 2 4-4"/>',
  selectNone: '<path d="M8 8h11a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1zM16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3M11.500 14h5"/>',
  export: '<path d="M12 15V4M8 8l4-4 4 4M5 14v5h14v-5"/>',
  saveAs: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 11v6M9 14h6"/>',
  bloat: '<path d="m11 4 2 6 6 2-6 2-2 6-2-6-6-2 6-2zM19 3v4M17 5h4"/>',
  file: '<path d="M14 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8zM14 3v5h5"/>',
  backups: '<path d="M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01"/>',
  copy: '<path d="M9 9h10a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1zM5 15V5a1 1 0 0 1 1-1h9"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  chevron: '<path d="m6 9 6 6 6-6"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>',
  settings: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  installed: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="m8 12 3 3 5-6"/>',
  updates: '<path d="M20 11a8 8 0 0 0-14-4L4 9M4 4v5h5M4 13a8 8 0 0 0 14 4l2-2M20 20v-5h-5"/>',
  about: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
  shield: '<path d="M12 3 5 6v5c0 5 3 8 7 10 4-2 7-5 7-10V6z"/>',
  play: '<path d="M7 5v14l12-7z"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  arrow: '<path d="M5 12h14m-5-5 5 5-5 5"/>',
  look: '<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M4 10h16M10 10v10"/>',
  theme: '<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/>',
  output: '<path d="M4 7h16M4 12h16M4 17h10"/>',
  commands: '<path d="m9 7-5 5 5 5M15 7l5 5-5 5"/>',
  links: '<path d="M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1"/>',
  startup: '<path d="M12 3v9M7 6a8 8 0 1 0 10 0"/>',
  tray: '<path d="M4 15v4h16v-4M12 4v10M8 10l4 4 4-4"/>',
  notify: '<path d="M6 17V11a6 6 0 0 1 12 0v6l2 2H4zM10 21h4"/>',
  source: '<path d="M12 3 20 7.500v9L12 21l-8-4.500v-9zM4 7.500l8 4.500 8-4.500M12 12v9"/>',
};
const ACTION = { search: 'install', installed: 'uninstall', updates: 'upgrade' };

// Without the app shell (page opened in a browser) made-up packages are shown and nothing runs.
const tauri = window.__TAURI__;
let demoTick = 0; // moves the made-up CPU and network graphs
const invoke = tauri ? tauri.core.invoke : async (command, args) => {
  if (command === 'usage') {
    const t = demoTick++;
    const wave = (step, top) => Math.round(top * (0.15 + 0.85 * Math.abs(Math.sin(t * step))));
    return { cpu: wave(0.45, 46), used: 10.6 * 2 ** 30, total: 16 * 2 ** 30, adapter: 'Demo network', down: wave(0.7, 900000), up: wave(1.1, 120000), received: 250000 + t * 40000, sent: 76000 + t * 6000 };
  }
  if (command === 'version') return 'demo';
  if (command === 'self_status') return { state: 'available', detail: 'v0.0.2', path: 'D:\\Apps\\PkgMngr\\PkgMngr.exe' };
  if (command === 'preview') return args.items.map(demoLine);
  if (command === 'execute') {
    args.items.forEach((item, index) => args.events.onmessage({ kind: 'ok', text: `Demo: ${item.id} not changed.`, index }));
    return null;
  }
  if (command === 'find_leftovers') {
    return { skipped: [], items: [
      { app: args.apps[0].name, kind: 'folder', path: 'C:\\Program Files\\Sample Editor', size: 18874368, sure: true, note: '', admin: true },
      { app: args.apps[0].name, kind: 'registry', path: 'HKCU\\Software\\SampleEditor', size: null, sure: true, note: '', admin: false },
      { app: args.apps[0].name, kind: 'folder', path: 'C:\\Users\\user\\AppData\\Roaming\\Sample Editor', size: 2097152, sure: false, note: 'your settings and data', admin: false },
    ] };
  }
  if (command === 'remove_leftovers') return args.picks.map(({ index }) => [index, null]);
  if (command === 'is_admin') return false;
  if (command === 'tracked_apps') return [{ id: 'sharkdp/bat', dir: 'D:\\Apps\\bat', own: true }, { id: 'BurntSushi/ripgrep', dir: 'D:\\Apps\\PkgMngr\\PkgMngrData\\apps\\ripgrep', own: false }];
  if (command === 'pick_app_folder') return 'D:\\Apps\\Rufus';
  if (command === 'check_folder') return { programs: ['rufus.exe'], bytes: 1500000 };
  if (command === 'track_app' || command === 'forget_app') return null;
  if (command === 'app_icons') return {};
  if (command === 'categories') return [
    { id: 'browsers', title: 'Browsers', icon: 'globe', apps: [['Mozilla.Firefox', 'Firefox', 'Open-source web browser from Mozilla'], ['Brave.Brave', 'Brave', 'Web browser that blocks ads and trackers'], ['Vivaldi.Vivaldi', 'Vivaldi', 'Web browser with many layout options']] },
    { id: 'documents', title: 'PDF and ebooks', icon: 'file', apps: [['SumatraPDF.SumatraPDF', 'SumatraPDF', 'Small, fast reader for PDF and ebooks']] },
    { id: 'media', title: 'Audio and video', icon: 'play', apps: [['VideoLAN.VLC', 'VLC media player', 'Plays almost any video or audio file']] },
    { id: 'development', title: 'Development', icon: 'commands', apps: [['Git.Git', 'Git', 'Version control for code']] },
  ];
  if (command === 'browse') return [{ source: 'winget', name: 'Zen Browser', id: 'Zen-Team.Zen-Browser', version: '1.17', available: null }];
  if (command === 'update_sizes') return args.rows.map((row, i) => (row.source === 'npm' || row.source === 'cargo' ? null : (i + 1) * 17300000));
  if (command === 'scan_cleanup') return [
    { app: 'Sample Browser', kind: 'folder', path: 'C:\\Program Files\\Sample\\Browser', size: 220200960, sure: false, note: 'no programs inside', admin: true },
    { app: 'Sample Browser', kind: 'registry', path: 'HKCU\\Software\\SampleBrowser', size: null, sure: true, note: '', admin: false },
    { app: 'Sample Editor', kind: 'folder', path: 'C:\\Users\\user\\AppData\\Roaming\\SampleEditor', size: 31457280, sure: false, note: 'your settings and data', admin: false },
    { app: 'Sample Player', kind: 'folder', path: 'C:\\Users\\user\\AppData\\Local\\SamplePlayer', size: 73400320, sure: true, note: '', admin: false },
    { app: 'Sample Player', kind: 'registry', path: 'HKCU\\Software\\SamplePlayer', size: null, sure: true, note: '', admin: false },
  ];
  if (command === 'clean_leftovers') return args.picks.map(({ index }) => [index, index === 0 ? 'Demo: not removed, it needs admin.' : null]);
  if (command === 'open_cleanup') return null;
  if (command === 'open_installers' || command === 'open_page' || command === 'clear_history') return null;
  if (command === 'run_history') return demoHistory();
  if (command === 'data_info') return { path: 'D:\\Apps\\PkgMngr\\PkgMngrData', settings_bytes: 800, backups: 2, registry_files: 1, logos: 14, logo_bytes: 2400000 };
  if (command === 'open_data_folder') return null;
  if (command === 'load_settings' || command === 'save_settings' || command === 'web_logo') return null;
  if (command === 'system_info') return { user: 'user', host: 'this-pc', os: 'Windows 11', drive: 'C:', free_gb: 100 };
  if (command === 'versions') return [['winget', 'demo'], ['scoop', 'demo'], ['choco', 'demo'], ['pip', '26.3'], ['npm', '11.20.0'], ['cargo', '1.99.1']];
  if (command === 'sources') return ['winget', 'scoop', 'choco', 'pip', 'npm', 'cargo'].map((name) => [name, true]);
  if (command === 'find_leftovers_named') return { items: [{ kind: 'folder', path: 'C:\\Sample\\Data', size: 2048, sure: false, note: '', admin: false }], skipped: [] };
  const mine = demoCollections(command, args);
  if (mine !== undefined) return mine;
  if (command !== 'query') return null;
  return { errors: [], packages: demoPackages(args.kind, args.text) };
};

// Made-up versions of well-known packages, one or more from every source.
function demoPackages(kind, query = '') {
  const rows = (list) => list.map(([source, name, id, version, available, about]) => ({ source, name, id, version, available: available || null, ...(about ? { about } : {}) }));
  if (kind === 'search') {
    return rows(query.includes('/')
      ? [['github', 'rufus', 'pbatard/rufus', '4.9']]
      : [['winget', 'Visual Studio Code', 'Microsoft.VisualStudioCode', '1.109.2'], ['scoop', 'neovim', 'main/neovim', '0.11.5', null, 'Vim-fork focused on extensibility and usability'], ['choco', 'Notepad++', 'notepadplusplus', '8.8.8'], ['npm', 'code-server', 'code-server', '4.105.0', null, 'Run VS Code on a remote server'], ['cargo', 'helix-term', 'helix-term', '25.7.1', null, 'A post-modern text editor']]);
  }
  const all = rows([
    ['github', 'bat', 'sharkdp/bat', 'v0.25.0', 'v0.26.0'],
    ['github', 'ripgrep', 'BurntSushi/ripgrep', '14.1.1', '15.1.0'],
    ['choco', '7-Zip', '7zip', '24.09', '25.01'],
    ['scoop', 'ffmpeg', 'ffmpeg', '7.1', '8.0'],
    ['winget', 'Firefox', 'Mozilla.Firefox', '144.0', '145.0'],
    ['winget', 'VLC media player', 'VideoLAN.VLC', '3.0.21', '3.0.22'],
    ['pip', 'requests', 'requests', '2.32.3', '2.32.5'],
    ['npm', 'typescript', 'typescript', '5.8.3', '5.9.3'],
    ['cargo', 'fd-find', 'fd-find', '10.2.0', '10.3.0'],
    ['winget', 'Git', 'Git.Git', '2.56.1'],
    ['winget', 'PowerToys', 'Microsoft.PowerToys', '0.96.1'],
  ]);
  if (kind === 'updates') return [...all.filter((p) => p.available), ...rows([['github', 'PkgMngr', 'SailHighSea/PkgMngr', '0.0.1', 'v0.0.2']])];
  if (kind === 'machine') return all.filter((p) => p.source === 'winget');
  return [...rows([['github', 'PkgMngr', 'SailHighSea/PkgMngr', '0.0.1']]), ...all.map((p) => ({ ...p, available: null }))];
}

// The command each source would run. GitHub apps are handled by PkgMngr itself.
function demoLine({ action, id, source }) {
  if (action === 'download' && source === 'winget') return `winget download --exact --id ${id} --download-directory 'D:\\Apps\\PkgMngr\\PkgMngrData\\installers'`;
  if (source === 'choco') return `choco ${action} ${id} --yes`;
  if (source === 'scoop') return `scoop ${action === 'upgrade' ? 'update' : action} ${id}`;
  if (source === 'winget') return `winget ${action} --exact --id ${id}`;
  return `${source} ${action} ${id}`;
}
if (!tauri) document.documentElement.classList.add('demo');

const lists = {};
for (const kind of ['search', 'installed', 'updates', 'machine']) {
  lists[kind] = { rows: null, busy: false, again: false, error: '', stale: false, filter: '' };
}
const picked = new Map(); // key -> {action, id, source}
let tab = 'updates';
let source = '';
let running = false;
// Set while Run is asking which apps are open, so a second click does not start it twice.
let starting = false;
let startedAt = 0;
let confirming = false; // uninstall needs a second click
let restored = false; // ticks carried over a restart do too: a file said what they are
let jobs = []; // one per command run, for the compact output styles
let sample = null; // the setting whose example the terminal shows: 'output' or 'commands'
const icons = new Map(); // package id -> data URL, or null when there is none
const logos = new Map(); // the same for logos from the web, once asked for
let logoQueue = [];
let logoWorkers = 0;
const facts = { sources: [], versions: {}, system: null, version: '', admin: false }; // for the idle screen

const $ = (selector) => document.querySelector(selector);
const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
const icon = (name) => {
  const holder = el('span');
  holder.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;
  return holder.firstChild;
};

// A button that shows only its picture; the words are its tooltip and spoken name.
function iconize(made, name, label) {
  made.replaceChildren(icon(name));
  made.title = label;
  made.ariaLabel = label;
  made.classList.add('icon-only');
  return made;
}
// The same package always gets the same tile colour.
const tile = (name) => [...name].reduce((sum, c) => sum + c.codePointAt(0), 0) % 8;
const ADMIN_HINT = 'Installed for all users: changing it usually asks for admin rights';
const keyOf = (action, row) => `${action}\n${row.source}\n${row.id}`;
// Not apps Windows knows: no pictures, leftovers or restart (as in the core).
const developer = (source) => ['pip', 'npm', 'cargo', 'github'].includes(source);

// PkgMngr's own update: what the last Updates refresh found, and where the exe is.
const SELF = { action: 'upgrade', id: 'SailHighSea/PkgMngr', source: 'github', name: 'PkgMngr' };
const isSelf = (row) => row.source === SELF.source && row.id.toLowerCase() === SELF.id.toLowerCase();
let own = { state: 'unchecked', detail: '', path: '' };

async function loadOwn() {
  own = (await invoke('self_status').catch(() => null)) || own;
  renderStatusBar();
  if (tab === 'about') renderAbout();
}

// Like any package, it only goes into the terminal; Run starts it.
function ownButton() {
  if (own.state === 'updated') {
    const button = el('button', { className: 'go', textContent: 'Restart PkgMngr', disabled: running });
    button.onclick = () => invoke('restart_self').catch((error) => { flash(String(error)); log('fail', String(error)); });
    return button;
  }
  const key = keyOf(SELF.action, SELF);
  const button = el('button', { className: 'go', textContent: picked.has(key) ? 'Press Run to update' : 'Update PkgMngr', disabled: running || picked.has(key) });
  button.onclick = () => {
    picked.set(key, { ...SELF });
    renderList();
    renderCommand();
    if (tab === 'about') renderAbout();
  };
  return button;
}

// Updates the user does not want: all of an app's, or one version of it. PkgMngr's own
// cannot be ignored.
const ignoreKey = (row) => `${row.source}\n${row.id}`;
function ignoredApps() {
  try { return JSON.parse(localStorage.getItem('ignored')) || {}; } catch { return {}; }
}
function isIgnored(row, all = ignoredApps()) {
  const entry = all[ignoreKey(row)];
  return Boolean(entry) && !isSelf(row) && (!entry.skip || entry.skip === row.available);
}
// What Updates offers: the badge, the totals, the list and the notification all use this.
function offered() {
  const all = ignoredApps();
  return (lists.updates.rows || []).filter((p) => sourceOn(p.source) && !isIgnored(p, all));
}
// The entries still hiding something: a skipped version that has been replaced no longer does.
function ignoredEntries() {
  const rows = lists.updates.rows || [];
  return Object.values(ignoredApps()).filter((e) => sourceOn(e.source)).filter((e) => !e.skip || rows.some((p) => ignoreKey(p) === ignoreKey(e) && p.available === e.skip));
}
let showIgnored = false;

// `skip` is the one version to hide, or empty for all of them; `null` stops ignoring.
function setIgnored(row, skip) {
  const all = ignoredApps();
  if (skip === null) delete all[ignoreKey(row)];
  else {
    all[ignoreKey(row)] = { id: row.id, source: row.source, name: row.name, skip };
    picked.delete(keyOf('upgrade', row));
  }
  localStorage.setItem('ignored', JSON.stringify(all));
  saveSettings();
  renderHeader();
  renderList();
  renderCommand();
}

function ignoredRow(entry) {
  const stop = el('button', { textContent: 'Stop ignoring', ariaLabel: `Stop ignoring updates of ${entry.name}` });
  stop.onclick = () => setIgnored(entry, null);
  const picture = icons.get(entry.id) || (setting('logos') === 'on' ? logos.get(entry.id) : null);
  return el('div', { className: 'row act ignored' },
    picture
      ? el('span', { className: 'tile picture' }, el('img', { src: picture, alt: '' }))
      : el('span', { className: `tile tile${tile(entry.id)}`, textContent: [...entry.name.replace(/^@/, '')][0].toUpperCase() }),
    el('span', { className: 'name' }, el('b', {}, el('span', { textContent: entry.name })), el('span', { textContent: `${entry.id} · ${entry.source}` })),
    el('span', { className: 'why', textContent: entry.skip ? `skips ${entry.skip}` : 'all updates' }),
    stop);
}

// Sources switched off in Settings are left out of Search, Installed, Updates and the badge.
// The lists themselves stay whole for Collections, Back up and Cleanup.
function offSources() {
  try {
    const off = JSON.parse(localStorage.getItem('off'));
    return Array.isArray(off) ? off : [];
  } catch { return []; }
}
// winget also reports "msstore" and nothing at all.
const toolOf = (source) => (['scoop', 'choco', 'pip', 'npm', 'cargo', 'github'].includes(source) ? source : 'winget');
const sourceOn = (source) => !offSources().includes(toolOf(source));

function setSource(name, on) {
  localStorage.setItem('off', JSON.stringify([...offSources().filter((n) => n !== name), ...(on ? [] : [name])]));
  saveSettings();
  if (!on) {
    for (const [key, item] of picked) if (toolOf(item.source) === name) picked.delete(key);
  }
  closeResults(); // they were for the sources there were
  if (on) load('updates');
  renderHeader();
  renderCommand();
  renderStatusBar();
  renderSettings();
}

// Download sizes, asked for after the list is shown. `null` means the source does not say.
const sizes = new Map();
const sizeKey = (row) => `${row.source}\n${row.id}\n${row.available}`;
async function loadSizes() {
  if (away) return; // asked for when the window is shown
  const rows = offered().filter((p) => p.available && !sizes.has(sizeKey(p)));
  if (!rows.length) return;
  for (const p of rows) sizes.set(sizeKey(p), undefined); // asked for
  const found = await invoke('update_sizes', { rows: rows.map(({ id, source, available }) => ({ id, source, version: available })) }).catch(() => []);
  rows.forEach((p, i) => sizes.set(sizeKey(p), found?.[i] ?? null));
  renderList();
  updateButtons();
}

// What the ticked updates will download, as far as the sources say.
function pickedSize() {
  let total = 0;
  let unknown = 0;
  for (const p of offered().filter((row) => picked.has(keyOf('upgrade', row)))) {
    const size = sizes.get(sizeKey(p));
    if (size) total += size;
    else unknown += 1;
  }
  return total ? `${unknown ? 'at least' : 'about'} ${bytes(total)}` : '';
}

// The versions, with the download size inside the new one's pill on Updates. A size the
// source does not say is left out.
function versionCell(p, version) {
  const size = tab === 'updates' && p.available ? sizes.get(sizeKey(p)) : 0;
  if (size) Object.assign(version.at(-1), { textContent: `${p.available} · ${bytes(size)}`, title: 'Version and download size' });
  return el('span', { className: 'ver' }, ...channelPill(p), ...version);
}

// Browsing by category, on Search before anything is typed: a picked list first, and
// winget's whole category on request.
let categories = [];
let genre = null; // the one shown
let widened = false; // whether winget's own results were added

function categoryTiles() {
  return el('div', { className: 'categories' }, ...categories.map((c) => {
    const tile = el('button', {}, icon(c.icon), el('span', { textContent: c.title }));
    tile.onclick = () => openCategory(c);
    return tile;
  }));
}

function openCategory(c) {
  genre = c;
  widened = false;
  Object.assign(lists.search, { rows: c.apps.map(([id, name, about]) => ({ source: 'winget', id, name, about, version: '', available: null })), error: '', filter: '', checkedAt: Date.now() });
  $('.search').value = '';
  renderList();
  $('main').scrollTop = 0;
}

function closeResults() {
  genre = null;
  Object.assign(lists.search, { rows: null, error: '', filter: '' });
  $('.search').value = '';
  renderList();
}

async function widen() {
  const list = lists.search;
  const asked = genre;
  list.busy = true;
  renderList();
  let found = null;
  let error = '';
  try { found = await invoke('browse', { genre: asked.id }); } catch (e) { error = String(e); }
  list.busy = false;
  // Something else was searched for while winget answered.
  if (list.again) { list.again = false; load('search'); return; }
  if (genre !== asked) return renderList();
  if (found) {
    const listed = new Set(list.rows.map((p) => p.id.toLowerCase()));
    list.rows = [...list.rows, ...found.filter((p) => !listed.has(p.id.toLowerCase()))];
    widened = true;
  }
  list.error = error;
  renderList();
}

// Puts "download the installer" in the terminal; Run fetches it and installs nothing.
function downloadButton(p) {
  const key = keyOf('download', p);
  const label = picked.has(key) ? 'Cancel the download' : 'Download the installer only';
  const made = el('button', { className: 'download', title: label, ariaLabel: `${label}: ${p.name}`, ariaPressed: String(picked.has(key)), disabled: running }, icon('download'));
  made.onclick = (event) => {
    event.preventDefault();
    if (!picked.delete(key)) picked.set(key, { action: 'download', id: p.id, source: p.source, name: p.name });
    renderList();
    renderCommand();
  };
  return made;
}

// Shared header: every page title comes from here.
function renderHeader() {
  $('.tabs').replaceChildren(...Object.entries(TABS).map(([key, title]) => {
    const count = key === 'updates' ? offered().length : 0;
    const button = el('button', { title, ariaLabel: count ? `${title}, ${count}` : title, role: 'tab', ariaSelected: String(key === tab) }, icon(key), el('span', { className: 'label', textContent: title }));
    if (count) button.append(el('span', { className: 'badge', textContent: count }));
    button.onclick = () => show(key);
    return button;
  }));
  $('h1').textContent = TABS[tab];
  const action = $('#action');
  $('.field').hidden = !lists[tab];
  // Cleanup puts "Scan again" here itself, once there has been a scan.
  if (!lists[tab]) { action.hidden = !(tab === 'cleanup' && cleanup.items); return; }
  action.hidden = false;
  action.onclick = search;
  $('.search').placeholder = tab === 'search' ? 'Package name or GitHub owner/repo, then Enter' : 'Filter packages';
  iconize(action, tab === 'search' ? 'search' : 'updates', tab === 'search' ? 'Search (Enter)' : 'Refresh (F5)');
  action.disabled = lists[tab].busy;
}

function renderList() {
  const main = $('main');
  const status = $('#status');
  const list = lists[tab];
  if (!list) return; // those pages fill the line under the title and their own filters

  const all = (tab === 'updates' ? offered() : (list.rows || []).filter((p) => sourceOn(p.source))) || [];
  const sources = [...new Set(all.map((p) => p.source).filter(Boolean))];
  if (!sources.includes(source)) source = '';
  // Categories are winget's.
  const browsing = tab === 'search' && !list.rows && !list.busy && !list.error && sourceOn('winget');
  $('#sources').replaceChildren(...(genre && tab === 'search' || browsing ? [] : ['', ...sources]).map((name) => {
    const chip = el('button', { textContent: name || 'All sources', ariaPressed: String(name === source && !(tab === 'updates' && showIgnored)) });
    chip.onclick = () => { source = name; showIgnored = false; renderList(); };
    return chip;
  }));

  const hidden = tab === 'updates' ? ignoredEntries() : [];
  if (!hidden.length) showIgnored = false;
  if (hidden.length) {
    const chip = el('button', { textContent: `Ignored ${hidden.length}`, ariaPressed: String(showIgnored) });
    chip.onclick = () => { showIgnored = !showIgnored; renderList(); };
    $('#sources').append(chip);
  }

  const needle = tab === 'search' ? '' : list.filter.trim().toLowerCase();
  // Nothing installed matches what was typed: offer to look for what it left behind.
  if (tab === 'installed' && list.rows && needle.length >= 3 && !list.rows.some((p) => `${p.name} ${p.id}`.toLowerCase().includes(needle))) {
    const scan = el('button', { textContent: `Find leftovers of “${list.filter.trim()}”`, disabled: running });
    scan.onclick = () => searchLeftovers(list.filter.trim());
    $('#sources').append(scan);
  }
  const rows = all.filter((p) => (!source || p.source === source) && (!needle || `${p.name} ${p.id}`.toLowerCase().includes(needle)));

  // Only on Updates: everything at once on Installed would mean uninstalling it all.
  if (tab === 'updates' && !showIgnored && rows.length) {
    const choose = (text, on) => {
      const open = rows.filter((p) => !p.id.endsWith('…'));
      const made = iconize(el('button', { disabled: running || open.every((p) => picked.has(keyOf('upgrade', p)) === on) }), on ? 'selectAll' : 'selectNone', text);
      made.onclick = () => {
        for (const p of open) {
          if (on) picked.set(keyOf('upgrade', p), { action: 'upgrade', id: p.id, source: p.source, name: p.name });
          else picked.delete(keyOf('upgrade', p));
        }
        renderList();
        renderCommand();
      };
      return made;
    };
    $('#sources').append(el('span', { className: 'grow' }), choose('Select all', true), choose('Unselect all', false));
  }

  // An app from GitHub the user already has can be updated where it is.
  if (tab === 'search' && list.rows) {
    const back = el('button', { textContent: '‹ Categories' });
    back.onclick = closeResults;
    $('#sources').prepend(back);
    if (genre) back.after(el('button', { textContent: genre.title, ariaPressed: 'true' }));
  }
  if (tab === 'search') {
    // Offered for a typed repository too: one with only pre-releases gives no row.
    const typed = list.filter.trim().match(/^(?:https?:\/\/)?(?:github\.com\/)?([\w-]+\/[\w.-]+?)(?:\.git)?\/?$/)?.[1];
    const repo = rows.find((r) => r.source === 'github')?.id || typed;
    if (repo) $('#sources').append(channelSwitch(repo));
    // A repository with no release to list still has a way in, for a folder already here.
    if (typed && !rows.some((r) => r.source === 'github') && !list.busy) {
      const get = el('button', { textContent: `Get ${typed}…`, disabled: running });
      get.onclick = () => getApp({ id: typed, name: typed.split('/')[1] });
      $('#sources').append(get);
    }
    $('#sources').append(findButton());
  }

  status.className = list.error ? 'error' : '';
  if (list.error) status.textContent = list.error;
  else if (list.busy) status.textContent = list.stale ? 'Showing the last list while it refreshes…' : 'Asking your package managers…';
  else if (list.rows) status.textContent = `${rows.length} package${rows.length === 1 ? '' : 's'}`;
  else status.textContent = tab === 'search' ? `Type a name and press Enter${browsing ? ', or pick a category' : ''}.` : '';

  if (tab === 'updates' && showIgnored) {
    status.textContent = `${hidden.length} ignored`;
    main.replaceChildren(...hidden.filter((e) => !needle || `${e.name} ${e.id}`.toLowerCase().includes(needle)).map(ignoredRow));
    loadIcons(hidden);
    renderStatusBar();
    return;
  }

  const scroll = main.scrollTop;
  const machine = new Set((lists.machine.rows || []).map((p) => keyOf('', p)));
  const here = new Set((lists.installed.rows || []).map((p) => p.id.toLowerCase()));
  main.replaceChildren(...rows.map((p) => {
    const action = ACTION[tab];
    const key = keyOf(action, p);
    const cut = p.id.endsWith('…');
    const box = el('input', { type: 'checkbox', checked: picked.has(key), disabled: running || cut });
    const version = p.available
      ? [el('span', { className: 'pill old', textContent: p.version }), icon('arrow'), el('span', { className: 'pill new', textContent: p.available })]
      : p.version ? [el('span', { className: 'pill', textContent: p.version })]
      : here.has(p.id.toLowerCase()) ? [el('span', { className: 'pill', textContent: 'installed' })] : [];
    const name = el('b', {}, el('span', { textContent: p.name }));
    if (p.source === 'choco' || machine.has(keyOf('', p))) name.append(el('span', { className: 'admin', title: ADMIN_HINT, ariaLabel: ADMIN_HINT, role: 'img' }, icon('shield')));
    const removable = action === 'uninstall';
    const picture = icons.get(p.id) || (setting('logos') === 'on' ? logos.get(p.id) : null);
    // A new app from GitHub is asked about first, so it has a button in place of the tick box.
    const fresh = action === 'install' && p.source === 'github' && !here.has(p.id.toLowerCase()) && !isSelf(p);
    const note = p.source === 'github' ? githubNote(p) : null;
    const row = el(removable || fresh ? 'div' : 'label', { className: `row${removable || fresh ? ' act' : ''}${picked.has(key) ? ' on' : ''}`, title: cut ? 'winget shortened this id, so it cannot be selected' : [p.name, p.about, p.id, p.version].filter(Boolean).join('\n') },
      ...(removable || fresh ? [] : [box]),
      picture
        ? el('span', { className: 'tile picture' }, el('img', { src: picture, alt: '' }))
        : el('span', { className: `tile tile${tile(p.id)}`, textContent: [...p.name.replace(/^@/, '')][0].toUpperCase() }),
      el('span', { className: 'name' }, name,
        ...(p.about ? [el('span', { className: 'purpose', textContent: p.about })] : []),
        el('span', { textContent: p.source ? `${p.id} · ${p.source}` : p.id }),
        ...(note ? [el('span', { className: note.failed ? 'where fail' : 'where', textContent: note.text, title: note.text })] : [])),
      versionCell(p, version));
    if (note?.failed && !fresh) row.querySelector('.ver').append(retryButton(note.failed));
    if (fresh) {
      const get = el('button', { className: 'get', textContent: picked.has(key) ? 'In terminal ✕' : note?.failed ? 'Retry' : 'Get', disabled: running });
      get.onclick = () => {
        if (!picked.delete(key)) { getApp(p); return; }
        renderList();
        renderCommand();
      };
      row.append(get);
    }
    if (removable) {
      const button = el('button', { className: 'uninstall', title: isSelf(p) ? 'This is PkgMngr, so it cannot remove itself' : picked.has(key) ? 'Cancel uninstall' : 'Uninstall', ariaLabel: `Uninstall ${p.name}`, ariaPressed: String(picked.has(key)), disabled: running || cut || isSelf(p) }, icon('trash'));
      // It only puts the command in the terminal; Run, then Confirm, starts it.
      button.onclick = () => {
        if (!picked.delete(key)) picked.set(key, { action, id: p.id, source: p.source, name: p.name });
        renderList();
        renderCommand();
      };
      const acts = el('span', { className: 'acts' }, ...(placeOf(p.id) && p.source === 'github' ? [moreButton(p)] : []), button);
      row.append(acts);
    }
    // Store apps need a sign-in to download, and the other managers have no such command.
    if ((p.source === 'winget' || p.source === 'github') && !cut) {
      const get = downloadButton(p);
      if (removable) row.querySelector('.acts').prepend(get);
      else row.querySelector('.ver').append(get);
    }
    row.pkg = p; // for the right-click menu
    box.onchange = () => {
      if (box.checked) {
        picked.set(key, { action, id: p.id, source: p.source, name: p.name });
        askWhere(key);
      } else picked.delete(key);
      row.classList.toggle('on', box.checked);
      renderCommand();
    };
    return row;
  }));
  if (browsing) main.append(categoryTiles());
  if (tab === 'search' && genre && list.rows && !widened) {
    const more = el('button', { className: 'more', textContent: list.busy ? 'Asking winget…' : 'Show more from winget', disabled: list.busy });
    more.onclick = widen;
    main.append(more);
  }
  if (tab === 'search' && finder) main.prepend(suggestions());
  // A web page chose this search, so its owner is worth a second look.
  if (tab === 'search' && linked && list.filter === linked) main.prepend(linkWarning());
  main.scrollTop = scroll;
  loadIcons(genre && tab === 'search' ? rows.slice(0, genre.apps.length) : rows);
  renderStatusBar();
}

function linkWarning() {
  const copy = el('button', { textContent: 'Copy GitHub address' });
  const address = `https://github.com/${linked}`;
  copy.onclick = () => copyText(address);
  return el('div', { className: 'linked', role: 'alert' }, icon('shield'),
    el('span', {}, el('b', { textContent: `A web link opened ${linked}` }), el('small', { textContent: 'Anyone can publish an app. Check the owner before you install.' })),
    copy);
}

// A version that names its own channel says it; a GitHub app otherwise shows the one it follows.
function channelPill(p) {
  const named = (p.available || p.version).match(/(?<![a-z])(nightly|canary|dev|alpha|beta|preview|rc|pre)(?![a-z])/i)?.[1].toLowerCase();
  if (!named && p.source !== 'github') return [];
  const pre = prerelease.has(p.id.toLowerCase());
  const title = named ? `The version is marked "${named}"` : pre ? 'Takes pre-releases too' : 'Takes stable releases only';
  return [el('span', { className: 'pill channel', textContent: named || (pre ? 'pre' : 'stable'), title })];
}

// The GitHub apps for which pre-releases are wanted too.
const prerelease = new Set();

async function setChannel(id, channel) {
  const on = channel === 'pre';
  if (on === prerelease.has(id.toLowerCase())) return;
  try {
    await invoke('set_prerelease', { id, on });
    prerelease[on ? 'add' : 'delete'](id.toLowerCase());
    flash(`${id}: ${on ? 'pre-releases too' : 'stable releases only'}`);
    for (const key of [...picked.keys()]) if (key.endsWith(`\ngithub\n${id}`)) picked.delete(key);
    if (tab === 'search') load('search');
    load('updates');
    renderCommand();
  } catch (error) {
    flash(String(error));
    log('fail', String(error));
  }
}

const channelSwitch = (id) => segments(`Releases of ${id}`, { stable: 'Stable', pre: 'Pre-release' }, prerelease.has(id.toLowerCase()) ? 'pre' : 'stable', (channel) => setChannel(id, channel));

// A new app from GitHub: where it goes and what it is called. It only fills the terminal.
async function askWhere(key) {
  const item = picked.get(key);
  const here = (lists.installed.rows || []).some((p) => p.source === 'github' && p.id.toLowerCase() === item?.id.toLowerCase());
  // PkgMngr updates the copy that is running: there is nothing to choose.
  if (item?.source !== 'github' || item.action !== 'install' || here || item.id.toLowerCase() === SELF.id.toLowerCase()) return;
  let start;
  try {
    start = await invoke('install_defaults', { id: item.id });
  } catch (error) {
    flash(String(error));
    return;
  }
  const text = (value, label) => el('input', { type: 'text', value, ariaLabel: label, spellcheck: false });
  const dir = text(start.dir, 'Install to');
  const name = text(start.name, 'App name');
  const exe = text(start.exe, 'Program file name');
  const check = (checked, label) => {
    const box = el('input', { type: 'checkbox', checked });
    return [box, el('label', { className: 'choice' }, box, el('span', { textContent: label }))];
  };
  const [startMenu, startRow] = check(start.start_menu, 'Add to Start menu');
  const [desktop, desktopRow] = check(start.desktop, 'Add a desktop shortcut');
  const problem = el('p', { className: 'problem', role: 'alert' });
  const browse = el('button', { textContent: 'Browse…', type: 'button' });
  browse.onclick = async () => {
    const parent = await invoke('pick_location').catch((error) => { problem.textContent = String(error); });
    if (parent) dir.value = `${parent.replace(/\\$/, '')}\\${name.value.trim() || start.name}`;
  };
  const cancel = el('button', { textContent: 'Cancel', type: 'button' });
  const add = el('button', { textContent: 'Add to terminal', type: 'submit', className: 'main-action' });
  const form = el('form', {},
    el('h2', { textContent: `Install ${item.name}` }),
    el('small', { textContent: item.id }),
    el('span', { textContent: 'Install to' }), el('div', { className: 'pair' }, dir, browse),
    el('span', { textContent: 'App name' }), name,
    el('span', { textContent: 'Program file name' }), exe,
    el('small', { textContent: 'Updates keep this name, so shortcuts keep working.' }),
    startRow, desktopRow,
    el('small', { textContent: "Windows doesn't let apps pin to the taskbar. Right-click the app in Start and choose Pin to taskbar." }),
    problem,
    el('div', { className: 'buttons' }, cancel, add));
  const dialog = el('dialog', { className: 'install' }, form);
  let added = false;
  form.onsubmit = async (event) => {
    event.preventDefault();
    const options = { dir: dir.value.trim(), name: name.value.trim(), exe: exe.value.trim(), start_menu: startMenu.checked, desktop: desktop.checked };
    try {
      await invoke('check_install', { id: item.id, options });
    } catch (error) {
      problem.textContent = String(error);
      return;
    }
    picked.set(key, { ...item, options });
    added = true;
    dialog.close();
  };
  cancel.onclick = () => dialog.close();
  dialog.onclose = () => {
    // Cancel and Escape take the tick back.
    if (!added) picked.delete(key);
    dialog.remove();
    renderList();
    renderCommand();
  };
  document.body.append(dialog);
  dialog.showModal();
}

// Repositories suggested for a folder the user has.
let finder = null;

function findButton() {
  const button = el('button', { textContent: finder?.busy ? 'Searching GitHub…' : 'Find the repo for a folder…', title: "Searches GitHub for the program's name", disabled: running || Boolean(finder?.busy) });
  button.onclick = async () => {
    finder = { busy: true };
    renderList();
    try {
      finder = await invoke('find_repo');
    } catch (error) {
      finder = null;
      flash(String(error));
      log('fail', String(error));
    }
    renderList();
  };
  return button;
}

// Nothing is chosen for the user: a wrong repository would put other software in the folder.
function suggestions() {
  if (finder.busy) return '';
  const rows = finder.repos.map((repo) => {
    const use = el('button', { textContent: 'Use this', disabled: running });
    use.onclick = () => confirmFolder({ id: repo.id, name: repo.id.split('/')[1] }, finder.path);
    return settingRow('source', repo.id, el('small', { textContent: `★ ${repo.stars}${repo.about ? ` · ${repo.about}` : ''}` }), use);
  });
  const title = rows.length ? `Which one is in ${finder.path}? Check before choosing.` : `GitHub has nothing named ${finder.name}`;
  return el('div', { className: 'settings' }, group(title, rows));
}

// Pictures arrive after the page: draw whichever page shows them again.
const redraw = () => { if (tab === 'collections') renderCollections(); else if (lists[tab]) renderList(); };

// Logos found close together are drawn in one go, not one whole list each.
let logoRedraw = null;
const redrawSoon = () => { logoRedraw ??= setTimeout(() => { logoRedraw = null; redraw(); }, 200); };

// Not when turned off, and not in the tray, where nobody sees them.
const logosWanted = () => setting('logos') === 'on' && !away;

// Apps with no picture on this computer get their maker's logo, a few at a time.
function loadLogos(rows) {
  const ids = rows.filter((p) => p.source === 'winget' && !p.id.endsWith('…') && !logos.has(p.id)).map((p) => p.id);
  logoQueue = [...new Set([...ids, ...logoQueue])]; // the newest page is served first
  // A worker that may not work leaves the queue as it is, so starting one would never end.
  while (logosWanted() && logoWorkers < 3 && logoWorkers < logoQueue.length) logoWorker();
}

async function logoWorker() {
  logoWorkers += 1;
  while (logoQueue.length && logosWanted()) {
    const id = logoQueue.shift();
    if (logos.has(id)) continue;
    logos.set(id, null);
    try {
      const url = await invoke('web_logo', { id });
      if (url) {
        logos.set(id, url);
        redrawSoon();
      }
    } catch { /* the letter stays */ }
  }
  logoWorkers -= 1;
}

// Icons exist only for what is on this computer; other rows keep their letter.
async function loadIcons(rows) {
  if (away) return; // asked for when the window is shown
  // A search result that is not installed keeps its letter: matching it by name would
  // borrow the blank icon a removed program leaves in the Start menu.
  const here = tab === 'search' ? new Set((lists.installed.rows || []).map((p) => p.id.toLowerCase())) : null;
  // Those with no picture here: not installed, or installed and Windows has none ('').
  const bare = () => rows.filter((p) => (here ? !here.has(p.id.toLowerCase()) : icons.get(p.id) === ''));
  // A GitHub app has the icon of its own program.
  const wanted = rows.filter((p) => (p.source === 'github' || !developer(p.source)) && !icons.has(p.id) && (!here || here.has(p.id.toLowerCase()))).map((p) => ({ id: p.id, name: p.name, source: p.source }));
  if (!wanted.length) {
    loadLogos(bare());
    return;
  }
  for (const row of wanted) icons.set(row.id, null);
  let found = {};
  try {
    found = await invoke('app_icons', { rows: wanted });
  } catch {
    return; // the letters stay
  }
  for (const { id } of wanted) icons.set(id, found[id] || '');
  if (Object.keys(found).length) redraw(); // which asks for the logos too
  else loadLogos(bare());
}

// A short message in the status bar that answers a click, then gives way.
let notice = '';
let noticeTimer = 0;
function flash(text) {
  notice = text;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => { notice = ''; renderStatusBar(); }, 2500);
  renderStatusBar();
}

function renderStatusBar() {
  renderIdle();
  const busy = Object.values(lists).some((list) => list.busy);
  $('#activity').classList.toggle('done', Boolean(notice));
  const activity = notice ? notice : running ? $('#count').textContent : busy ? 'Asking your package managers…' : 'Ready';
  $('#activity').textContent = activity;
  $('#activity').classList.toggle('ready', activity === 'Ready');
  const { installed, updates } = lists;
  $('#installed-total').textContent = installed.rows ? `${installed.rows.filter((p) => sourceOn(p.source)).length} installed` : '';
  const waiting = offered().length;
  $('#updates-total').textContent = updates.rows ? `↑ ${waiting} update${waiting === 1 ? '' : 's'}` : '';
  // Every source that was found, once winget has been asked for its version.
  $('#versions').replaceChildren(...(facts.versions.winget === undefined ? [] : sourceNames().map((name) => el('span', {}, span('source', name), versionText(name)))));
}

// Short commands leave the unattended options out of sight; they still run.
function shown(line) {
  // Only package commands are shortened; a setup script is always shown whole.
  if (setting('commands') !== 'short' || !/^(winget|scoop|choco) /.test(line)) return line;
  const tokens = line.match(/'(?:[^']|'')*'|[^\s']+/g);
  const id = tokens.indexOf('--id');
  // Scoop and Chocolatey name the package right after the verb.
  return (id < 0 ? tokens.slice(0, 3) : [tokens[0], tokens[1], '--id', tokens[id + 1]]).join(' ');
}

// Colours one command: program and verb, options, then values.
function highlight(line) {
  const tokens = line.match(/'(?:[^']|'')*'|[^\s']+/g) || [];
  return tokens.flatMap((token, i) => [i ? ' ' : '', el('span', { className: i < 2 ? 'verb' : token.startsWith('--') ? 'flag' : '', textContent: token })]);
}

let previewNumber = 0;
let commandText = '';

async function renderCommand() {
  confirming = false;
  if (!picked.size) restored = false; // nothing left of what was carried over
  const number = ++previewNumber;
  const items = [...picked.values()];
  updateButtons();
  let lines = [];
  let problem = '';
  try {
    if (items.length) lines = await invoke('preview', { items });
  } catch (error) {
    problem = String(error);
  }
  if (number !== previewNumber) return; // a newer selection has replaced this one
  commandText = lines.join(' ; ');
  renderIdle();
  if (!items.length && !$('#log').childElementCount) { // the idle screen says it all
    $('#command').replaceChildren();
    updateButtons();
    return;
  }
  const box = $('#command');
  box.replaceChildren(el('span', { className: 'dim', textContent: 'PS> ' }));
  if (problem) box.append(el('span', { className: 'fail', textContent: problem }));
  else if (!lines.length && $('#log').childElementCount) box.append(el('span', { className: 'dim', textContent: 'Tick packages to build a command.' }));
  lines.forEach((line, i) => {
    if (i) box.append(el('span', { className: 'dim', textContent: ' ;\n    ' }));
    box.append(el('span', { title: line }, ...highlight(shown(line))));
  });
  if (items.length) box.scrollIntoView({ block: 'nearest' });
  updateButtons();
}

// The idle screen lists winget and whatever else is installed; Settings lists the rest.
const sourceNames = () => ['winget', ...facts.sources.filter(([name, found]) => found && name !== 'winget').map(([name]) => name)];
// Unknown until asked; null means it did not answer.
function versionText(name) {
  const version = facts.versions[name];
  return version || (version === undefined ? '–' : 'no answer');
}

// What an empty terminal shows. Unknown values show as a dash until they arrive.
const LOGO = ['█▀█ █▄▀ █▀▀', '█▀▀ █ █ █▄█', '', '█▀▄▀█ █▄ █ █▀▀ █▀█', '█ ▀ █ █ ▀█ █▄█ █▀▄'].join('\n');
const PARCEL = [' ▄▄▄▄▄▄▄▄▄▄▄▄▄▄', ' ████████  █████', ' ████████  █████', ' ▀▀▀▀▀▀▀▀  ▀▀▀▀▀', ' █▌   ▀▀▀▀    ▐█', ' █▌           ▐█', ' █▌           ▐█', ' ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀'].join('\n');

const span = (className, textContent) => el('span', { className, textContent });
const line = (...parts) => el('div', { className: 'line' }, ...parts);
// Lines that only make sense with nothing ticked carry "waiting".
const waiting = (node) => { node.classList.add('waiting'); return node; };
const prompt = () => waiting(line(span('ok bold', 'PS'), ' ', span('verb', 'winget'), span('dim', ' › '), span('cursor', '')));

function counts() {
  const { installed, updates } = lists;
  const minutes = updates.checkedAt ? Math.floor((Date.now() - updates.checkedAt) / 60000) : null;
  return {
    installed: installed.rows ? installed.rows.filter((p) => sourceOn(p.source)).length : '–',
    updates: updates.rows ? offered().length : '–',
    free: facts.system && facts.system.free_gb !== null ? facts.system.free_gb : '–',
    drive: facts.system ? facts.system.drive : 'Disk',
    checked: minutes === null ? '–' : minutes < 1 ? 'just now' : `${minutes} min ago`,
  };
}

function fetchScreen() {
  const c = counts();
  const system = facts.system || { user: '', host: '', os: '–' };
  const fact = (name, value, className = '') => line(span('flag', name.padEnd(10)), span(className, String(value)));
  return [
    el('div', { className: 'fetch' },
      el('div', { className: 'fetch-logo' }, el('pre', { className: 'fetch-art', textContent: LOGO, ariaLabel: 'PkgMngr' }), el('pre', { className: 'fetch-art parcel', textContent: PARCEL, ariaHidden: 'true' })),
      el('div', { className: 'fetch-facts' },
        line(span('verb bold', system.user), '@', span('verb bold', system.host)),
        fact('PkgMngr', facts.version || '–'),
        // Two lines: on one they widen this column and push the graphs under the logo.
        ...(own.state === 'available' ? [fact('', own.detail, 'flag'), fact('', 'available', 'flag')] : []),
        ...(own.state === 'updated' ? [fact('', own.detail, 'ok'), fact('', 'ready: restart', 'ok')] : []),
        fact('OS', system.os),
        ...sourceNames().map((name) => fact(name, versionText(name))),
        fact('Packages', `${c.installed} installed`),
        fact('Updates', `${c.updates} available`, c.updates > 0 ? 'fail' : ''),
        fact('Admin', facts.admin ? 'yes' : 'no'),
        fact(`Disk ${c.drive}`, `${c.free} GB free`),
        fact('Checked', c.checked)),
      meter),
    ...(own.state === 'available' || own.state === 'updated' ? [el('div', { className: 'restart' }, ownButton())] : []),
    waiting(line(span('dim', '\nTick packages to build a command.\n'))),
    prompt(),
  ];
}

// CPU, memory and network beside the facts. One node, so redrawing the screen keeps it.
const meter = el('div', { className: 'meter' });
const past = { cpu: [], down: [], up: [] };
const CELLS = 16;
const bytes = (n) => (n >= 1 << 30 ? `${(n / (1 << 30)).toFixed(1)} GB` : n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`);
function spark(values, value, top) {
  values.push(value);
  if (values.length > CELLS) values.shift();
  const most = top || Math.max(64 * 1024, ...values); // a quiet line stays low
  return values.map((v) => '▁▂▃▄▅▆▇█'[Math.min(7, Math.floor((v / most) * 8))]).join('').padStart(CELLS, '▁');
}

async function readMeter() {
  // A narrow window hides the graphs; they are read once, then only while shown.
  if (document.hidden || away || (meter.childElementCount && !meter.offsetParent)) return;
  const u = await invoke('usage').catch(() => null);
  if (!u) return;
  const head = (name, value) => el('div', { className: 'gauge' }, span('flag', name), span('', value));
  const full = u.total ? Math.round((CELLS * u.used) / u.total) : 0;
  meter.replaceChildren(
    head('cpu', `${u.cpu}%`), el('div', { className: 'graph', textContent: spark(past.cpu, u.cpu, 100) }),
    head('ram', `${(u.used / (1 << 30)).toFixed(1)}/${Math.round(u.total / (1 << 30))} GB`), el('div', { className: 'graph', textContent: '█'.repeat(full) + '░'.repeat(CELLS - full) }),
    head('↓', `${bytes(u.down)}/s`), el('div', { className: 'graph', textContent: spark(past.down, u.down) }),
    head('↑', `${bytes(u.up)}/s`), el('div', { className: 'graph up', textContent: spark(past.up, u.up) }),
    // One total per row: side by side they outgrow the 16 characters and are cut off.
    ...[['↓ total', u.received], ['↑ total', u.sent]].map(([name, n]) =>
      el('div', { className: 'gauge dim', title: `${u.adapter || 'No network'}: since PkgMngr opened` }, span('', name), span('', bytes(n)))));
}
setInterval(readMeter, 1000);
readMeter();

// Always at the top; commands and their output follow below it.
function renderIdle() {
  $('#idle').replaceChildren(...fetchScreen());
  $('#idle').classList.toggle('picking', picked.size > 0 || $('#log').childElementCount > 0);
}

function updateButtons() {
  const run = $('#run');
  const uninstalls = [...picked.values()].filter((p) => p.action === 'uninstall').length;
  const seconds = Math.floor((Date.now() - startedAt) / 1000);
  const elapsed = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
  $('#count').textContent = running ? `Running ${elapsed} · ${jobs.filter((j) => j.ended).length} done` : [`${picked.size} selected`, pickedSize()].filter(Boolean).join(' · ');
  run.replaceChildren(icon(running ? 'stop' : 'play'), running ? 'Stop' : confirming ? (uninstalls ? `Confirm uninstall (${uninstalls})` : `Confirm run (${picked.size})`) : 'Run');
  run.disabled = !running && (!picked.size || !commandText);
  run.title = running ? '' : 'Run (Ctrl+Enter)';
  $('#admin').disabled = running;
  renderStatusBar();
  $('#copy').disabled = !commandText || !picked.size;
  $('#clear').disabled = running || (!picked.size && !$('#log').childElementCount);
}

const MARK = { wait: '', run: '↓', ok: '✓', fail: '!' };

function duration(job) {
  if (!job.started) return '';
  const seconds = Math.round(((job.ended || Date.now()) - job.started) / 1000);
  return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} m ${seconds % 60} s`;
}

// What one line of a compact style says about a command.
function describe(job) {
  const { summary } = job;
  if (job.state === 'wait') return 'waiting';
  if (job.state === 'fail') return [summary && summary.detail, job.result].filter(Boolean).join(' · ');
  if (job.state === 'ok') return [job.to, duration(job)].filter(Boolean).join(' · ');
  const detail = summary ? summary.detail : 'starting';
  return detail; // the bar under it shows the percentage
}

// `[#####-----] 64%`, as package managers draw it; the characters fill whatever width there is.
function textBar(percent) {
  const part = (className, character, share) => {
    const made = el('span', { className, textContent: character.repeat(200) });
    made.style.flexGrow = share;
    return made;
  };
  return el('div', { className: 'textbar', role: 'progressbar', ariaValueNow: String(percent) },
    '[', part('done', '#', percent), part('left', '-', 100 - percent), ']', el('span', { className: 'number', textContent: `${percent}%` }));
}

// Under the terminal while commands run: one block per package, then all of them as one bar.
function renderTotal(batch) {
  const box = $('#total');
  box.hidden = !running;
  if (!running) return;
  const finished = batch.filter((job) => job.ended).length;
  const current = batch.find((job) => job.state === 'run');
  const part = current?.summary?.percent ?? 0;
  const blocks = batch.map((job) => {
    const [mark, className] = { wait: ['□', 'dim'], run: ['▣', 'now'], ok: ['■', 'ok'], fail: ['!', 'fail'] }[job.state];
    const percent = job === current && job.summary?.percent != null ? ` ${job.summary.percent}%` : '';
    return el('span', { className, textContent: `${mark} ${job.name}${percent}` });
  });
  const seconds = Math.floor((Date.now() - startedAt) / 1000);
  const bar = textBar(Math.min(100, Math.round((100 * finished + part) / batch.length)));
  bar.prepend(el('span', { textContent: `(${Math.min(finished + 1, batch.length)}/${batch.length}) total\u00a0\u00a0` }));
  const list = el('div', { className: 'blocks' }, ...blocks);
  box.replaceChildren(el('div', { className: 'line' }, list, el('span', { textContent: `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}` })), bar);
  // A long batch scrolls: keep the one running in sight.
  const now = list.querySelector('.now');
  if (now) list.scrollTop = now.offsetTop - list.offsetTop;
}

// Closing an app can lose work, so the first press only asks.
function restartNote(job) {
  if (job.summary.reboot) return el('div', { className: 'restart', textContent: 'Restart Windows to finish' });
  if (job.reopened) return el('div', { className: 'restart', textContent: job.reopened });
  const button = el('button', { textContent: job.closing ? 'Waiting for it to close…' : job.asked ? `Confirm: close and reopen ${job.name}` : `Restart ${job.name}`, disabled: Boolean(job.closing) });
  button.onclick = async () => {
    if (!job.asked) { job.asked = true; job.failed = ''; renderJobs(); return; }
    job.closing = true;
    renderJobs();
    try {
      const outcome = await invoke('restart_app', { app: { id: job.id, name: job.name } });
      job.reopened = `✓ ${job.name} ${outcome || 'restarted'}`;
      load('installed');
      load('updates');
    } catch (error) {
      job.failed = String(error);
    }
    job.closing = job.asked = false;
    renderJobs();
  };
  const note = job.failed || (job.asked ? 'Anything open in it closes.' : 'to finish the update. It stays in Updates until then.');
  return el('div', { className: 'restart' }, button, el('small', { textContent: ` ${note}` }));
}

// Why it failed, and a button that only ticks the retry: Run still does the work.
function adviceNote(job) {
  const { text, fix } = job.advice;
  const parts = [el('small', { textContent: text })];
  if (fix && !(fix === 'admin' && facts.admin)) {
    const label = fix === 'everyone' ? 'Retry for everyone' : 'Retry';
    const button = el('button', { textContent: facts.admin ? label : `${label} as admin`, disabled: running });
    button.onclick = () => {
      const item = { action: job.action, id: job.id, source: job.source, everyone: fix === 'everyone' };
      picked.set(keyOf(job.action, item), item);
      renderList();
      renderCommand();
      if (!facts.admin) $('#admin').onclick(); // the tick goes with it
      else if (job.action !== 'uninstall') run([keyOf(job.action, item)]); // an uninstall is confirmed with Run
    };
    parts.unshift(button);
  }
  return el('div', { className: 'restart' }, ...parts);
}

function jobView(job, style) {
  const versions = job.to ? (job.from ? `${job.from} → ${job.to}` : job.to) : job.from;
  const restart = !developer(job.source) && job.summary && job.summary.restart && job.state === 'ok';
  const mark = el('span', { className: `mark ${job.state}`, textContent: MARK[job.state] || String(job.number) });
  const raw = job.open ? [el('div', { className: 'raw', textContent: [job.line, job.screen, job.result].filter(Boolean).join('\n') })] : [];
  const note = restart ? [restartNote(job)] : [];
  if (job.advice && job.state === 'fail') note.push(adviceNote(job));
  const bar = job.state === 'run' && job.summary && job.summary.percent !== null ? [textBar(job.summary.percent)] : [];

  let head;
  if (style === 'cards') {
    head = el('button', { className: 'jobhead' }, mark,
      el('span', { className: 'grow' }, el('b', { textContent: job.name }), el('small', { textContent: job.state === 'run' || job.state === 'fail' ? describe(job) : versions })),
      el('small', { textContent: job.state === 'ok' ? duration(job) : job.state === 'wait' ? 'waiting' : '' }));
  } else if (style === 'list') {
    head = el('button', { className: 'jobhead' }, mark, el('span', { className: 'grow', textContent: job.name }),
      el('small', { className: job.state === 'fail' ? 'fail' : '', textContent: describe(job) }));
  } else {
    const steps = job.summary ? job.summary.steps.join(' · ') : '';
    const last = job.state === 'ok' ? el('div', { className: 'ok', textContent: `✓ ${describe(job) || 'done'}` })
      : job.state === 'fail' ? el('div', { className: 'fail', textContent: `! ${describe(job)}` })
        : el('div', { textContent: describe(job) });
    head = el('button', { className: 'jobhead' }, el('span', { className: 'grow' },
      el('span', { className: 'verb', textContent: `› ${job.action} ${job.name}` }),
      ...(steps ? [el('small', { textContent: steps })] : []), last));
  }
  head.ariaExpanded = String(Boolean(job.open));
  head.title = 'Show or hide the full output';
  head.onclick = () => { job.open = !job.open; renderJobs(); };
  return el('div', { className: 'job' }, head, ...note, ...bar, ...raw);
}

function renderJobs() {
  const style = setting('output');
  const output = $('.output');
  const follow = atEnd(output);
  output.dataset.style = style;
  output.classList.toggle('busy', running);
  $('#jobs').replaceChildren(...(style === 'full' ? [] : jobs.map((job) => jobView(job, style))));
  if (follow && style !== 'full') showRunning();
  renderSample();
}

const atEnd = (box) => box.scrollHeight - box.scrollTop - box.clientHeight < 40;
const showRunning = () => $('#jobs').querySelector('.mark.run')?.closest('.job').scrollIntoView({ block: 'nearest' });

// New output of one command changes only its own block.
function renderJob(job) {
  const style = setting('output');
  const old = $('#jobs').children[jobs.indexOf(job)];
  if (style === 'full' || !old) return renderJobs();
  const follow = atEnd($('.output'));
  old.replaceWith(jobView(job, style));
  if (follow) showRunning();
}

// Made-up commands, so a choice in Settings can be seen without running anything.
const sampleJob = (number, name, state, extra) => ({
  number, name, state, action: 'upgrade', from: '1.0', to: '1.1', screen: `Found ${name}\nSuccessfully verified installer hash`,
  line: `winget upgrade --exact --id Sample.${name.replace(/ /g, '')}`, result: '', summary: null, started: 0, ended: 0, open: false, ...extra,
});
const facts1 = (steps, detail, percent = null, restart = false) => ({ steps, detail, percent, restart });
const SAMPLES = [
  sampleJob(1, 'Sample Editor', 'ok', { started: 1000, ended: 42000, result: 'Succeeded.', summary: facts1(['downloaded', 'hash ok', 'installed'], 'Successfully installed', null, true) }),
  sampleJob(2, 'Sample Player', 'run', { summary: facts1(['downloaded', 'hash ok'], 'installing', 64) }),
  sampleJob(3, 'Sample Archiver', 'fail', { result: 'Failed (exit 0x8a150011).', summary: facts1([], 'Installer hash does not match.') }),
  sampleJob(4, 'Sample Viewer', 'wait', {}),
];
const SAMPLE_COMMANDS = ['Sample.Editor', 'Sample.Player'].map((id) =>
  `winget upgrade --exact --id ${id} --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity`);

function renderSample() {
  const shownNow = tab === 'settings' && !running ? sample : null;
  const box = $('#sample');
  $('.output').classList.toggle('previewing', Boolean(shownNow));
  box.replaceChildren();
  if (!shownNow) return;
  box.append(el('div', { className: 'dim', textContent: 'Sample: nothing is run.' }));
  if (shownNow === 'commands') {
    box.append(el('div', {}, el('span', { className: 'dim', textContent: 'PS> ' }),
      ...SAMPLE_COMMANDS.flatMap((line, i) => [...(i ? [el('span', { className: 'dim', textContent: ' ;\n    ' })] : []), el('span', {}, ...highlight(shown(line)))])));
  } else if (setting('output') === 'full') {
    box.append(el('div', { textContent: SAMPLES.slice(0, 2).map((job) => [`> ${job.line}`, job.screen, job.result].filter(Boolean).join('\n')).join('\n\n') }));
  } else {
    box.append(el('div', { className: 'jobs' }, ...SAMPLES.map((job) => jobView(job, setting('output')))));
  }
}

function newJob(item, index) {
  const rows = [lists.updates, lists.installed, lists.search].flatMap((list) => list.rows || []);
  const row = rows.find((p) => p.id === item.id && p.source === item.source);
  return {
    number: index + 1, id: item.id, source: item.source, action: item.action, name: row ? row.name : item.id,
    from: row && item.action !== 'download' ? row.version : '', to: !row || item.action === 'uninstall' ? '' : row.available || (['install', 'download'].includes(item.action) ? row.version : ''),
    state: 'wait', screen: '', line: '', result: '', summary: null, started: 0, ended: 0, open: false,
  };
}

function update(job, kind, text, summary) {
  if (kind === 'command') Object.assign(job, { state: 'run', line: text, started: Date.now() });
  else if (kind === 'screen') Object.assign(job, { screen: text, summary });
  else Object.assign(job, { state: kind, result: text, ended: Date.now() });
}

function log(kind, text, note = true) {
  const box = $('#log');
  const output = $('.output');
  const follow = output.scrollHeight - output.scrollTop - output.clientHeight < 40;
  const last = box.lastElementChild;
  const style = { command: 'verb', ok: 'ok', fail: 'fail' }[kind] || '';
  const line = el('div', { className: note ? `${style} note` : style, textContent: kind === 'command' ? `\n> ${shown(text)}` : text });
  if (kind === 'command') line.title = text;
  line.dataset.kind = kind;
  if (kind === 'screen' && last && last.dataset.kind === 'screen') last.replaceWith(line);
  else box.append(line);
  // A folded terminal (narrow window) opens for anything meant to be read.
  if (note) $('#idle').classList.add('picking');
  while (box.childElementCount > 2000) box.firstElementChild.remove();
  if (follow && (note || setting('output') === 'full')) output.scrollTop = output.scrollHeight;
}

// An update cannot replace files in use, so open apps are asked about before it starts.
async function askToClose(items, again) {
  // GitHub apps are programs with windows too; only pip, npm and cargo packages are left out.
  const upgrades = items.filter((i) => i.action === 'upgrade' && (i.source === 'github' || !developer(i.source)) && i.reopen === undefined);
  if (!tauri || !upgrades.length) return false;
  const open = await invoke('running_apps', { apps: upgrades.map((i) => ({ ...appOf(i), source: i.source })) }).catch(() => []);
  const waiting = upgrades.filter((i) => open.includes(i.id));
  if (!waiting.length) return false;
  const names = waiting.map((i) => i.name || i.id).join(', ');
  const answer = (reopen) => () => {
    $('#open-apps').replaceChildren();
    for (const item of waiting) item.reopen = reopen;
    again();
  };
  const choice = (textContent, onclick, className = '') => Object.assign(el('button', { textContent, className }), { onclick });
  $('#open-apps').replaceChildren(el('div', { className: 'restart' },
    el('small', { textContent: `${names} ${waiting.length === 1 ? 'is' : 'are'} open. One that only hides in the tray when closed is ended. ` }),
    choice('Close, update and reopen', answer(true), 'go'),
    choice('Update anyway', answer(false)),
    choice('Cancel', () => $('#open-apps').replaceChildren())));
  $('#idle').classList.add('picking');
  $('#open-apps').scrollIntoView({ block: 'nearest' });
  return true;
}

// Everything ticked, or only the one being retried.
async function run(only) {
  if (running || starting) return;
  const keys = only || [...picked.keys()];
  const items = keys.map((key) => picked.get(key)).filter(Boolean);
  if (!items.length) return;
  starting = true;
  let asked;
  try {
    asked = await askToClose(items, () => run(only));
  } finally {
    starting = false;
  }
  if (asked) return;
  $('#open-apps').replaceChildren();
  const events = tauri ? new tauri.core.Channel() : {};
  const done = new Set();
  const batch = items.map(newJob);
  jobs.push(...batch);
  showLeftovers(null);
  const removing = items.filter((i) => i.action === 'uninstall' && !developer(i.source));
  events.onmessage = ({ kind, text, index, summary, advice }) => {
    update(batch[index], kind, text, summary);
    if (advice) {
      batch[index].advice = advice;
      log('fail', advice.text, false);
    }
    if (kind === 'screen') renderJob(batch[index]); // many a second
    else renderJobs();
    log(kind, text, false);
    $('#idle').classList.add('picking'); // output has started
    renderTotal(batch);
    if (kind === 'ok') done.add(keys[index]);
  };
  running = true;
  startedAt = Date.now();
  // The bar can stand still for minutes while Windows downloads; the clock shows it is alive.
  const clock = setInterval(() => { updateButtons(); renderTotal(batch); }, 1000);
  renderJobs();
  renderTotal(batch);
  renderList();
  updateButtons();
  try {
    // Windows forgets where a program was once it is uninstalled.
    if (removing.length) await invoke('note_places', { apps: removing.map(appOf) }).catch(() => {});
    await invoke('execute', { items: items.map((item, i) => ({ ...item, name: batch[i].name, from: batch[i].from, to: batch[i].to })), events });
  } catch (error) {
    log('fail', String(error));
  }
  // Messages can arrive just after the call returns.
  await new Promise((resolve) => setTimeout(resolve, 300));
  running = false;
  clearInterval(clock);
  $('#total').hidden = true;
  renderJobs();
  for (const item of items) delete item.reopen; // asked again next time
  for (const key of done) picked.delete(key); // failed ones stay ticked
  icons.clear(); // what is installed may have changed
  renderList();
  await renderCommand();
  refresh(['installed', 'updates', 'machine'].map(load));
  if (tab === 'history') openHistory();
  loadSources(); // one of them may just have been installed
  const gone = items.filter((item, i) => item.action === 'uninstall' && done.has(keys[i]));
  // A pip or npm name would match folders that belong to something else.
  const apps = gone.filter((item) => !developer(item.source)).map(appOf);
  if (apps.length) findLeftovers(apps);
  else unload(); // closed to the tray while the commands ran
}

const appOf = (item) => ({ id: item.id, name: item.name || item.id });

// What the last search found, which lines are ticked, and what was said about each.
let left = null;

async function findLeftovers(apps) {
  try {
    const found = await invoke('find_leftovers', { apps });
    showLeftovers({ ...found, apps: apps.map((a) => a.name), ticked: new Set(), results: new Map(), busy: false }); // nothing starts ticked
    $('#idle').classList.add('picking'); // a folded terminal opens for the list
    $('#leftovers').scrollIntoView({ block: 'nearest' });
  } catch (error) {
    log('fail', `Leftovers could not be searched: ${error}`);
  }
}

// A typed name is a guess, so nothing found this way starts ticked.
async function searchLeftovers(text) {
  try {
    const found = await invoke('find_leftovers_named', { text });
    showLeftovers({ ...found, ticked: new Set(), results: new Map(), busy: false });
    $('#idle').classList.add('picking');
    $('#leftovers').scrollIntoView({ block: 'nearest' });
  } catch (error) {
    log('fail', `Leftovers could not be searched: ${error}`);
  }
}

const megabytes = (bytes) => (bytes < 1048576 ? `${Math.ceil(bytes / 1024)} KB` : `${Math.round(bytes / 1048576)} MB`);

function showLeftovers(found) {
  left = found;
  const box = $('#leftovers');
  if (!left) { box.replaceChildren(); return; }
  const open = (i) => !left.results.has(i) || left.results.get(i); // not yet removed
  const waiting = left.items.filter((_, i) => open(i)).length;
  const parts = [el('div', { className: left.items.length ? 'head' : 'dim', textContent: left.items.length ? `Leftovers found: ${left.items.length}` : 'No leftovers found.' })];
  const row = (l, i) => {
    const gone = left.results.has(i) && !left.results.get(i);
    const mark = el('button', { className: 'mark', textContent: gone ? ' ✓ ' : left.ticked.has(i) ? '[x]' : '[ ]', disabled: gone || left.busy, ariaPressed: String(left.ticked.has(i)), ariaLabel: `Remove ${l.path}` });
    mark.onclick = () => {
      if (!left.ticked.delete(i)) left.ticked.add(i);
      showLeftovers(left);
    };
    const path = el(l.kind === 'folder' && !gone ? 'button' : 'span', { className: 'path', textContent: l.path, title: l.kind === 'folder' && !gone ? 'Open folder' : '' });
    if (l.kind === 'folder' && !gone) path.onclick = () => invoke('open_leftover', { index: i }).catch((error) => log('fail', String(error)));
    const notes = [l.size == null ? '' : megabytes(l.size), l.note, l.admin ? 'needs admin' : ''].filter(Boolean).join(' · ');
    const line = el('div', { className: gone ? 'item gone' : 'item' }, mark, el('span', { className: 'kind', textContent: l.kind }), path, el('span', { className: 'dim', textContent: notes }));
    parts.push(line);
    if (left.results.get(i)) parts.push(el('div', { className: 'fail', textContent: `      ${left.results.get(i)}` }));
  };
  // After several uninstalls, every app is named with what was found for it, even nothing.
  const names = left.apps && left.apps.length > 1 ? left.apps : [];
  if (!names.length) left.items.forEach(row);
  for (const name of names) {
    parts.push(el('div', { className: 'head', textContent: name }));
    const before = parts.length;
    left.items.forEach((l, i) => { if (l.app === name) row(l, i); });
    if (parts.length === before && !left.skipped.some((text) => text.startsWith(`${name}:`))) {
      parts.push(el('div', { className: 'dim', textContent: 'Nothing found.' }));
    }
    for (const text of left.skipped.filter((t) => t.startsWith(`${name}:`))) parts.push(el('div', { className: 'dim', textContent: text }));
  }
  if (!names.length) for (const text of left.skipped) parts.push(el('div', { className: 'dim', textContent: text }));
  if (waiting) {
    const count = [...left.ticked].filter(open).length;
    const remove = el('button', { className: 'go', textContent: left.busy ? 'Removing…' : `Remove ${count}`, disabled: !count || left.busy || running });
    remove.onclick = removeLeftovers;
    const keep = el('button', { textContent: 'Keep all', disabled: left.busy });
    keep.onclick = () => showLeftovers(null);
    parts.push(el('div', { className: 'actions' }, remove, keep),
      el('div', { className: 'dim', textContent: 'Folders go to the Recycle Bin. Registry keys are saved to a .reg file first.' }));
  }
  box.replaceChildren(...parts);
}

async function removeLeftovers() {
  const found = left;
  const picks = [...found.ticked].filter((i) => !found.results.has(i) || found.results.get(i)).map((index) => ({ index, path: found.items[index].path }));
  found.busy = true;
  showLeftovers(found);
  try {
    for (const [i, error] of await invoke('remove_leftovers', { picks })) {
      found.results.set(i, error);
      found.ticked.delete(i);
    }
  } catch (error) {
    log('fail', String(error));
  }
  found.busy = false;
  if (left === found) showLeftovers(found); // unless it was cleared or searched again meanwhile
}

// A tick must not outlive its row, or it would stay in the command with no way to see it.
function prune(kind) {
  if (running) return;
  const present = new Set(lists[kind].rows.map((row) => keyOf(ACTION[kind], row)));
  let changed = false;
  for (const [key, item] of picked) {
    if (item.action === ACTION[kind] && !present.has(key)) changed = picked.delete(key);
  }
  if (changed) renderCommand();
}

async function load(kind) {
  const list = lists[kind];
  if (kind === 'search') genre = null;
  if (list.busy) { list.again = true; return; }
  list.busy = true;
  list.error = '';
  if (kind === 'search') list.rows = null;
  // With nothing to start from, the rows are not the whole list until every source has answered.
  list.partial = !list.rows;
  const redraw = () => { renderHeader(); if (tab === kind || kind === 'machine') renderList(); renderStatusBar(); };
  redraw();
  try {
    // Each source is shown as soon as it answers; the rest keep what they had.
    const answered = tauri ? new tauri.core.Channel() : {};
    answered.onmessage = ({ source, packages }) => {
      list.rows = [...(list.rows || []).filter((p) => p.source !== source), ...packages];
      redraw();
    };
    const { packages, errors } = await invoke('query', { kind, text: list.filter, off: offSources(), answered });
    list.rows = packages;
    list.partial = false;
    list.error = errors.join(' ');
    list.checkedAt = Date.now();
    list.stale = false;
    if (ACTION[kind] && kind !== 'search' && !errors.length) prune(kind);
  } catch (error) {
    list.error = String(error);
    if (list.partial) list.rows = null; // half a list would pass for all of it
    list.partial = false;
  }
  list.busy = false;
  redraw();
  // It may have noticed an app removed another way.
  if (kind === 'installed' && tab === 'history') openHistory();
  if (kind === 'search' && tab === 'search') enter($('main'));
  if (kind === 'installed' && tab === 'collections') renderCollections();
  // A backup opened before the list was in is compared again.
  if (kind === 'installed' && collections.restore.data) compareNow().then(renderCollections);
  if (kind === 'installed') loadPlaces();
  if (kind === 'updates') {
    loadOwn();
    notifyUpdates();
    // What was not known last time is asked again.
    for (const [key, size] of sizes) if (size === null) sizes.delete(key);
    loadSizes();
  }
  if (list.again) { list.again = false; load(kind); }
}

const size = (bytes) => (bytes ? megabytes(bytes) : 'empty');
const counted = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;

async function renderAbout() {
  const [version, data] = await Promise.all([invoke('version'), invoke('data_info')]);
  if (tab !== 'about') return;
  $('#status').textContent = `Version ${version}`;
  const pill = (text) => el('span', { className: 'pill', textContent: text });
  const action = (name, label, run) => {
    const made = iconize(el('button'), name, label);
    made.onclick = run;
    return made;
  };
  const feature = (name, title, note) => el('div', { className: 'feature' }, icon(name), el('b', { textContent: title }), el('small', { textContent: note }));
  const held = (name, value) => el('div', { className: 'held' }, el('span', { textContent: name }), el('small', { textContent: value }));
  const note = (text) => el('p', { textContent: text });

  const card = el('section', { className: 'group hero' },
    document.querySelector('.titlebar .logo').cloneNode(true),
    el('b', { className: 'app-name', textContent: 'PkgMngr' }),
    el('small', { textContent: 'A light package manager for Windows' }),
    el('div', { className: 'pills' }, pill(version), pill('Portable'), pill('winget · Scoop · Chocolatey · pip · npm · cargo · GitHub')));

  const folder = data ? el('section', { className: 'group folder' },
    el('div', { className: 'where' }, icon('folder'),
      el('span', { className: 'what' }, el('b', { textContent: 'App data folder' }), el('small', { textContent: data.path, title: data.path })),
      action('folder', 'Open the folder', () => invoke('open_data_folder').catch((error) => log('fail', String(error)))),
      action('copy', 'Copy the folder path', () => navigator.clipboard.writeText(data.path).then(() => flash('✓ Path copied'), () => flash('Could not copy the path')))),
    held('Settings', size(data.settings_bytes)),
    held('Backups', `${counted(data.backups, 'app backup')} · ${counted(data.registry_files, 'registry file')}`),
    held('Logos', data.logos ? `${counted(data.logos, 'logo')} · ${size(data.logo_bytes)}` : 'none')) : '';

  const [title, detail] = {
    unchecked: ['Checking for updates…', ''],
    current: ['PkgMngr is up to date', ''],
    available: [`Update available: ${own.detail}`, ''],
    updated: [`Updated to ${own.detail}`, 'Restart to use it'],
    failed: ['Could not check for updates', own.detail],
  }[own.state];
  const update = el('section', { className: `group folder${own.state === 'available' ? ' new' : ''}` },
    el('div', { className: 'where' }, icon('updates'),
      el('span', { className: 'what' }, el('b', { textContent: title }), ...(detail ? [el('small', { textContent: detail })] : []), el('small', { textContent: own.path, title: own.path })),
      own.state === 'available' || own.state === 'updated' ? ownButton() : action('updates', 'Check again', () => load('updates'))));

  $('main').replaceChildren(el('div', { className: 'about' }, card, update,
    el('div', { className: 'features' },
      feature('commands', 'See every command', 'Nothing runs until you press Run'),
      feature('trash', 'Clean uninstall', 'Cleanup finds old leftovers too'),
      feature('restore', 'Back up', 'Restore after reinstalling Windows')),
    folder,
    el('section', { className: 'notes' },
      note('History lists the last 500 installs, updates and removals run from PkgMngr. It is kept in the app data folder.'),
      note('Keys: Ctrl+F finds, F5 refreshes, Ctrl+Enter presses Run.'),
      note('A shield marks apps installed for all users; changing them usually asks for admin rights. Run accepts package and source agreements, as each command shows.'),
      note('With Logos set to Download, logos for apps with no picture on this PC are fetched from their makers’ websites, so each maker can tell that this PC listed their app.'))));
}

function show(next) {
  tab = next;
  sample = null;
  source = '';
  $('.search').value = lists[tab] ? lists[tab].filter : '';
  $('main').replaceChildren();
  $('#status').textContent = $('#status').className = '';
  $('#sources').replaceChildren();
  renderHeader();
  renderList();
  renderSample();
  if (tab === 'about') renderAbout();
  else if (tab === 'settings') renderSettings();
  else if (tab === 'collections') openCollections();
  else if (tab === 'cleanup') renderCleanup();
  else if (tab === 'history') openHistory();
  else if (tab === 'search') $('.search').focus();
  enter($('main'));
}

function search() {
  if (tab !== 'search') load(tab);
  else if (lists.search.filter.trim()) load('search');
}

// Choices are kept by the web view; `values` names the default first. A "list" is a drop-down.
const SETTINGS = {
  look: { title: 'Theme', note: 'Shapes, type and accent', options: { default: 'Default', terminal: 'Terminal' } },
  theme: { title: 'Mode', note: 'Auto follows Windows', options: { system: 'Auto', light: 'Light', dark: 'Dark' } },
  material: { title: 'Material', note: 'Mica needs Windows 11', options: { acrylic: 'Acrylic', mica: 'Mica', micaalt: 'Mica Alt', solid: 'Solid' } },
  rows: { title: 'Row height', note: 'How tall each package is in a list', options: { compact: 'Compact', normal: 'Normal', comfortable: 'Comfortable' }, initial: 'normal' },
  logos: { title: 'Logos', note: "From app makers' websites, which see the request", options: { on: 'Download', off: 'Off' } },
  output: { title: 'While running', note: 'How progress looks', options: { cards: 'Cards', list: 'Checklist', tidy: 'Tidy log', full: 'Full log' }, initial: 'tidy' },
  commands: { title: 'Commands', note: 'Full, or without the options', options: { full: 'Full', short: 'Short' }, initial: 'short' },
  startup: { title: 'Start with Windows', note: 'Waits in the tray', options: { off: 'Off', on: 'On' } },
  tray: { title: 'Close to tray', note: 'Closing keeps it running', options: { on: 'On', off: 'Off' }, initial: 'off' },
  notify: { title: 'Notifications', note: 'When updates appear', options: { on: 'On', off: 'Off' } },
  links: { title: 'Add to PkgMngr', note: 'Open such links from web pages', options: { on: 'On', off: 'Off' } },
  debug: { title: 'Debug', note: 'Show each command; kept in debug.log', options: { off: 'Off', on: 'On' } },
};
const GROUPS = { Appearance: ['look', 'theme', 'material', 'rows', 'logos'], Terminal: ['output', 'commands'], Windows: ['startup', 'tray', 'notify'], Links: ['links'], Troubleshooting: ['debug'] };
const setting = (key) => {
  const stored = localStorage.getItem(key);
  const { options, initial } = SETTINGS[key];
  return stored in options ? stored : initial || Object.keys(options)[0];
};
const prefersLight = matchMedia('(prefers-color-scheme: light)');
const applyRows = () => { document.documentElement.dataset.rows = setting('rows'); };

async function applyMaterial() {
  const material = setting('material');
  const root = document.documentElement;
  root.dataset.material = material;
  const failed = (error) => {
    root.dataset.material = 'acrylic';
    log('fail', `Material not changed: ${error}`);
    if (material === 'glass') invoke('set_material', { material: 'acrylic', dark: root.dataset.theme !== 'light' }).catch(() => {});
  };
  try {
    await invoke('set_material', { material, dark: root.dataset.theme !== 'light' });
    if (material !== 'glass') return;
    await new Promise((resolve) => setTimeout(resolve, 1500));
    if (setting('material') !== 'glass') return;
    const warning = await invoke('glass_status');
    if (warning) log('fail', warning);
  } catch (error) {
    failed(error);
  }
}

function applyDebug() {
  invoke('set_debug', { on: setting('debug') === 'on' }).catch((error) => log('fail', `Debug not set: ${error}`));
}

// Windows is told at every start, so a moved exe is found again.
function applyLinks() {
  invoke('set_links', { on: setting('links') === 'on' }).catch((error) => log('fail', `Links not set up: ${error}`));
}

// The repository the last link named, for the warning on its search.
let linked = '';

// The window is in the tray: nothing on it needs drawing every second.
let away = false;
const CHECK_EVERY = 6 * 60 * 60 * 1000;

function applyWindows() {
  // Until a choice is made, the first close asks for one.
  invoke('set_tray', { on: setting('tray') === 'on', ask: localStorage.getItem('tray') === null });
  invoke('set_startup', { on: setting('startup') === 'on' }).catch((error) => log('fail', `Start with Windows not set: ${error}`));
}

// Asked on the first close only; the answer is the "Close to tray" setting.
function askTray() {
  if ($('dialog.ask')) return;
  const stay = el('button', { textContent: 'Keep in tray', className: 'main-action', type: 'button' });
  const quit = el('button', { textContent: 'Close', type: 'button' });
  const dialog = el('dialog', { className: 'install ask' }, el('form', {},
    el('h2', { textContent: 'Keep PkgMngr in the tray?' }),
    el('small', { textContent: 'In the tray it goes on checking for updates. You can change this in Settings.' }),
    el('div', { className: 'buttons' }, quit, stay)));
  const answer = (value) => () => {
    dialog.close();
    choose('tray', value); // tells the window before it is asked to close again
    $('#close').onclick();
  };
  stay.onclick = answer('on');
  quit.onclick = answer('off');
  dialog.onclose = () => dialog.remove(); // Escape leaves the window open and asks next time
  document.body.append(dialog);
  dialog.showModal();
}

// Once for each new update, and not while the user is looking at the window.
function notifyUpdates() {
  const rows = offered();
  const found = rows.map((p) => `${p.source}:${p.id}@${p.available}`);
  let seen = [];
  try { seen = JSON.parse(localStorage.getItem('notified')) || []; } catch { /* start afresh */ }
  const fresh = found.filter((key) => !seen.includes(key));
  // A source that failed has not lost its updates.
  localStorage.setItem('notified', JSON.stringify(lists.updates.error ? [...new Set([...seen, ...found])] : found));
  if (!fresh.length || setting('notify') !== 'on' || (!away && document.hasFocus())) return;
  const mine = rows.find(isSelf);
  const others = rows.length - (mine ? 1 : 0);
  const parts = [...(mine ? [`PkgMngr ${mine.available}`] : []), ...(others ? [`${others} package update${others === 1 ? '' : 's'}`] : [])];
  invoke('notify', { title: 'Updates available', text: `${parts.join(' and ')}. Click to see them.` });
}

// In the tray the page is closed to free its memory, and built again when opened. What it
// holds is noted first. It stays while commands run or something waits for an answer.
let session = 0; // a note from an earlier start of the app is not read back

async function unload() {
  if (!tauri || !away || running || left || $('dialog[open]') || $('#open-apps').childElementCount) return;
  const lines = [...$('#log').children].map((l) => [l.dataset.kind, l.className, l.textContent, l.title]);
  localStorage.setItem('unloaded', JSON.stringify({ session, tab, picked: [...picked], restored, jobs, lines, search: lists.search.filter }));
  await invoke('unload');
}

function reload() {
  const note = localStorage.getItem('unloaded');
  localStorage.removeItem('unloaded');
  try {
    const kept = JSON.parse(note);
    if (!kept || kept.session !== session) return;
    for (const [key, item] of kept.picked) picked.set(key, item);
    ({ tab, jobs, restored } = kept);
    lists.search.filter = kept.search;
    for (const [kind, className, textContent, title] of kept.lines) {
      const line = el('div', { className, textContent, title });
      line.dataset.kind = kind;
      $('#log').append(line);
    }
  } catch {
    // A damaged note only loses the ticks and the output.
  }
}

// An "Add to PkgMngr" link only searches: the user still ticks and runs.
async function takeLink() {
  const repo = await invoke('take_link').catch(() => null);
  if (repo === null) return;
  if (!repo) { flash('That link was not understood'); return; }
  lists.search.filter = repo;
  linked = repo;
  show('search');
  load('search');
  flash(`From a link: ${repo}`);
}

// Markdown for a developer's README; the page it leads to opens the app.
const badge = (id) => `[![Add to PkgMngr](https://img.shields.io/badge/Add%20to-PkgMngr-blue)](https://sailhighsea.github.io/PkgMngr/add/?repo=${id})`;

async function applyTheme() {
  const theme = setting('theme');
  const auto = theme === 'system';
  // null hands the window back to Windows, so the media query reports the real preference.
  await invoke('set_theme', { dark: auto ? null : theme === 'dark' });
  const root = document.documentElement;
  root.dataset.theme = auto ? (prefersLight.matches ? 'light' : 'dark') : theme;
  root.dataset.look = setting('look') === 'terminal' ? 'terminal' : '';
}

const settingRow = (name, title, note, control) => el('div', { className: 'setrow' },
  el('span', { className: 'ico' }, icon(name)),
  el('span', { className: 'grow' }, el('span', { textContent: title }), note),
  ...(control ? [control] : []));
const group = (title, rows) => el('section', {}, el('h2', { textContent: title }), el('div', { className: 'group' }, ...rows));

function sourceList() {
  return group('Sources', facts.sources.map(([name, found]) => {
    const note = el('small', { className: found ? 'found' : '', textContent: found ? (facts.versions[name] || 'Installed') : 'Not installed' });
    const setup = SETUP[name];
    let button = null;
    if (found) {
      const on = !offSources().includes(name);
      const option = (label, value) => {
        const made = el('button', { textContent: label, ariaPressed: String(on === value) });
        made.onclick = () => { if (on !== value) setSource(name, value); };
        return made;
      };
      button = el('div', { className: 'seg', role: 'group', ariaLabel: SOURCE_TITLES[name] || name }, option('On', true), option('Off', false));
    } else if (setup) {
      const item = { action: 'install', id: setup.id, source: setup.source };
      const key = keyOf(item.action, item);
      button = el('button', { textContent: picked.has(key) ? 'Press Run' : 'Install', disabled: running || picked.has(key), title: setup.note });
      button.onclick = () => {
        picked.set(key, item);
        sample = null;
        renderSample();
        renderCommand();
        renderSettings();
      };
      note.textContent += ` · ${setup.note}`;
    }
    return settingRow('source', SOURCE_TITLES[name] || name, note, button);
  }));
}
const SOURCE_TITLES = { winget: 'winget', scoop: 'Scoop', choco: 'Chocolatey', pip: 'pip', npm: 'npm', cargo: 'cargo' };

// How to get a missing source. The command appears in the terminal and waits for Run.
const SETUP = {
  scoop: { id: 'scoop', source: 'setup', note: 'Runs the installer script from get.scoop.sh, for your user only' },
  npm: { id: 'OpenJS.NodeJS.LTS', source: 'winget', note: 'Installs Node.js with winget' },
  choco: { id: 'Chocolatey.Chocolatey', source: 'winget', note: 'Installed with winget; asks for admin rights' },
};

// Asking for versions starts every tool again, so it waits until the lists are in.
const refresh = (loading) => Promise.allSettled(loading).then(loadVersions);

async function loadCategories() {
  categories = await invoke('categories').catch(() => []) || [];
  if (tab === 'search') renderList();
}

async function loadVersions() {
  facts.versions = Object.fromEntries(await invoke('versions'));
  if (tab === 'settings') renderSettings();
  renderStatusBar();
}

async function loadSources() {
  facts.sources = await invoke('sources');
  if (tab === 'settings') renderSettings();
  renderStatusBar();
}

function choose(key, value) {
  localStorage.setItem(key, value);
  saveSettings();
  if (key === 'theme' || key === 'look') applyTheme();
  else if (key === 'material') applyMaterial();
  else if (key === 'links') applyLinks();
  else if (key === 'debug') applyDebug();
  else if (key === 'rows') applyRows();
  else if (key === 'startup' || key === 'tray') applyWindows();
  else if (key === 'notify') { /* read when updates arrive */ }
  else renderCommand(); // also redraws the idle screen
  sample = key === 'output' || key === 'commands' ? key : key === 'look' || key === 'theme' || key === 'material' ? sample : null;
  renderJobs(); // and the sample
  renderSettings();
}

function control(key) {
  const { title, list, options } = SETTINGS[key];
  if (list) {
    const select = el('select', { id: `set-${key}`, ariaLabel: title },
      ...Object.entries(options).map(([value, label]) => el('option', { value, textContent: label })));
    select.value = setting(key);
    select.onchange = () => choose(key, select.value);
    return select;
  }
  return el('div', { className: 'seg', role: 'group', ariaLabel: title }, ...Object.entries(options).map(([value, label]) => {
    const button = el('button', { textContent: label, ariaPressed: String(setting(key) === value) });
    button.onclick = () => choose(key, value);
    return button;
  }));
}

// The theme is picked from a picture of each.
function lookCards() {
  return el('div', { className: 'looks', role: 'group', ariaLabel: SETTINGS.look.title }, ...Object.entries(SETTINGS.look.options).map(([value, label]) => {
    const picture = el('span', { className: `picture of-${value}`, ariaHidden: 'true' }, el('span', { textContent: value === 'terminal' ? '~/_' : '' }), el('i'), el('i'));
    const card = el('button', { ariaPressed: String(setting('look') === value) }, picture, el('span', { textContent: label }));
    card.onclick = () => choose('look', value);
    return card;
  }));
}

function renderSettings() {
  const focused = document.activeElement && document.activeElement.id;
  $('#status').textContent = 'Changes are saved at once.';
  $('main').replaceChildren(el('div', { className: 'settings' },
    ...Object.entries(GROUPS).map(([title, keys]) => group(title, keys.map((key) => (key === 'look' ? lookCards()
      : settingRow(key, SETTINGS[key].title, el('small', { textContent: SETTINGS[key].note }), control(key)))))),
    sourceList(),
    el('p', { className: 'sources-note', textContent: 'Off hides a source from Search, Installed, Updates and the badge. Nothing is uninstalled.' })));
  if (focused && $(`#${focused}`)) $(`#${focused}`).focus(); // arrow keys keep working on a drop-down
}

$('.search').oninput = () => {
  if (!lists[tab]) return;
  lists[tab].filter = $('.search').value;
  if (tab !== 'search') renderList();
};
$('.search').onkeydown = (event) => { if (event.key === 'Enter' && !event.ctrlKey && tab === 'search') search(); };

// F5 and Ctrl+F would otherwise reload the page and open the web view's find bar.
document.addEventListener('keydown', (event) => {
  const ctrl = event.ctrlKey && !event.altKey && !event.shiftKey; // AltGr is Ctrl+Alt
  const key = event.key.toLowerCase();
  const find = ctrl && key === 'f';
  const refresh = key === 'f5' || (ctrl && key === 'r');
  const go = ctrl && key === 'enter';
  if (!find && !refresh && !go) return;
  event.preventDefault();
  if (event.repeat || $('dialog[open]')) return; // a held key must not confirm an uninstall
  if (find) {
    if (!lists[tab]) show('search');
    $('.search').focus();
    $('.search').select();
  } else if (refresh) {
    if (tab === 'history') openHistory();
    else if (tab === 'cleanup') scanCleanup();
    else if (lists[tab]) search();
  } else if (!running) $('#run').click(); // never Stop
});
$('#action').onclick = search;
$('#admin').onclick = async () => {
  try {
    // The elevated copy picks up the ticks and the open page from here.
    await saveSettings({ restore: JSON.stringify({ tab, picked: [...picked] }) });
    await invoke('restart_as_admin');
  } catch (error) {
    saveSettings();
    log('fail', String(error));
  }
};
$('#clear').onclick = () => { $('#open-apps').replaceChildren(); picked.clear(); restored = false; jobs = []; showLeftovers(null); renderJobs(); $('#log').replaceChildren(); renderIdle(); renderList(); renderCommand(); flash('✓ Cleared'); };
$('#copy').onclick = () => navigator.clipboard.writeText(commandText)
  .then(() => flash('✓ Command copied'), () => flash('Could not copy the command'));
$('#run').onclick = (event) => {
  if (running) { invoke('stop'); return; }
  if (event.detail > 1) return; // a double click must not confirm an uninstall
  if (!confirming && (restored || [...picked.values()].some((p) => p.action === 'uninstall'))) {
    confirming = true;
    updateButtons();
  } else {
    confirming = false;
    restored = false;
    run();
  }
};
$('.split').onpointerdown = (down) => {
  const split = down.currentTarget;
  const term = $('.term');
  // The handle is upright beside the terminal and flat above it.
  const beside = split.offsetHeight > split.offsetWidth;
  const start = beside ? term.offsetWidth : term.offsetHeight;
  split.setPointerCapture(down.pointerId);
  split.onpointermove = (move) => {
    if (beside) term.style.width = `${start + down.clientX - move.clientX}px`;
    else term.style.height = `${start + down.clientY - move.clientY}px`;
  };
  split.onlostpointercapture = () => { split.onpointermove = null; };
};

if (tauri) {
  const appWindow = tauri.window.getCurrentWindow();
  $('#minimize').onclick = () => appWindow.minimize();
  $('#maximize').onclick = () => appWindow.toggleMaximize();
  $('#close').onclick = () => {
    // In the tray the commands carry on.
    if (running && setting('tray') !== 'on') log('fail', 'Stop the commands, or wait for them, before closing.');
    else appWindow.close();
  };
}

// Kept in a file as well, because the elevated copy has its own browser storage.
const SHARED = ['rows', 'debug', 'off', 'output', 'commands', 'look', 'theme', 'material', 'logos', 'links', 'startup', 'tray', 'notify', 'ignored'];

function saveSettings(extra = {}) {
  const settings = { ...extra };
  for (const key of SHARED) {
    const value = localStorage.getItem(key);
    if (value !== null) settings[key] = value;
  }
  return invoke('save_settings', { settings }).catch((e) => log('fail', `Settings not saved: ${e}`));
}

// Terminal was once one of the themes, beside light and dark.
function splitTheme() {
  if (localStorage.getItem('theme') !== 'terminal') return;
  localStorage.setItem('look', 'terminal');
  localStorage.setItem('theme', 'system');
}

async function restoreSettings() {
  let saved;
  try {
    saved = await invoke('load_settings');
  } catch (error) {
    log('fail', String(error)); // the file is kept; nothing is saved over it
    return;
  }
  if (!saved) return saveSettings();
  for (const key of SHARED) {
    if (saved[key]) localStorage.setItem(key, saved[key]);
  }
  if (!saved.restore) return;
  try {
    const restore = JSON.parse(saved.restore);
    for (const [key, item] of restore.picked) picked.set(key, item);
    tab = restore.tab;
    restored = picked.size > 0;
    if (restored) log('info', `${picked.size} ticked before the restart. Check the commands, then confirm Run.`);
  } catch {
    // A damaged note only loses the ticks.
  }
  await saveSettings(); // used once
}

async function start() {
  await restoreSettings();
  splitTheme();
  if (tauri) {
    session = await invoke('session');
    reload();
    if (await invoke('take_updates')) tab = 'updates';
  }
  renderJobs();
  // Listening first, and on before anything is asked, so that nothing is missed.
  if (tauri) await tauri.event.listen('debug', ({ payload }) => log('info', payload));
  if (setting('debug') === 'on') await invoke('set_debug', { on: true }).catch((error) => log('fail', `Debug not set: ${error}`));
  prefersLight.onchange = applyTheme;
  await applyTheme();
  applyRows();
  applyMaterial();
  applyLinks();
  applyWindows();
  away = await invoke('is_away');
  show(tab);
  renderCommand();
  if (tauri) {
    tauri.event.listen('link', takeLink);
    tauri.event.listen('ask-tray', askTray);
    tauri.event.listen('hidden', () => { away = true; unload(); });
    // What was put off in the tray: icons and logos come with the redraw, then the sizes.
    tauri.event.listen('shown', () => { away = false; redraw(); loadSizes(); });
    tauri.event.listen('updates', () => { invoke('take_updates'); show('updates'); });
    tauri.event.listen('check', () => { if (!running) load('updates'); });
    setInterval(() => { if (!running) load('updates'); }, CHECK_EVERY);
  }
  takeLink();
  const admin = await invoke('is_admin');
  $('#elevated').textContent = admin ? 'Administrator' : 'Standard user';
  $('#elevated').classList.toggle('admin-on', admin);
  $('#admin').hidden = admin;
  $('#admin-mark').replaceChildren(icon('shield'));
  $('#admin-mark').hidden = !admin;
  facts.admin = admin;
  invoke('version').then((version) => {
    facts.version = version;
    $('#version').textContent = version;
    renderStatusBar();
  });
  loadSources();
  loadCategories();
  loadOwn(); // where the exe is, before the first check answers
  invoke('prereleases').then((ids) => { for (const id of ids || []) prerelease.add(id.toLowerCase()); renderList(); }).catch(() => {});
  invoke('system_info').then((system) => { facts.system = system; renderStatusBar(); });
  // Cached lists first, then a fresh query for each.
  const loading = [];
  for (const kind of ['installed', 'updates', 'machine']) {
    const rows = await invoke('cached', { kind });
    if (rows) Object.assign(lists[kind], { rows, stale: true });
    loading.push(load(kind));
  }
  if (lists.search.filter) load('search');
  refresh(loading).then(unload); // started in the tray, or checking from there
}

start();
