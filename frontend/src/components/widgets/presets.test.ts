import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { GLASS_SCOPES, NOTE_PLACES, presetOf, STYLES, takeAll, takeover } from './presets';

describe('Minimal control', () => {
  it('knows which preset is in effect, and a mix of one’s own', () => {
    for (const presets of [STYLES, GLASS_SCOPES, NOTE_PLACES]) {
      expect(new Set(presets.map(({ id }) => id)).size).toBe(presets.length);
      for (const { id, patch } of presets) expect(presetOf({ ...WIDGET_DEFAULTS, ...patch }, presets as typeof STYLES)).toBe(id);
    }
    expect(presetOf(WIDGET_DEFAULTS, STYLES)).toBe('frosted');
    expect(presetOf(WIDGET_DEFAULTS, GLASS_SCOPES)).toBe('windows');
    expect(presetOf(WIDGET_DEFAULTS, NOTE_PLACES)).toBe('pill');
    expect(presetOf({ ...WIDGET_DEFAULTS, tint: 0.5 }, STYLES)).toBeUndefined();
    expect(presetOf({ ...WIDGET_DEFAULTS, glassApps: ['terminal'] }, GLASS_SCOPES)).toBeUndefined();
    expect(presetOf({ ...WIDGET_DEFAULTS, glassApps: [...WIDGET_DEFAULTS.glassApps].reverse() }, GLASS_SCOPES)).toBe('windows');
  });

  it('switches Start, Alt + Tab and Win + V together', () => {
    expect(takeover(WIDGET_DEFAULTS)).toBe('all');
    expect(takeover({ ...WIDGET_DEFAULTS, altTab: false })).toBe('some');
    expect(takeover({ ...WIDGET_DEFAULTS, ...takeAll(false) })).toBe('none');
    expect(takeover({ ...WIDGET_DEFAULTS, clipboardHistory: false })).toBe('some');
  });
});
