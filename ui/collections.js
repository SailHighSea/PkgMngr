// The Collections tab: saved app lists, a backup before reinstalling Windows, and
// putting things back afterwards. It only ever ticks packages; Run does the work.
// Loaded before app.js and uses its helpers, which exist by the time any of this runs.

const collections = {
  view: 'lists',
  lists: null, // null until read; stays null if the file cannot be read
  current: 0,
  off: new Set(), // unticked lines of the collection shown
  folded: new Set(), // groups of a collection that are closed
  undo: null, // the app last taken out of a collection
  pasting: false,
  deleting: false,
  backup: { rows: null, group: 'mine', off: new Set() },
  restore: { file: '', data: null, result: null, off: new Set(), remove: new Set() },
  note: '',
  error: '',
};

const VIEWS = { lists: 'Collections', backup: 'Back up', restore: 'Restore' };

async function openCollections() {
  const state = collections;
  state.note = state.error = '';
  state.deleting = false;
  renderCollections();
  if (state.lists === null) {
    try {
      state.lists = await invoke('load_collections');
    } catch (error) {
      state.error = String(error);
    }
    renderCollections();
  }
}

// Runs something that may fail and says what happened above the page.
async function attempt(work) {
  collections.note = collections.error = '';
  try {
    await work();
  } catch (error) {
    collections.error = String(error);
  }
  renderCollections();
}

const installedRows = () => lists.installed.rows || [];
// Sources answer one at a time: an app is only missing once all of them have.
const installedKnown = () => Boolean(lists.installed.rows) && !lists.installed.partial;
const sameId = (a, b) => a.toLowerCase() === b.toLowerCase();
// A Store package shows as `MSIX\Name_version_…`; a pasted command names it `Name`.
const onThisPc = (app) => installedRows().find((p) => (developer(p.source) || developer(app.source)
  // A pip or npm package is only itself, whatever else shares its name.
  ? p.source === app.source && sameId(p.id, app.id)
  : sameId(p.id, app.id)
    || p.id.toLowerCase().startsWith(`msix\\${app.id.toLowerCase()}_`)
    || (app.name !== app.id && p.name === app.name)));

function button(text, run, className = '', disabled = false) {
  const made = el('button', { textContent: text, className, disabled });
  made.onclick = run;
  return made;
}

function segments(label, options, chosen, choose) {
  return el('div', { className: 'seg', role: 'group', ariaLabel: label }, ...Object.entries(options).map(([value, text]) => {
    const made = el('button', { textContent: text, ariaPressed: String(value === chosen) });
    made.onclick = () => choose(value);
    return made;
  }));
}

const iconButton = (name, label, run, disabled = false) => iconize(button('', run, '', disabled), name, label);

// "Select all" and "Unselect all" for lines that start ticked: `off` holds the unticked.
const allOrNone = (off, keys) => [
  iconButton('selectAll', 'Select all', () => { for (const key of keys) off.delete(key); renderCollections(); }, keys.every((key) => !off.has(key))),
  iconButton('selectNone', 'Unselect all', () => { for (const key of keys) off.add(key); renderCollections(); }, keys.every((key) => off.has(key))),
];

// A line with a checkbox; `set` holds the keys that differ from how lines start.
function checkLine(name, tag, set, key, startsOn, { disabled = false, tone = '' } = {}) {
  const box = el('input', { type: 'checkbox', checked: !disabled && startsOn !== set.has(key), disabled });
  box.onchange = () => {
    if (box.checked === startsOn) set.delete(key);
    else set.add(key);
    renderCollections();
  };
  return el('label', { className: 'check' }, box, el('span', { className: 'what', textContent: name, title: name }), tag ? el('span', { className: `tag ${tone}`, textContent: tag }) : '');
}

const empty = (text) => el('p', { className: 'hint', textContent: text });

// Puts commands in the terminal. Run (and Confirm, for removals) starts them.
function tickAll(items, skipped) {
  if (running) { collections.error = 'Wait for the commands to finish.'; renderCollections(); return; }
  picked.clear();
  for (const item of items) picked.set(keyOf(item.action, item), item);
  renderList();
  renderCommand();
  collections.note = [items.length ? `${items.length} in the terminal: check them, then press Run.` : 'Nothing to do.', skipped ? `${skipped} already done, skipped.` : ''].join(' ');
  renderCollections();
}

