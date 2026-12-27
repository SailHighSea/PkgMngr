'use strict';

// The app's own right-click menu, in place of the browser's. Text fields keep the system
// one, for paste and spelling.

let menu = null;

function closeMenu() {
  menu?.remove();
  menu = null;
}

// An entry is [label, run, disabled, note], or null for a dividing line.
function menuItems(entries) {
  return entries.map((entry) => {
    if (!entry) return el('hr');
    const [label, run, disabled = false, note = ''] = entry;
    const made = el('button', { role: 'menuitem', disabled, title: note }, el('span', { textContent: label }));
    made.onclick = () => {
      if (run() !== 'stay') closeMenu();
    };
    return made;
  });
}

// Keeps the menu inside the window, wherever it was opened.
function placeMenu(x, y) {
  const { width, height } = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(4, Math.min(x, innerWidth - width - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, innerHeight - height - 4))}px`;
}

function openMenu(x, y, entries) {
  closeMenu();
  if (!entries.length) return;
  menu = el('div', { className: 'menu', role: 'menu' }, ...menuItems(entries));
  menu.at = [x, y];
  document.body.append(menu);
  placeMenu(x, y);
  menu.querySelector('button:enabled')?.focus();
}

// Swaps the menu's content in place: the list of collections.
function refillMenu(...content) {
  if (!menu) return;
  menu.replaceChildren(...content);
  placeMenu(...menu.at);
  (menu.querySelector('input') || menu.querySelector('button:enabled'))?.focus();
}

const copyText = (text) => navigator.clipboard.writeText(text).then(() => flash('✓ Copied'), () => flash('Could not copy'));

async function chooseCollection(app, back) {
  const opened = menu;
  if (!collections.lists) {
    try {
      collections.lists = await invoke('load_collections');
    } catch (error) {
      flash('Collections could not be read, so nothing was added');
      log('fail', String(error));
      closeMenu();
      return;
    }
  }
  if (menu !== opened) return; // closed, or another menu, while reading
  const step = { action: 'install', id: app.id, source: app.source, name: app.name };
  const has = (list) => list.items.some((s) => s.action === 'install' && s.id === app.id && s.source === app.source);
  const failed = (error) => { flash('Not added'); log('fail', String(error)); };
  const name = el('input', { className: 'text', placeholder: 'New collection, then Enter', ariaLabel: 'New collection name' });
  name.onkeydown = (event) => {
    if (event.key !== 'Enter' || !name.value.trim()) return;
    const title = name.value.trim();
    addCollection(title, [step]).then(() => flash(`✓ Added to ${title}`), failed);
    closeMenu();
  };
  const entries = collections.lists.map((list, i) => [has(list) ? `✓ ${list.name}` : list.name,
    () => { keep((all) => all[i].items.push(step)).then(() => flash(`✓ Added to ${list.name}`), failed); },
    has(list), has(list) ? 'Already in this collection' : '']);
  refillMenu(...menuItems([['‹ Back', () => { refillMenu(...menuItems(back())); return 'stay'; }], null, ...entries]), name);
}

// Sources a web page can be found for; Store apps and bare Windows entries have none.
const PAGED = ['winget', 'github', 'pip', 'npm', 'cargo', 'choco', 'scoop'];
function openPage(app, news) {
  flash('Opening in the browser\u2026');
  invoke('open_page', { id: app.id, source: app.source, news })
    .then((note) => { if (note) flash(note); }, (error) => { flash(String(error)); log('fail', String(error)); });
}

// What can be done with one package row.
function packageEntries(app) {
  const action = ACTION[tab];
  const cut = app.id.endsWith('…');
  const toggle = (what, label, undo) => {
    const key = keyOf(what, app);
    return [picked.has(key) ? undo : label, () => {
      const added = !picked.delete(key);
      if (added) picked.set(key, { action: what, id: app.id, source: app.source, name: app.name });
      renderList();
      renderCommand();
      if (added) askWhere(key);
    }, running || cut || (what === 'uninstall' && isSelf(app))];
  };
  const main = { install: ['Select to install', 'Do not install'], upgrade: ['Select to update', 'Do not update'], uninstall: ['Uninstall', 'Cancel uninstall'] }[action];
  const fresh = action === 'install' && app.source === 'github' && !isSelf(app)
    && !(lists.installed.rows || []).some((p) => p.source === 'github' && p.id.toLowerCase() === app.id.toLowerCase());
  const entries = () => [
    fresh && !picked.has(keyOf(action, app)) ? ['Get…', () => { getApp(app); }, running] : toggle(action, ...main),
    ...(action === 'upgrade' ? [toggle('uninstall', 'Uninstall', 'Cancel uninstall')] : []),
    ...(action === 'upgrade' && app.available && !isSelf(app)
      ? [null,
        [`Skip version ${app.available}`, () => { setIgnored(app, app.available); }, running, 'The next release is offered again'],
        ['Ignore all updates', () => { setIgnored(app, ''); }, running, 'Until you stop ignoring it']]
      : []),
    null,
    ['Add to collection ›', () => { chooseCollection(app, entries); return 'stay'; }, cut || !app.source, app.source ? '' : 'No package manager can install this app'],
    null,
    ...(app.source === 'github' && action !== 'install'
      ? [prerelease.has(app.id.toLowerCase())
        ? ['Use stable releases only', () => { setChannel(app.id, 'stable'); }]
        : ['Include pre-releases', () => { setChannel(app.id, 'pre'); }]]
      : []),
    ...(app.source === 'github' && action !== 'install'
      ? [['Open folder', () => { invoke('open_github', { id: app.id }).catch((error) => flash(String(error))); }],
        ...(placeOf(app.id) ? placeEntries(app) : [])]
      : []),
    ...(PAGED.includes(app.source) && !cut
      ? [['What\u2019s new', () => { openPage(app, true); }], ['Open website', () => { openPage(app, false); }]]
      : []),
    ...(app.source === 'github' ? [['Copy "Add to PkgMngr" badge', () => { copyText(badge(app.id)); }]] : []),
    ['Copy name', () => { copyText(app.name); }],
    ['Copy ID', () => { copyText(app.id); }, cut],
  ];
  return entries;
}

function menuFor(target) {
  const row = target.closest('.row');
  if (row?.pkg) return packageEntries(row.pkg)();
  const found = target.closest('.found')?.found;
  if (found) {
    return [...(found.open ? [['Open folder', () => { found.open(); }]] : []),
      ['Copy path', () => { copyText(found.path); }]];
  }
  const selected = String(getSelection()).trim();
  const copy = selected ? [['Copy', () => { copyText(selected); }]] : [];
  if (target.closest('.term')) {
    return [...copy,
      ['Copy commands', () => { $('#copy').click(); }, $('#copy').disabled],
      ['Clear', () => { $('#clear').click(); }, $('#clear').disabled]];
  }
  const refresh = lists[tab] && tab !== 'search' ? [['Refresh', () => { $('#action').click(); }, lists[tab].busy]] : [];
  return [...copy, ...refresh];
}

document.addEventListener('contextmenu', (event) => {
  if (event.target.closest('input:not([type="checkbox"]), textarea, [contenteditable]')) return;
  event.preventDefault();
  if (menu?.contains(event.target)) return;
  // The menu key has no pointer: open beside what has the focus.
  const box = event.target.getBoundingClientRect();
  const keyboard = !event.clientX && !event.clientY;
  openMenu(keyboard ? box.left + 24 : event.clientX, keyboard ? box.bottom : event.clientY, menuFor(event.target));
});
document.addEventListener('pointerdown', (event) => { if (menu && !menu.contains(event.target)) closeMenu(); }, true);
document.addEventListener('scroll', (event) => { if (menu && !menu.contains(event.target)) closeMenu(); }, true);
window.addEventListener('blur', closeMenu);
window.addEventListener('resize', closeMenu);
document.addEventListener('keydown', (event) => {
  if (!menu) return;
  if (event.key === 'Escape' || event.key === 'Tab') { closeMenu(); return; }
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
  event.preventDefault();
  const stops = [...menu.querySelectorAll('button:enabled, input')];
  const next = stops.indexOf(document.activeElement) + (event.key === 'ArrowDown' ? 1 : -1);
  stops[(next + stops.length) % stops.length]?.focus();
});
