'use strict';

// Tooltips in the app's theme. An element's `title` is taken off when it is first pointed
// at, so Windows' own tooltip never shows, and drawn here instead.

let tip = null;
let tipFor = null;
let tipTimer = 0;

function hideTip() {
  clearTimeout(tipTimer);
  tip?.remove();
  tip = tipFor = null;
}

// The words for an element; a `title` set since the last time wins.
function takeTitle(target) {
  if (target.hasAttribute('title')) {
    target.dataset.tip = target.title;
    // A picture-only control must keep its spoken name.
    if (target.title && !target.ariaLabel && !target.textContent.trim()) target.ariaLabel = target.title;
    target.removeAttribute('title');
  }
  return target.dataset.tip || '';
}

// Under the element, or above it where the window ends.
function showTip(target, text) {
  if (!target.isConnected) return;
  tip = document.createElement('div');
  tip.className = 'tip';
  tip.role = 'tooltip';
  tip.textContent = text;
  document.body.append(tip);
  const at = target.getBoundingClientRect();
  const { width, height } = tip.getBoundingClientRect();
  tip.style.left = `${Math.max(4, Math.min(at.left + (at.width - width) / 2, innerWidth - width - 4))}px`;
  tip.style.top = `${at.bottom + 6 + height > innerHeight ? at.top - height - 6 : at.bottom + 6}px`;
}

function pointAt(element) {
  const target = element.closest?.('[title], [data-tip]') || null;
  if (target === tipFor && !target?.hasAttribute('title')) return;
  hideTip();
  const text = target ? takeTitle(target) : '';
  if (!text) return;
  tipFor = target;
  tipTimer = setTimeout(() => showTip(target, text), 400);
}

document.addEventListener('pointerover', (event) => pointAt(event.target));
document.addEventListener('focusin', (event) => { if (event.target.matches(':focus-visible')) pointAt(event.target); });
document.documentElement.addEventListener('pointerleave', hideTip);
for (const type of ['pointerdown', 'keydown', 'scroll', 'focusout']) document.addEventListener(type, hideTip, true);
window.addEventListener('blur', hideTip);