async function keep(change) {
  const next = structuredClone(collections.lists);
  change(next);
  await invoke('save_collections', { lists: next });
  collections.lists = next;
}

function addCollection(name, items) {
  return keep((all) => {
    let unique = name.trim() || 'My collection';
    for (let n = 2; all.some((c) => c.name === unique); n++) unique = `${name} ${n}`;
    all.push({ name: unique, items });
  }).then(() => {
    collections.current = collections.lists.length - 1;
    collections.off.clear();
    collections.pasting = false;
  });
}

// The groups of a collection, what still needs doing first.
const STATES = { missing: 'Not on this PC', drop: 'To remove', here: 'Installed', gone: 'Already removed', all: 'Apps' };

function stateOf(item, found) {
  if (!installedKnown()) return 'all';
  if (item.action === 'install') return found ? 'here' : 'missing';
  return found ? 'drop' : 'gone';
}

// Ticks go by position, so the lines after a removed or returned one move with it.
const shifted = (off, from, by) => new Set([...off].filter((i) => by > 0 || i !== from).map((i) => (i >= from ? i + by : i)));

// Takes an app out of the collection only; nothing is uninstalled.
function removeFromCollection(index) {
  const state = collections;
  const at = state.current;
  const item = state.lists[at].items[index];
  return attempt(async () => {
    await keep((all) => all[at].items.splice(index, 1));
    state.off = shifted(state.off, index, -1);
    state.undo = { at, index, item, list: state.lists[at].name };
  });
}

function undoLine(state) {
  const { undo } = state;
  if (!undo || undo.at !== state.current) return [];
  return [el('div', { className: 'undo' }, el('span', { className: 'what', textContent: `${undo.item.name} removed from ${undo.list}.` }),
    button('Undo', () => attempt(async () => {
      await keep((all) => all[undo.at].items.splice(undo.index, 0, undo.item));
      state.off = shifted(state.off, undo.index, 1);
      state.undo = null;
    })))];
}

function collectionLine(state, item, found, index) {
  const app = found || item;
  const box = el('input', { type: 'checkbox', checked: !state.off.has(index) });
  box.onchange = () => {
    if (box.checked) state.off.delete(index);
    else state.off.add(index);
    renderCollections();
  };
  return el('div', { className: 'check member' },
    el('label', {}, box, appIcon(app), el('span', { className: 'what' }, el('b', { textContent: app.name, title: app.name }), el('small', { textContent: item.source || 'by hand' }))),
    iconButton('close', 'Remove from this collection', () => removeFromCollection(index)));
}

function collectionGroups(state, list) {
  if (!list.items.length) return [empty('No apps in this collection. Right-click an app and choose "Add to collection".')];
  const rows = list.items.map((item, index) => {
    const found = onThisPc(item);
    return { item, found, index, state: stateOf(item, found) };
  });
  pictures(rows.map((r) => r.found || r.item));
  return Object.entries(STATES).flatMap(([key, title]) => {
    const group = rows.filter((r) => r.state === key);
    if (!group.length) return [];
    const folded = state.folded.has(key);
    const head = button(`${title} · ${group.length}`, () => {
      if (!state.folded.delete(key)) state.folded.add(key);
      renderCollections();
    }, 'fold');
    head.ariaExpanded = String(!folded);
    head.prepend(icon('chevron'));
    return [head, ...(folded ? [] : group.map((r) => collectionLine(state, r.item, r.found, r.index)))];
  });
}

