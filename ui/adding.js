'use strict';

// Apps from GitHub: getting one (new, or a folder already here) and saying where each lives.

const places = new Map(); // id in lower case -> { id, dir, own }
const placeOf = (id) => places.get(id.toLowerCase());

async function loadPlaces() {
  const found = await invoke('tracked_apps').catch(() => null);
  if (!found) return;
  places.clear();
  for (const place of found) places.set(place.id.toLowerCase(), place);
  renderList();
}

const failWith = (error) => { flash(String(error)); log('fail', String(error)); };

// One popup at a time. `buttons` are [label, run, main]; Escape and Cancel only close.
function popup(title, body, buttons) {
  $('dialog.install')?.close();
  const made = buttons.map(([label, run, main]) => {
    const button = el('button', { textContent: label, type: 'button', className: main ? 'main-action' : '' });
    button.onclick = () => run(dialog, button);
    return button;
  });
  const dialog = el('dialog', { className: 'install' },
    el('form', {}, el('h2', { textContent: title }), ...body, el('div', { className: 'buttons' }, ...made)));
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
  return dialog;
}
const close = (dialog) => dialog.close();

// Asked first, so that someone who has the app does not get a second copy.
function getApp(app) {
  if (running) return;
  let mine = true;
  const option = (value, title, note) => {
    const button = el('button', { type: 'button', className: 'answer', ariaPressed: String(value === mine) },
      el('b', { textContent: title }), el('small', { textContent: note }));
    button.onclick = () => {
      mine = value;
      for (const other of answers) other.ariaPressed = String(other === button);
      dialog.querySelector('.main-action').textContent = mine ? 'Choose folder…' : 'Install a new copy';
    };
    return button;
  };
  const answers = [
    option(true, 'Yes, use my folder', 'Update it where it is. Settings and data stay.'),
    option(false, 'No, install a new copy', 'Downloads the app from its release.'),
  ];
  const dialog = popup(`Do you already have ${app.name}?`, [el('small', { textContent: app.id }), ...answers], [
    ['Cancel', close],
    ['Choose folder…', (made) => {
      made.close();
      if (mine) { chooseFolder(app); return; }
      const key = keyOf('install', { source: 'github', id: app.id });
      picked.set(key, { action: 'install', id: app.id, source: 'github', name: app.name });
      renderList();
      renderCommand();
      askWhere(key);
    }, true],
  ]);
}

async function chooseFolder(app) {
  try {
    const path = await invoke('pick_app_folder');
    if (path) await confirmFolder(app, path);
  } catch (error) {
    failWith(error);
  }
}

// What is in the folder, before anything is noted down. Nothing in it changes here.
async function confirmFolder(app, path) {
  let found;
  try {
    found = await invoke('check_folder', { path });
  } catch (error) {
    failWith(error);
    return;
  }
  const problem = el('p', { className: 'problem', role: 'alert' });
  const tick = (textContent) => el('small', { textContent: `✓ ${textContent}` });
  popup('Is this the right folder?', [
    el('small', { textContent: app.id }),
    el('div', { className: 'path', textContent: path }),
    tick(`${found.programs.join(', ')} found`),
    tick(`${bytes(found.bytes)} in the folder`),
    tick('A backup is kept before every update'),
    problem,
  ], [
    ['Back', (made) => { made.close(); chooseFolder(app); }],
    [placeOf(app.id) ? 'Use this folder' : 'Add this app', async (made, button) => {
      button.disabled = true;
      try {
        const left = await invoke('track_app', { id: app.id, path });
        made.close();
        if (left) log('dim', `PkgMngr's own copy is no longer tracked. Its files are still in ${left}.`);
        added(app, path);
      } catch (error) {
        problem.textContent = String(error);
        button.disabled = false;
      }
    }, true],
  ]);
}

function added(app, path) {
  finder = null;
  places.set(app.id.toLowerCase(), { id: app.id, dir: path, own: true });
  load('installed');
  load('updates');
  popup(`${app.name} is added`, [
    el('div', { className: 'path', textContent: path }),
    el('small', { textContent: 'Nothing in the folder has changed yet. Update now replaces it with the latest release, after a backup.' }),
  ], [
    ['Later', close],
    ['Update now', (made) => {
      made.close();
      const item = { action: 'upgrade', id: app.id, source: 'github', name: app.name };
      picked.set(keyOf('upgrade', item), item);
      renderCommand();
      run([keyOf('upgrade', item)]);
    }, true],
  ]);
}

async function stopTracking(app) {
  try {
    await invoke('forget_app', { id: app.id });
  } catch (error) {
    failWith(error);
    return;
  }
  const place = placeOf(app.id);
  for (const key of [...picked.keys()]) if (key.endsWith(`\ngithub\n${app.id}`)) picked.delete(key);
  log('dim', `${app.id} is no longer tracked.${place ? ` Its files are still in ${place.dir}.` : ''}`);
  places.delete(app.id.toLowerCase());
  renderCommand();
  load('installed');
  load('updates');
}

const placeEntries = (app) => [
  ['Change folder…', () => { chooseFolder(app); }, running],
  ['Stop tracking', () => { stopTracking(app); }, running, 'The files stay where they are'],
];

function moreButton(app) {
  const button = el('button', { className: 'uninstall', title: 'Folder', ariaLabel: `Folder of ${app.name}`, textContent: '⋯' });
  button.onclick = () => {
    const box = button.getBoundingClientRect();
    openMenu(box.left, box.bottom + 4, [
      ['Open folder', () => { invoke('open_github', { id: app.id }).catch(failWith); }],
      ...placeEntries(app),
    ]);
  };
  return button;
}

// The second line of a GitHub row: what went wrong last, else where the app lives.
function githubNote(p) {
  const job = [...jobs].reverse().find((j) => j.source === 'github' && j.id === p.id);
  if (job?.state === 'fail' && tab !== 'installed') return { text: job.result || job.summary?.detail || 'It did not finish.', failed: job };
  const place = placeOf(p.id);
  if (!place) return null;
  if (tab === 'installed') return { text: place.own ? `Your folder · ${place.dir}` : `Installed by PkgMngr · ${place.dir}` };
  if (tab === 'updates') return { text: `Replaces files in ${place.dir} · backup first` };
  return null;
}

function retryButton(job) {
  const button = el('button', { className: 'retry', textContent: 'Retry', disabled: running });
  button.onclick = (event) => {
    event.preventDefault(); // the row is a label for its tick box
    const item = { action: job.action, id: job.id, source: 'github', name: job.name };
    picked.set(keyOf(job.action, item), item);
    renderCommand();
    run([keyOf(job.action, item)]);
  };
  return button;
}
