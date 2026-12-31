import { expect, it } from 'vitest';
import { arrange } from './arrange';
import { ALL_KEYS, PRESETS } from './keys';
import { layoutKeys } from './layout';
import { MOUSE_ASPECT, mouseUnits, sizes } from './size';
import type { KeyboardSettings } from './types';

const base = {
  enabled: true, mouse: true, sideButtons: true, wheel: true, x: 0, y: 0, size: 100, sameSize: true, mouseSize: 100, mouseSide: 'right', separate: false,
  mouseX: 0, mouseY: 0, monitors: [], followMouse: false, hideIdle: false, voiceDot: true, opacity: 50, style: 'glass', pressedColor: 'accent', legends: 'names',
} as const;
const CASES: Partial<KeyboardSettings>[] = [
  ...PRESETS.map(({ keys }) => ({ keys })),
  { keys: [0x11, 0x1e, 0x1f, 0x20, 0x39], mouseSide: 'left' },
  { keys: ALL_KEYS.filter((key) => key.scan % 3 === 0).map((key) => key.scan), size: 250 },
  { keys: [0x01, 0x02, 0x3b, 0x1d, 0x39, 0xe04b], mouse: false },
  { keys: [], size: 80 },
  { keys: PRESETS[0]!.keys, sameSize: false, mouseSize: 180, voiceDot: false },
  { keys: PRESETS[0]!.keys, separate: true, mouseSize: 60, sameSize: false },
];
const round = (value: number) => Math.round(value * 1000) / 1000;

function places() {
  return CASES.map((change) => {
    const settings = { ...base, keys: [], ...change } as KeyboardSettings;
    const layout = layoutKeys(settings.keys);
    const room = { width: 1200, height: 700 };
    const units = sizes(settings, layout, room);
    const parts = (settings.separate ? (['keys', 'mouse'] as const) : (['both'] as const)).map((part) => {
      const all = arrange(settings, layout, units, part);
      return { part, width: round(all.width), height: round(all.height), dot: all.dot && [all.dot.x, all.dot.y, all.dot.size].map(round) };
    });
    const mouse = units.mouse * mouseUnits(layout);
    return {
      settings,
      keys: layout.keys.map((placed) => [placed.key.scan, placed.x, placed.y, placed.w, placed.h].map(round)),
      units: [units.key, units.mouse, mouse, mouse * MOUSE_ASPECT].map(round),
      parts,
    };
  });
}

/**
 * The overlay is drawn in Rust and its preview here. Both put everything at the places in this file, which
 * `the_page_has_the_same_places` in crates/app/src/hud/layout.rs reads as well. `npx vitest run places -u` writes it anew.
 */
it('has everything where the overlay draws it', async () => {
  await expect(JSON.stringify(places())).toMatchFileSnapshot('places.json');
});
