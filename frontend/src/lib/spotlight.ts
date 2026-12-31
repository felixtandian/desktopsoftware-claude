/** How often, and how many times, to look for an option on a page that is still loading. */
const EVERY_MS = 100;
const TRIES = 30;

let latest = 0;

function find(text: string): HTMLElement | undefined {
  const main = document.querySelector('main');
  // The title of a page goes on after its name.
  const title = main?.querySelector<HTMLElement>('h1');
  if (title?.textContent?.startsWith(`${text} `)) return title;
  return Array.from(main?.querySelectorAll<HTMLElement>('p, h2, h3, span, b') ?? []).find((element) => element.textContent?.trim() === text);
}

/** A frame that beats a few times, for whoever comes from another page and has to find it first. */
function ring(row: HTMLElement) {
  const glow = (ground: number, line: number) => ({ backgroundColor: `rgb(var(--accent-rgb) / ${ground})`, boxShadow: `0 0 0 6px rgb(var(--accent-rgb) / ${ground}), 0 0 0 8px rgb(var(--accent-rgb) / ${line}), 0 0 22px 6px rgb(var(--accent-rgb) / ${line * 0.35})`, borderRadius: '6px' });
  const beat = [glow(0.22, 1), glow(0.08, 0.35)];
  row.animate?.([glow(0, 0), ...beat, ...beat, ...beat, glow(0.22, 1), glow(0, 0)], { duration: 5200, easing: 'ease-in-out' });
}

/**
 * Scrolls to the option on the current page that reads like `text` and lights
 * it up for a moment, `long` for some seconds. Pages load on demand, so it waits for the text a while.
 */
export function spotlight(text: string, long = false): void {
  const mine = ++latest;
  const look = (tries: number) => {
    // A newer search took over.
    if (mine !== latest) return;
    const found = find(text);
    if (!found) {
      if (tries > 0) window.setTimeout(() => look(tries - 1), EVERY_MS);
      return;
    }
    const row = found.tagName === 'H1' ? found : found.closest<HTMLElement>('li, button') ?? found.parentElement?.parentElement ?? found;
    row.scrollIntoView({ block: 'center' });
    if (long) return ring(row);
    row.animate?.(
      [
        { backgroundColor: 'rgb(var(--accent-rgb) / 0.28)', borderRadius: '12px' },
        { backgroundColor: 'rgb(var(--accent-rgb) / 0.28)', borderRadius: '12px', offset: 0.5 },
        { backgroundColor: 'rgb(var(--accent-rgb) / 0)', borderRadius: '12px' },
      ],
      { duration: 2200, easing: 'ease-out' },
    );
  };
  look(TRIES);
}
