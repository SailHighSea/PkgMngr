// Short movements that show what changed. None when Windows has animations turned off.
const still = matchMedia('(prefers-reduced-motion: reduce)');
const EASE = 'cubic-bezier(.2, .8, .2, 1)';

// New content rises into place: a tab just opened, or results just arrived.
function enter(node) {
  if (still.matches || !node) return;
  node.animate([{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], { duration: 180, easing: EASE });
}

// The highlight of a segmented switch glides to the new choice. The click redraws the
// switch, so where it was is measured first and the new one is found afterwards.
document.addEventListener('click', (event) => {
  const button = event.target.closest('.seg button');
  if (!button || still.matches) return;
  const label = button.closest('.seg').ariaLabel;
  const was = button.closest('.seg').querySelector('[aria-pressed="true"]');
  if (!was || was === button) return;
  const from = was.getBoundingClientRect();
  queueMicrotask(() => requestAnimationFrame(() => {
    const group = [...document.querySelectorAll('.seg')].find((g) => g.ariaLabel === label);
    const now = group && group.querySelector('[aria-pressed="true"]');
    if (!now) return;
    const to = now.getBoundingClientRect();
    const box = group.getBoundingClientRect();
    const place = (r) => ({ left: `${r.left - box.left - group.clientLeft}px`, top: `${r.top - box.top - group.clientTop}px`, width: `${r.width}px`, height: `${r.height}px` });
    const pill = document.createElement('span');
    pill.className = 'glide';
    group.append(pill);
    now.classList.add('arriving');
    const done = () => { pill.remove(); now.classList.remove('arriving'); };
    pill.animate([place(from), place(to)], { duration: 220, easing: EASE, fill: 'forwards' }).finished.then(done, done);
  }));
}, true);