function listsView() {
  const state = collections;
  if (!state.lists) return [empty(state.error ? 'Your collections could not be read, so nothing is changed.' : 'Reading…')];
  state.current = Math.min(state.current, Math.max(0, state.lists.length - 1));
  const list = state.lists[state.current];
  // The collections across the top, drawn as the other views draw their filters.
  const names = [...state.lists.map((c, i) => chip(`${c.name} ${c.items.length}`, i === state.current && !state.pasting,
    () => { state.current = i; state.off.clear(); state.undo = null; state.deleting = false; state.pasting = false; renderCollections(); })),
  button('+ New', () => { state.pasting = true; renderCollections(); }, 'chip add'),
  button('Import…', () => attempt(async () => {
    const found = await invoke('import_collection');
    if (found) await addCollection(found.name, found.items.filter((i) => ['install', 'uninstall'].includes(i.action)));
  }), 'chip add')];

  let body;
  if (state.pasting || !list) {
    const name = el('input', { className: 'text', placeholder: 'Name, e.g. Fresh Windows install', ariaLabel: 'Collection name' });
    const text = el('textarea', { rows: 7, ariaLabel: 'Commands', placeholder: 'Paste commands, e.g.\nwinget install Mozilla.Firefox; winget uninstall Microsoft.DevHome' });
    const ticked = [...picked.values()];
    body = [name, text,
      el('div', { className: 'bar' },
        button('Save pasted commands', () => attempt(async () => {
          const steps = await invoke('parse_commands', { text: text.value });
          if (!steps.length) throw new Error('No install or uninstall commands found in that text.');
          await addCollection(name.value, steps);
        }), 'go'),
        button(`Save the ${ticked.length} ticked`, () => attempt(() => addCollection(name.value, ticked.map((p) => ({
          action: p.action === 'uninstall' ? 'uninstall' : 'install', id: p.id, source: p.source, name: p.name || p.id,
        })))), '', !ticked.length))];
  } else {
    const chosen = list.items.filter((_, i) => !state.off.has(i));
    body = [
      ...undoLine(state),
      el('div', { className: 'checks' }, ...collectionGroups(state, list)),
      el('div', { className: 'bar' },
        button('Add to terminal', () => {
          const items = [];
          for (const item of chosen) {
            const found = onThisPc(item);
            if (item.action === 'install') {
              if (!found && item.source) items.push({ action: 'install', id: item.id, source: item.source, name: item.name });
            } else if (found) {
              items.push({ action: 'uninstall', id: found.id, source: found.source, name: found.name });
            }
          }
          tickAll(items, chosen.length - items.length);
        }, 'go', !chosen.length || !installedKnown()),
        iconButton('export', 'Export to a file', () => attempt(async () => {
          const file = await invoke('export_collection', { list });
          if (file) state.note = `Saved to ${file}`;
        })),
        // The second press says in words what it will do.
        ((run) => (state.deleting ? button('Confirm delete', run) : iconButton('trash', 'Delete this collection', run)))(() => {
          if (!state.deleting) { state.deleting = true; renderCollections(); return; }
          attempt(async () => { await keep((all) => all.splice(state.current, 1)); state.deleting = false; state.off.clear(); state.undo = null; });
        })),
    ];
  }
  const choosers = state.pasting || !list ? [] : allOrNone(state.off, list.items.map((_, i) => i));
  return [toolRow(names, choosers), ...body];
}

const today = () => {
  const now = new Date();
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((n) => String(n).padStart(2, '0')).join('-');
};

async function readBackupRows() {
  // A shortened id cannot be installed or matched later.
  const apps = installedRows().filter((p) => !p.id.endsWith('…')).map((p) => ({ id: p.id, source: p.source, name: p.name }));
  const info = await invoke('classify', { apps });
  const seen = new Set(); // some are installed twice, for 32 and 64 bit
  collections.backup.rows = apps.map((app, i) => info[i] && { ...app, ...info[i] })
    .filter((app) => app && !seen.has(app.id) && seen.add(app.id)).sort((a, b) => a.name.localeCompare(b.name));
  renderCollections();
}

// One filter, pressed while it is the one shown.
function chip(text, chosen, run) {
  const made = button(text, run, 'chip');
  made.ariaPressed = String(chosen);
  return made;
}

// The row above a list, the same on every view: filters, then what ticks them all.
const toolRow = (filters, choosers) => el('div', { className: 'chips' }, ...filters, el('span', { className: 'grow' }), ...choosers);

