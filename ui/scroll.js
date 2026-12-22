'use strict';

// Scrollbars that float over the content and take no room. The system's are hidden in
// style.css; one thumb is drawn here over whichever area the pointer or the wheel is on.

// In a block of its own: the scripts share one set of names.
{
  const bar = document.createElement('div');
  bar.className = 'scrollthumb';
  bar.hidden = true;
  document.documentElement.append(bar);

  let scroller = null;
  let drag = null; // where a drag of the thumb began

  function scrollable(element) {
    for (let at = element; at instanceof Element; at = at.parentElement) {
      if (at.scrollHeight > at.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(at).overflowY)) return at;
    }
    return null;
  }

  // Puts the thumb against the right edge, as long and as far down as the view is.
  function placeThumb() {
    const size = scroller?.isConnected ? scroller.scrollHeight : 0;
    const view = scroller?.clientHeight || 0;
    bar.hidden = !(size > view + 1);
    if (bar.hidden) return;
    const box = scroller.getBoundingClientRect();
    const height = Math.max(32, (view * view) / size);
    bar.style.height = `${height}px`;
    bar.style.left = `${box.right - 8}px`;
    bar.style.top = `${box.top + scroller.clientTop + (scroller.scrollTop / (size - view)) * (view - height)}px`;
  }

  function over(event) {
    if (drag || event.target === bar) return;
    scroller = scrollable(event.target);
    placeThumb();
  }

  document.addEventListener('pointerover', over);
  document.addEventListener('wheel', over, { passive: true });
  document.addEventListener('scroll', () => placeThumb(), true);
  window.addEventListener('resize', placeThumb);
  document.documentElement.addEventListener('pointerleave', () => { if (!drag) bar.hidden = true; });

  bar.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    event.stopPropagation();
    drag = { y: event.clientY, top: scroller.scrollTop };
    bar.setPointerCapture(event.pointerId);
  });
  bar.addEventListener('pointermove', (event) => {
    if (!drag) return;
    const room = scroller.clientHeight - bar.offsetHeight;
    if (room > 0) scroller.scrollTop = drag.top + ((event.clientY - drag.y) * (scroller.scrollHeight - scroller.clientHeight)) / room;
  });
  bar.addEventListener('lostpointercapture', () => { drag = null; placeThumb(); });
}
