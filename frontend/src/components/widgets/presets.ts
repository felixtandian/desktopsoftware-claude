import type { WidgetOptions } from '../../types/widgets';
import { GLASS_APPS } from './catalog';
import { same } from '../../lib/same';
import type { OptionKey } from './settings';

/** A few options that make sense together, for Minimal control. */
export interface Preset<Id extends string = string> {
  id: Id;
  label: string;
  hint: string;
  patch: Partial<WidgetOptions>;
}

/** The first one is how the widgets come. */
export const STYLES: Preset[] = [
  { id: 'frosted', label: 'Frosted', hint: 'Blurs what is behind it', patch: { glass: 'live', tint: 0.62, shadow: true, shadowStrength: 1, motion: 'springy' } },
  { id: 'clear', label: 'Clear', hint: 'More of your wallpaper', patch: { glass: 'wallpaper', tint: 0.34, shadow: true, shadowStrength: 0.8, motion: 'springy' } },
  { id: 'calm', label: 'Calm', hint: 'Easy on the PC', patch: { glass: 'wallpaper', tint: 0.62, shadow: false, shadowStrength: 1, motion: 'calm' } },
  { id: 'solid', label: 'Solid', hint: 'No glass at all', patch: { glass: 'solid', tint: 0.62, shadow: true, shadowStrength: 1, motion: 'calm' } },
];

/** Which other windows have glass. */
export const GLASS_SCOPES: Preset<'none' | 'windows' | 'all'>[] = [
  { id: 'none', label: 'None', hint: 'Other windows stay as they are.', patch: { glassApps: [] } },
  { id: 'windows', label: 'Windows', hint: 'File Explorer, Settings, Notepad and other parts of Windows.', patch: { glassApps: GLASS_APPS.map(({ id }) => id).filter((id) => id !== 'others') } },
  { id: 'all', label: 'All apps', hint: 'Every app except games. Takes more of the graphics card.', patch: { glassApps: GLASS_APPS.map(({ id }) => id) } },
];

/** Where notifications go. Quiet comes first: it wins over the place. */
export const NOTE_PLACES: Preset<'quiet' | 'pill' | 'top'>[] = [
  { id: 'pill', label: 'In the bar', hint: 'They appear in the pill in the middle of the bar.', patch: { doNotDisturb: false, noteIsland: false, alertsInPill: true } },
  { id: 'top', label: 'At the top', hint: 'They glide in at the top of the screen.', patch: { doNotDisturb: false, noteIsland: true } },
  { id: 'quiet', label: 'Quiet', hint: 'They wait behind the clock.', patch: { doNotDisturb: true } },
];

const fits = (options: WidgetOptions, patch: Partial<WidgetOptions>) =>
  Object.entries(patch).every(([key, value]) => {
    const now = options[key as keyof WidgetOptions];
    // The order in which apps were switched on makes no difference.
    return Array.isArray(now) && Array.isArray(value) ? same([...now].sort(), [...value].sort()) : same(now, value);
  });

/** The preset that is in effect, or undefined for a mix of one's own. */
export function presetOf<Id extends string>(options: WidgetOptions, presets: Preset<Id>[]): Id | undefined {
  return presets.find(({ patch }) => fits(options, patch))?.id;
}

const TAKEN = ['winKey', 'altTab', 'clipboardKey'] as const;

/** On Windows 10 there is no live blur: the glass is a still picture of the wallpaper. */
export const styleHint = ({ patch, hint }: Preset, windows10: boolean) => (windows10 && patch.glass === 'live' ? 'With your blurred wallpaper' : hint);

/** Whether Start, Alt + Tab and Win + V are the ones of the widgets: all, none or some of them. */
export function takeover(options: WidgetOptions): 'all' | 'none' | 'some' {
  // Without anything remembered, Win + V stays the one of Windows.
  const on = TAKEN.filter((key) => options[key] && (key !== 'clipboardKey' || options.clipboardHistory)).length;
  return on === TAKEN.length ? 'all' : on === 0 ? 'none' : 'some';
}

/** Every option Minimal control changes, for its own way back to default. */
export const MINIMAL_KEYS: OptionKey[] = [
  ...new Set<OptionKey>([
    ...[...STYLES, ...GLASS_SCOPES, ...NOTE_PLACES].flatMap(({ patch }) => Object.keys(patch) as OptionKey[]),
    ...TAKEN, 'theme', 'accent', 'size', 'islands', 'shrink', 'edge', 'hide', 'allScreens', 'stepAside', 'desktopOn', 'notchOn',
  ]),
];

export const takeAll = (on: boolean): Partial<WidgetOptions> => Object.fromEntries(TAKEN.map((key) => [key, on]));
