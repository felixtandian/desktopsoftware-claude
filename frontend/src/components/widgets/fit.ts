import type { WidgetOptions } from '../../types/widgets';
import { together } from './groups';

/** No smaller than that, or it could not be read. */
export const LEAST_FIT = 0.7;

export const SIZE = { small: 0.88, normal: 1, large: 1.14, larger: 1.3 } as const;

/** Usual widths of the islands; the same as in the widgets (smooth_core::layout). */
const WIDTHS: Record<string, number> = {
  status: 230, pill: 190, apps: 388, memory: 134, cpu: 135, gpu: 126, disk: 134, network: 168, github: 192, 'screen-time': 144, ai: 40, wallpaper: 40, 'show-desktop': 40, 'task-manager': 72, batteries: 150, voice: 40, music: 40, search: 40, downloads: 230, steam: 98,
};

/** What islands take next to each other, with the gap after each. `tray` is the number of pinned tray icons. */
function side(islands: string[], tray: number): number {
  const widths = islands.filter((id) => id !== 'tray' || tray > 0).map((id) => (id === 'tray' ? 12 + 32 * tray : (WIDTHS[id] ?? 140)));
  return widths.reduce((sum, width) => sum + width + 8, 0);
}

function sides(islands: string[], tray: number, together: Together): [number, number] {
  const [from, to] = middle(islands, together);
  return [side(islands.slice(0, from), tray), side(islands.slice(to), tray)];
}

type Together = (a: string, b: string) => boolean;
const ALONE: Together = () => false;

/** From where to where the apps stand, with all that is in one pill with them. */
function middle(islands: string[], together: Together): [number, number] {
  const ours = (id: string) => id === 'apps' || together(id, 'apps');
  return [islands.findIndex(ours), islands.map(ours).lastIndexOf(true) + 1];
}

/** With the apps in the middle of the screen, both sides get as much as the longer one needs. */
function centredNeeds(islands: string[], tray: number, together: Together): number {
  const [from, to] = middle(islands, together);
  return side(islands.slice(from, to), tray) - 8 + 2 * (Math.max(...sides(islands, tray, together)) + 8);
}

/** Several widgets in one pill can't be shared out between both sides. */
export const hasGroups = (islands: string[], together: Together) => islands.some((id, k) => k > 0 && together(islands[k - 1]!, id));
/** How much longer one side may be, before the row stands in the middle as a whole. */
const UNEVEN = 300;

/** Whether the apps stand in the middle of the screen, or the whole row does. */
export function appsInMiddle(islands: string[], tray: number, width: number, together: Together): boolean {
  if (!islands.includes('apps') || !hasGroups(islands, together)) return islands.includes('apps');
  const [before, after] = sides(islands, tray, together);
  return centredNeeds(islands, tray, together) <= width && Math.abs(before - after) <= UNEVEN;
}

/**
 * The order in which the islands are shown on a screen of this width, with the
 * apps in the middle: what has no room on its side goes over to the end of the
 * other one, the outermost first. `together`: two of them are in one pill,
 * which goes as a whole or not at all.
 */
export function balanced(islands: string[], tray: number, width: number, together: Together = ALONE): string[] {
  let order = islands;
  while (order.includes('apps') && centredNeeds(order, tray, together) > width) {
    const [apps, rest] = middle(order, together);
    const [before, after] = sides(order, tray, together);
    const left = before >= after;
    // The button for the desktop keeps its corner.
    const end = order.length - (order.at(-1) === 'show-desktop' ? 1 : 0);
    const from = left ? Array.from({ length: apps }, (_, k) => k) : Array.from({ length: Math.max(0, end - rest) }, (_, k) => end - 1 - k);
    const now = centredNeeds(order, tray, together);
    const next = from
      .map((k) => {
        const block = order.filter((id) => id === order[k] || together(id, order[k]!));
        if (order.indexOf(block.at(-1)!) >= end) return order;
        const others = order.filter((id) => !block.includes(id));
        others.splice(left ? end - block.length : 0, 0, ...block);
        return others;
      })
      .find((candidate) => centredNeeds(candidate, tray, together) < now);
    if (!next) break;
    order = next;
  }
  return order;
}

export interface Fit {
  /** The size at which everything fits, 1 if it does as it is. */
  size: number;
  /** Not even the smallest size is enough. */
  full: boolean;
}

/** `width`: of the screen, in the pixels a page has. */
export function barFit(islands: string[], tray: number, options: Pick<WidgetOptions, 'size' | 'appsInMiddle' | 'combine' | 'groups'>, width: number): Fit {
  const room = width / SIZE[options.size];
  // Downloads are only there now and then, and the bar does not change its size for them.
  islands = islands.filter((id) => id !== 'downloads');
  const one = together(options);
  const row = side(islands, tray) + 8;
  const centred = options.appsInMiddle && islands.includes('apps') ? centredNeeds(balanced(islands, tray, room, one), tray, one) : row;
  // Then the whole row is in the middle, rather than small.
  const needs = hasGroups(islands, one) ? Math.min(row, centred) : centred;
  const wanted = needs <= room ? 1 : Math.floor((room / needs) * 100) / 100;
  return { size: Math.max(LEAST_FIT, wanted), full: wanted < LEAST_FIT };
}

/** "11%" for a size of 0.89. */
export const smaller = (size: number) => `${Math.round((1 - size) * 100)}%`;