// An app to keep in the backup, drawn as a collection's apps are.
function backupLine(state, app) {
  const box = el('input', { type: 'checkbox', checked: !state.off.has(app.id) });
  box.onchange = () => {
    if (box.checked) state.off.delete(app.id);
    else state.off.add(app.id);
    renderCollections();
  };
  return el('label', { className: 'check' }, box, appIcon(app), el('span', { className: 'what' }, el('b', { textContent: app.name, title: app.name }), el('small', { textContent: app.source || 'install by hand' })));
}

function backupView() {
  const state = collections.backup;
  const { rows, busy, stale, error } = lists.installed;
  // A list still being read may lack apps.
  if (busy || !rows) return [empty(error && !busy ? error : 'Waiting for the list of installed apps…')];
  if (state.from !== rows) Object.assign(state, { from: rows, rows: null, anyway: false });
  // A source that failed has its apps missing, which a backup must not do quietly.
  const missing = error || (stale ? 'The list could not be refreshed.' : '');
  const held = Boolean(missing) && !state.anyway;
  if (!state.rows) {
    readBackupRows().catch((error) => { collections.error = String(error); });
    return [empty('Sorting your apps…')];
  }
  const chosen = state.rows.filter((a) => !state.off.has(a.id));
  const count = (group) => state.rows.filter((a) => a.group === group).length;
  const save = (choose) => attempt(async () => {
    const file = await invoke('save_backup', { apps: chosen.map(({ id, source, name }) => ({ id, source, name })), created: today(), choose });
    if (file) collections.note = `Saved ${chosen.length} apps to ${file}`;
  });
  const shown = state.rows.filter((a) => a.group === state.group);
  pictures(shown);
  return [
    toolRow(Object.entries({ mine: `My apps ${count('mine')}`, system: `Windows and maker apps ${count('system')}` }).map(([group, text]) => chip(text, state.group === group, () => { state.group = group; renderCollections(); })),
      allOrNone(state.off, shown.map((a) => a.id))),
    el('div', { className: 'checks' }, ...shown.map((a) => backupLine(state, a))),
    ...(missing ? [el('p', { className: 'hint error', role: 'alert', textContent: `This backup may leave apps out. ${missing}` })] : []),
    empty('Apps marked “install by hand” are remembered, but no package manager can install them. Keep a copy of the file off the Windows drive, or it goes with the reinstall.'),
    el('div', { className: 'bar' },
      held
        ? button(`Back up ${chosen.length} anyway…`, () => { state.anyway = true; renderCollections(); }, '', !chosen.length)
        : button(`Back up ${chosen.length}`, () => save(false), 'go', !chosen.length),
      iconButton('saveAs', 'Save to another folder…', () => save(true), !chosen.length || held)),
  ];
}

async function compareNow() {
  const state = collections.restore;
  state.result = await invoke('compare_backup', { apps: state.data.apps, installed: installedRows() });
}

// Without a name the user picks the file.
function loadBackup(name) {
  return attempt(async () => {
    const state = collections.restore;
    const found = await invoke('open_backup', { name });
    if (!found) return;
    [state.file, state.data] = found;
    state.off.clear();
    state.remove.clear();
    await compareNow();
  });
}

// Read afresh each time the list is shown, so a backup just made is in it.
async function listBackups() {
  const state = collections.restore;
  state.saved = null;
  try {
    state.saved = await invoke('list_backups');
  } catch (error) {
    state.saved = [];
    collections.error = String(error);
  }
  renderCollections();
}

function restoreView() {
  const state = collections.restore;
  const choose = iconButton('file', 'Choose a backup file…', () => loadBackup(null));
  if (!state.data) {
    if (state.saved === undefined) listBackups();
    const saved = state.saved || [];
    const rows = saved.map((b, i) => (b.name === state.deleting ? confirmRow(state, b) : backupRow(state, b, i === 0)));
    return [empty('After reinstalling Windows, open your backup to put your apps back and to see what came extra.'),
      el('div', { className: 'checks saved' }, ...(rows.length ? rows : [empty(state.saved ? 'No backup in PkgMngrData yet. Make one under Back up, or choose a file.' : 'Looking for backups…')]), fromFileRow())];
  }
  const all = iconButton('backups', 'All backups', () => { state.data = state.result = null; state.saved = undefined; renderCollections(); });
  if (!installedKnown() || !state.result) return [empty('Waiting for the list of installed apps…'), el('div', { className: 'bar' }, all, choose)];
  return restoreList(state, all);
}

