/* global document, window, requestAnimationFrame */
/**
 * Turtlebox "fly to Downloads": when a download starts, a small arrow flies from where the person
 * pressed to the Downloads button in the top right, the way a browser does. Self-contained: copy this
 * file and the `.tb-fly` rule in turtlebox-downloads.css. Does nothing under reduced motion.
 */
export function flyToDownloads(from) {
  if (typeof document === 'undefined' || typeof document.body.animate !== 'function') return;
  if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return;
  // The Downloads button appears once the item is listed, so look for it on the next frames.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      const a = from?.getBoundingClientRect?.();
      const sx = a ? a.left + a.width / 2 : window.innerWidth / 2;
      const sy = a ? a.top + a.height / 2 : window.innerHeight / 2;
      const b = document.querySelector('.tb-dl-btn')?.getBoundingClientRect();
      const tx = b ? b.left + b.width / 2 : window.innerWidth - 40;
      const ty = b ? b.top + b.height / 2 : 26;
      const el = document.createElement('div');
      el.className = 'tb-fly';
      el.setAttribute('aria-hidden', 'true');
      el.innerHTML =
        '<svg viewBox="0 0 16 16"><path d="M8 2v8M4.5 7 8 10.5 11.5 7M3 13.5h10"/></svg>';
      document.body.appendChild(el);
      const dx = tx - sx;
      const dy = ty - sy;
      // Rise a little, then arc toward the button while shrinking.
      const anim = el.animate(
        [
          { transform: `translate(${sx - 14}px, ${sy - 14}px) scale(1.4)`, opacity: 0 },
          { transform: `translate(${sx - 14}px, ${sy - 14 - 24}px) scale(1.5)`, opacity: 1, offset: 0.2 },
          { transform: `translate(${sx + dx * 0.6 - 14}px, ${sy + dy * 0.3 - 14 - 40}px) scale(1)`, opacity: 1, offset: 0.65 },
          { transform: `translate(${tx - 14}px, ${ty - 14}px) scale(0.5)`, opacity: 0.9 }
        ],
        { duration: 800, easing: 'cubic-bezier(.4,0,.2,1)' }
      );
      anim.onfinish = anim.oncancel = () => {
        el.remove();
        const btn = document.querySelector('.tb-dl-btn');
        btn?.animate?.([{ transform: 'scale(1)' }, { transform: 'scale(1.25)' }, { transform: 'scale(1)' }], { duration: 300 });
      };
    })
  );
}
