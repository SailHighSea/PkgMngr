'use strict';

// The Cleanup tab: one scan for what removed apps left behind. Nothing starts ticked,
// and only the rows the last scan returned can be removed.

const cleanup = { items: null, ticked: new Set(), results: new Map(), busy: '', error: '', at: '' };

async function scanCleanup() {
  if (cleanup.busy) return;
  cleanup.busy = 'scan';
  cleanup.error = '';
  renderCleanup();
  try {
    cleanup.items = await invoke('scan_cleanup');
    cleanup.ticked.clear();
    cleanup.results.clear();
    cleanup.at = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  } catch (error) {
    cleanup.error = `Could not scan: ${error}`;
  }
  cleanup.busy = '';
  renderCleanup();
}

async function removeCleanup() {
  const picks = [...cleanup.ticked].map((index) => ({ index, path: cleanup.items[index].path }));
  cleanup.busy = 'remove';
  cleanup.error = '';
  renderCleanup();
  try {
    for (const [i, error] of await invoke('clean_leftovers', { picks })) {
      cleanup.results.set(i, error);
      cleanup.ticked.delete(i);
    }
  } catch (error) {
    cleanup.error = String(error);
  }
  cleanup.busy = '';
  renderCleanup();
}

// Gone for good: tried, and no error came back.
const cleaned = (i) => cleanup.results.has(i) && !cleanup.results.get(i);

function cleanupTick(label, indexes, lines) {
  const open = indexes.filter((i) => !cleaned(i));
  const on = open.filter((i) => cleanup.ticked.has(i)).length;
  const box = el('input', { type: 'checkbox', ariaLabel: label, checked: open.length > 0 && on === open.length, indeterminate: on > 0 && on < open.length, disabled: !open.length || Boolean(cleanup.busy) });
  box.onchange = () => {
    for (const i of open) if (box.checked) cleanup.ticked.add(i); else cleanup.ticked.delete(i);
    renderCleanup();
  };
  return box;
}

// An app's heading, then each thing found under its name.
function cleanupGroup(app, indexes) {
  const total = indexes.reduce((sum, i) => sum + (cleanup.items[i].size || 0), 0);
  const head = el('label', { className: 'check group-head' }, cleanupTick(`Everything of ${app}`, indexes),
    el('span', { className: 'what', textContent: app }), el('span', { className: 'hint', textContent: total ? megabytes(total) : '' }));
  const lines = indexes.flatMap((i) => {
    const item = cleanup.items[i];
    const gone = cleaned(i);
    const open = item.kind === 'folder' && !gone;
    const path = el(open ? 'button' : 'span', { className: open ? 'what path' : 'what', textContent: item.path, title: open ? `Open ${item.path}` : item.path });
    const show = () => invoke('open_cleanup', { index: i }).catch((error) => { cleanup.error = String(error); renderCleanup(); });
    if (open) path.onclick = show;
    const note = gone ? 'removed' : [item.size == null ? '' : megabytes(item.size), item.kind === 'registry' ? 'registry' : '', item.note, item.admin ? 'needs admin' : ''].filter(Boolean).join(' · ');
    const line = el('div', { className: gone ? 'check found gone' : 'check found' }, cleanupTick(`Remove ${item.path}`, [i]), icon(item.kind === 'registry' ? 'database' : 'folder'), path, el('span', { className: 'hint', textContent: note }));
    line.found = { path: item.path, open: open ? show : null }; // for the right-click menu
    return cleanup.results.get(i) ? [line, el('p', { className: 'hint error', textContent: cleanup.results.get(i) })] : [line];
  });
  return [head, ...lines];
}

function renderCleanup() {
  if (tab !== 'cleanup') return;
  const main = $('main');
  const scroll = main.querySelector('.checks')?.scrollTop;
  const { items, busy } = cleanup;
  const groups = new Map();
  (items || []).forEach((item, i) => groups.set(item.app, [...(groups.get(item.app) || []), i]));
  const waiting = (items || []).filter((_, i) => !cleaned(i));
  const size = waiting.reduce((sum, item) => sum + (item.size || 0), 0);

  let title = 'Find what removed apps left behind';
  let note = 'Folders, registry keys and program folders with no program in them.';
  if (busy === 'scan') { title = 'Scanning…'; note = 'This can take a minute.'; }
  else if (items) {
    const apps = new Set(waiting.map((item) => item.app)).size;
    title = apps ? `${apps} ${apps === 1 ? 'app' : 'apps'} left things behind` : 'Nothing left behind';
    note = [`Last scan ${cleanup.at}`, size ? megabytes(size) : ''].filter(Boolean).join(' · ');
  }
  // The first scan is offered in the page; later ones sit by the title, as Refresh does.
  const action = $('#action');
  action.hidden = !items;
  if (items) {
    iconize(action, 'updates', 'Scan again');
    action.disabled = Boolean(busy);
    action.onclick = scanCleanup;
  }
  $('#status').textContent = items || busy ? `${title} · ${note}` : title;

  const parts = items ? [] : [el('div', { className: 'card-line' }, el('span', {}, icon('cleanup')), el('span', { className: 'what' }, el('b', { textContent: title }), el('small', { textContent: note })),
    button('Scan', scanCleanup, 'go', Boolean(busy)))];
  if (cleanup.error) parts.push(el('p', { className: 'hint error', textContent: cleanup.error }));
  if (waiting.length || cleanup.results.size) {
    parts.push(el('p', { className: 'hint', textContent: 'Check each one before you tick it: a folder named after a removed app can still hold your own files.' }),
      el('div', { className: 'checks' }, ...[...groups].flatMap(([app, indexes]) => cleanupGroup(app, indexes))),
      el('div', { className: 'bar summary' }, el('span', { className: 'hint', textContent: 'Folders go to the Recycle Bin, registry keys are saved first.' }),
        button(busy === 'remove' ? 'Removing…' : `Remove ${cleanup.ticked.size}`, removeCleanup, 'go', !cleanup.ticked.size || Boolean(busy) || running)));
  }
  main.replaceChildren(el('div', { className: 'collections cleanup' }, ...parts));
  if (scroll) main.querySelector('.checks').scrollTop = scroll;
}
