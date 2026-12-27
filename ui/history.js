'use strict';

// The History page: what PkgMngr has run, newest first. Loaded before app.js and uses its
// helpers, which exist by the time any of this runs.

const runLog = { entries: null, filter: 'all', error: '', clearing: false };

const FILTERS = { all: 'All', install: 'Installed', upgrade: 'Updated', uninstall: 'Removed', download: 'Downloaded', failed: 'Failed' };
const PAST_VERB = { install: 'Installed', upgrade: 'Updated', uninstall: 'Removed', download: 'Downloaded' };
const PAST_NOUN = { install: 'Install', upgrade: 'Update', uninstall: 'Uninstall', download: 'Download' };

async function openHistory() {
  runLog.clearing = false;
  renderHistory();
  try {
    runLog.entries = await invoke('run_history');
    runLog.error = '';
  } catch (error) {
    runLog.error = String(error);
  }
  if (tab === 'history') renderHistory();
}

const dayOf = (seconds) => {
  const date = new Date(seconds * 1000);
  const days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(date).setHours(0, 0, 0, 0)) / 86400000);
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : date.toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' });
};

function said(entry) {
  const versions = entry.action === 'uninstall' ? '' : entry.from && entry.to ? `${entry.from} to ${entry.to}` : entry.to;
  const what = entry.ok ? [PAST_VERB[entry.action], versions].filter(Boolean).join(' ') : `${PAST_NOUN[entry.action]} failed: ${entry.note}`;
  // A successful entry has a note only when the removal was noticed, not run.
  const how = entry.ok && entry.note ? ` ${entry.note}` : '';
  return `${what}${how} · ${entry.source === 'setup' ? entry.id : entry.source}`;
}

// Only the last word on an app can be tried again, and not a new GitHub app: its folder
// and names are asked for first.
function mayRetry(entry, all) {
  const latest = all.find((e) => e.source === entry.source && e.id === entry.id);
  return !entry.ok && latest === entry && sourceOn(entry.source) && !(entry.source === 'github' && entry.action === 'install');
}

// What a removed app left behind can be searched for again, until it is installed once
// more. Not developer packages: their names match other things' folders.
function mayScan(entry, all) {
  const latest = all.find((e) => e.source === entry.source && e.id === entry.id);
  return entry.ok && entry.action === 'uninstall' && !developer(entry.source) && latest === entry;
}

function historyRow(entry) {
  const mark = el('span', { className: `state ${entry.ok ? 'ok' : 'fail'}`, textContent: entry.ok ? '✓' : '!', ariaLabel: entry.ok ? 'Succeeded' : 'Failed', role: 'img' });
  const time = new Date(entry.time * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  const row = el('div', { className: 'past' }, mark,
    el('span', { className: 'grow' }, el('b', { textContent: entry.name }), el('small', { textContent: said(entry), title: said(entry) })));
  if (mayRetry(entry, runLog.entries)) {
    const key = keyOf(entry.action, entry);
    const retry = el('button', { textContent: picked.has(key) ? 'Press Run' : 'Retry', disabled: running || picked.has(key) });
    // Like anything else it only goes into the terminal.
    retry.onclick = () => {
      picked.set(key, { action: entry.action, id: entry.id, source: entry.source, name: entry.name });
      renderCommand();
      renderHistory();
    };
    row.append(retry);
  }
  if (entry.ok && entry.action === 'download') {
    const open = el('button', { textContent: 'Open folder' });
    open.onclick = () => invoke('open_installers').catch((error) => log('fail', String(error)));
    row.append(open);
  }
  if (mayScan(entry, runLog.entries)) {
    const scan = el('button', { textContent: 'Find leftovers', disabled: running, title: 'Lists folders and registry keys left behind. Nothing is removed until you tick it.' });
    scan.onclick = async () => {
      scan.disabled = true;
      scan.textContent = 'Searching\u2026';
      await findLeftovers([appOf(entry)]);
      renderHistory();
    };
    row.append(scan);
  }
  row.append(el('small', { textContent: time }));
  return row;
}

function renderHistory() {
  $('#status').className = runLog.error ? 'error' : '';
  $('#status').textContent = runLog.error || 'What PkgMngr has run, and apps it saw removed';
  $('#sources').replaceChildren(...Object.entries(FILTERS).map(([key, title]) => {
    const chip = el('button', { textContent: title, ariaPressed: String(runLog.filter === key) });
    chip.onclick = () => { runLog.filter = key; runLog.clearing = false; renderHistory(); };
    return chip;
  }));
  if (runLog.entries?.length) $('#sources').append(el('span', { className: 'grow' }), clearButton());
  if (!runLog.entries) { $('main').replaceChildren(); return; }
  const shownEntries = runLog.entries.filter((e) => runLog.filter === 'all' || (runLog.filter === 'failed' ? !e.ok : e.ok && e.action === runLog.filter));
  const days = new Map();
  for (const entry of shownEntries) {
    const day = dayOf(entry.time);
    if (!days.has(day)) days.set(day, []);
    days.get(day).push(entry);
  }
  const empty = runLog.entries.length ? 'Nothing of this kind.' : 'Nothing yet. What you install, update or remove with Run is listed here, as is an app removed another way.';
  $('main').replaceChildren(el('div', { className: 'settings history' },
    ...(days.size ? [...days].map(([day, entries]) => group(day, entries.map(historyRow))) : [el('p', { className: 'sources-note', textContent: empty })])));
}

// A bin first, then the question in words.
function clearButton() {
  const made = el('button', { textContent: 'Confirm clear', disabled: running });
  if (!runLog.clearing) iconize(made, 'trash', 'Clear history');
  made.onclick = async () => {
    if (!runLog.clearing) {
      runLog.clearing = true;
      renderHistory();
      return;
    }
    try {
      await invoke('clear_history');
    } catch (error) {
      log('fail', String(error));
    }
    await openHistory();
  };
  return made;
}

// Made-up runs for the page opened in a browser.
function demoHistory() {
  const at = (days, hour, minute) => Math.floor(new Date(new Date().setDate(new Date().getDate() - days)).setHours(hour, minute, 0, 0) / 1000);
  const entry = (time, action, name, id, source, from, to, note = '') => ({ time, action, name, id, source, from, to, ok: !note, note });
  return [
    entry(at(0, 14, 32), 'upgrade', 'Firefox', 'Mozilla.Firefox', 'winget', '144.0', '145.0'),
    entry(at(0, 14, 31), 'upgrade', 'Git', 'Git.Git', 'winget', '2.55.0', '2.56.1', 'The installer needs administrator rights.'),
    entry(at(1, 19, 5), 'install', 'ripgrep', 'ripgrep', 'cargo', '', '14.1.1'),
    entry(at(1, 18, 40), 'uninstall', 'VLC media player', 'VideoLAN.VLC', 'winget', '3.0.21', ''),
    { ...entry(at(1, 17, 2), 'uninstall', 'Sample Editor', 'Sample.Editor', 'winget', '2.1', ''), note: 'outside PkgMngr' },
  ];
}