// "2026-12-21" as this computer writes dates.
function dayText(created) {
  const [y, m, d] = created.split('-').map(Number);
  return y && m && d ? new Date(y, m - 1, d).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : created;
}

// The last card of the list: a backup kept somewhere else.
function fromFileRow() {
  const row = el('button', { className: 'card-line from-file' }, el('span', {}, icon('file')),
    el('span', { className: 'what' }, el('b', { textContent: 'Choose a backup file…' }), el('small', { textContent: 'One you saved somewhere else' })));
  row.onclick = () => loadBackup(null);
  return row;
}

function backupRow(state, saved, latest) {
  const open = () => loadBackup(saved.name);
  const missing = saved.missing === null || saved.missing === undefined ? '' : saved.missing ? ` · ${saved.missing} missing on this PC` : ' · all on this PC';
  const what = el('button', { className: 'what', title: saved.name },
    el('b', {}, dayText(saved.created), ...(latest ? [el('span', { className: 'tag latest', textContent: 'Latest' })] : [])),
    el('small', { textContent: `${saved.apps} apps${missing}` }));
  what.onclick = open;
  return el('div', { className: 'card-line' }, el('span', {}, icon('restore')), what,
    iconButton('arrow', 'Open this backup', open),
    iconButton('folder', 'Show the file', () => attempt(() => invoke('show_backup', { name: saved.name }))),
    iconButton('trash', 'Delete this backup', () => { state.deleting = saved.name; renderCollections(); }));
}

// Asked in the row itself; the answer is in words.
function confirmRow(state, saved) {
  return el('div', { className: 'card-line confirm' }, el('span', {}, icon('trash')),
    el('span', { className: 'what' }, el('b', { textContent: `Delete the ${dayText(saved.created)} backup?` }), el('small', { textContent: 'It goes to the Recycle Bin.' })),
    button('Cancel', () => { state.deleting = ''; renderCollections(); }),
    button('Delete', () => attempt(async () => {
      state.deleting = '';
      await invoke('delete_backup', { name: saved.name });
      await listBackups();
    }), 'danger'));
}

// A backup's date and where it is, with the way back to the others.
function backupCard(state, all) {
  return el('div', { className: 'card-line' }, el('span', {}, icon('restore')),
    el('span', { className: 'what' }, el('b', { textContent: state.data.created }), el('small', { textContent: `${state.data.apps.length} apps · ${state.file}`, title: state.file })),
    all);
}

// An app's own picture where there is one, else its letter.
function appIcon(app) {
  const picture = icons.get(app.id) || (setting('logos') === 'on' ? logos.get(app.id) : null);
  return picture
    ? el('span', { className: 'tile picture' }, el('img', { src: picture, alt: '' }))
    : el('span', { className: `tile tile${tile(app.id)}`, textContent: [...app.name.replace(/^@/, '')][0].toUpperCase() });
}

// Looks up pictures: on this PC for what is installed, on the makers' sites for what is not.
function pictures(apps) {
  const here = new Set(installedRows().map((p) => p.id.toLowerCase()));
  loadLogos(apps.filter((a) => !here.has(a.id.toLowerCase())));
  loadIcons(apps.filter((a) => here.has(a.id.toLowerCase())));
}

const chosenInstalls = (state) => state.result.install.filter((a) => !state.off.has(a.id));
const chosenRemovals = (state) => state.result.extras.filter(([a, info]) => info.needed !== 'windows' && state.remove.has(a.id)).map(([a]) => a);
const asInstall = (apps) => apps.map((a) => ({ action: 'install', ...a }));
const asRemove = (apps) => apps.map((a) => ({ action: 'uninstall', ...a }));
const NEEDS = { windows: 'needed by Windows', hardware: 'needed by hardware' };
const extraNote = (info) => NEEDS[info.needed] || (info.bloat ? 'usual bloat' : '');


const bar = (note, ...buttons) => el('div', { className: 'bar summary' }, el('span', { className: 'hint', textContent: note }), ...buttons);

// Everything in one list, filtered by chips.
function restoreList(state, all) {
  const { install, by_hand: byHand, extras } = state.result;
  const missing = new Set([...install, ...byHand].map((a) => a.id));
  const here = state.data.apps.filter((a) => !missing.has(a.id));
  const rows = [
    ...install.map((a) => ({ app: a, kind: 'missing', note: 'in backup, not on this PC', set: state.off, startsOn: true, verb: 'Install' })),
    ...byHand.map((a) => ({ app: a, kind: 'missing', note: 'in backup, install by hand' })),
    ...extras.map(([a, info]) => ({ app: a, kind: 'extra', bloat: info.bloat, needed: info.needed, note: ['not in backup', extraNote(info)].filter(Boolean).join(' · '), ...(info.needed === 'windows' ? {} : { set: state.remove, startsOn: false, verb: 'Remove' }) })),
    ...here.map((a) => ({ app: a, kind: 'here', note: 'already here' })),
  ];
  const FILTERS = { all: ['All', () => true], missing: ['Missing', (r) => r.kind === 'missing'], extra: ['Extra', (r) => r.kind === 'extra'], bloat: ['Bloat', (r) => r.bloat], here: ['Already here', (r) => r.kind === 'here'] };
  const filters = Object.entries(FILTERS).map(([key, [text, test]]) => chip(`${text} ${rows.filter(test).length}`, (state.filter || 'all') === key, () => { state.filter = key; renderCollections(); }));
  const shown = rows.filter(FILTERS[state.filter || 'all'][1]);
  pictures(shown.map((r) => r.app));
  const line = ({ app, kind, note, set, startsOn, verb }) => {
    let end = el('span', { className: 'tag', textContent: kind === 'missing' ? 'by hand' : 'kept' });
    if (verb) {
      const on = startsOn !== set.has(app.id);
      end = button(on ? `✓ ${verb}` : verb, () => { if (set.has(app.id)) set.delete(app.id); else set.add(app.id); renderCollections(); }, `act ${verb.toLowerCase()}`);
      end.ariaPressed = String(on);
    }
    return el('div', { className: 'check' }, appIcon(app), el('span', { className: 'what' }, el('b', { textContent: app.name }), el('small', { textContent: note })), end);
  };
  const adds = chosenInstalls(state);
  const drops = chosenRemovals(state);
  const bloat = extras.filter(([, info]) => info.bloat && info.needed !== 'windows');
  const tickBloat = bloat.length ? [iconButton('bloat', 'Tick the usual bloat', () => { for (const [a] of bloat) state.remove.add(a.id); renderCollections(); })] : [];
  // The rows shown. Hardware's own software is only ever ticked one at a time.
  const offered = shown.filter((r) => r.verb);
  const tickAllShown = (on) => () => {
    for (const { app, set, startsOn, needed } of offered) {
      if (on && needed) continue;
      if (on === startsOn) set.delete(app.id); else set.add(app.id);
    }
    renderCollections();
  };
  const choosers = offered.length ? [iconButton('selectAll', 'Select all', tickAllShown(true)), iconButton('selectNone', 'Unselect all', tickAllShown(false))] : [];
  return [backupCard(state, all), toolRow(filters, [...choosers, ...tickBloat]),
    el('div', { className: 'checks' }, ...(shown.length ? shown.map(line) : [empty('Nothing here.')])),
    bar(`${adds.length} to install · ${drops.length} to remove`, button('Add to terminal', () => tickAll([...asInstall(adds), ...asRemove(drops)], 0), 'go', !adds.length && !drops.length))];
}

function renderCollections() {
  if (tab !== 'collections') return;
  const state = collections;
  const main = $('main');
  const scroll = main.querySelector('.checks')?.scrollTop;
  const views = { lists: listsView, backup: backupView, restore: restoreView };
  main.replaceChildren(el('div', { className: 'collections' },
    segments('Collections', VIEWS, state.view, (view) => {
      state.view = view;
      state.note = state.error = '';
      state.backup.rows = null; // what is installed may have changed
      state.restore.saved = undefined;
      if (view === 'restore' && state.restore.data) compareNow().then(renderCollections);
      renderCollections();
    }),
    el('p', { className: state.error ? 'hint error' : 'hint said', textContent: state.error || state.note, role: 'status' }),
    ...views[state.view]()));
  $('#status').textContent = collectionsNote(state);
  const checks = main.querySelector('.checks');
  if (checks && scroll) checks.scrollTop = scroll;
}

// The line under the page title, for the view shown.
function collectionsNote(state) {
  const many = (n, word) => `${n} ${word}${n === 1 ? '' : 's'}`;
  if (state.view === 'lists') return state.lists ? many(state.lists.length, 'collection') : '';
  if (state.view === 'backup') {
    const rows = state.backup.rows;
    return rows ? `${rows.filter((a) => !state.backup.off.has(a.id)).length} of ${many(rows.length, 'app')} picked` : '';
  }
  if (state.restore.data) return `${many(state.restore.data.apps.length, 'app')} in this backup`;
  return state.restore.saved ? many(state.restore.saved.length, 'backup') : '';
}

// Sample answers for the page opened in a browser, without the app.
function demoCollections(command, args) {
  const sample = (name, id, source = 'winget') => ({ name, id, source });
  const step = (action, ...app) => ({ action, ...sample(...app) });
  const kept = [sample('Firefox', 'Mozilla.Firefox'), sample('VLC media player', 'VideoLAN.VLC'), sample('Git', 'Git.Git'), sample('7-Zip', '7zip', 'choco')];
  const missing = [sample('Visual Studio Code', 'Microsoft.VisualStudioCode'), sample('Obsidian', 'Obsidian.Obsidian')];
  const byHand = [sample('Sample CAD', 'ARP\\Sample', '')];
  const bloat = { needed: null, bloat: true };
  if (command === 'load_collections') return [
    { name: 'Fresh Windows install', items: [step('install', 'Visual Studio Code', 'Microsoft.VisualStudioCode'), step('install', 'Obsidian', 'Obsidian.Obsidian'), step('install', 'Firefox', 'Mozilla.Firefox'), step('install', 'Git', 'Git.Git')] },
    { name: 'Debloat', items: [step('uninstall', 'Clipchamp', 'Clipchamp.Clipchamp'), step('uninstall', 'Solitaire Collection', 'Microsoft.MicrosoftSolitaireCollection'), step('uninstall', 'Dev Home', 'Microsoft.DevHome')] },
  ];
  if (command === 'save_collections') return null;
  if (command === 'classify') return args.apps.map((a) => ({ group: a.id.startsWith('Microsoft.') ? 'system' : 'mine', needed: null, bloat: false }));
  if (command === 'parse_commands') return [{ action: 'install', ...sample('Example.App', 'Example.App') }];
  if (command === 'save_backup') return 'PkgMngrData\\backup-demo.json';
  if (command === 'list_backups') return [{ name: 'backup-2000-02-01.json', created: '2000-02-01', apps: 7, missing: 3 }, { name: 'backup-2000-01-01.json', created: '2000-01-01', apps: 4, missing: 0 }];
  if (command === 'delete_backup' || command === 'show_backup') return null;
  if (command === 'open_backup') return ['PkgMngrData\\backup-demo.json', { created: '2000-02-01', apps: [...kept, ...missing, ...byHand] }];
  if (command === 'compare_backup') return { install: missing, by_hand: byHand, extras: [
    [sample('Clipchamp', 'MSIX\\Clipchamp', ''), bloat],
    [sample('Solitaire Collection', 'MSIX\\Solitaire', ''), bloat],
    [sample('Bing News', 'MSIX\\BingNews', ''), bloat],
    [sample('Realtek Audio Console', 'MSIX\\Realtek', ''), { needed: 'hardware', bloat: false }],
    [sample('Windows Desktop Runtime', 'Microsoft.DotNet.DesktopRuntime.8'), { needed: 'windows', bloat: false }],
  ] };
  return undefined;
}
