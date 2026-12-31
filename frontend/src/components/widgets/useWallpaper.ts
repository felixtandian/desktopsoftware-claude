import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { dropPicture, pictureUrl, smallerPicture } from '../../lib/pictures';

interface Wallpaper {
  image: string | null;
  color: string | null;
  /** Its most vivid colour, as the widgets pick theirs. */
  accent: string | null;
  /** Read, or known to be unreadable. */
  ready: boolean;
}

type Rgb = [number, number, number];

const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const curved = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);

/** Lightness, strength and hue of a colour as the eye sees it (OKLab by Björn Ottosson). */
function seen([red, green, blue]: Rgb): [number, number, number] {
  const [r, g, b] = [linear(red), linear(green), linear(blue)];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, Math.hypot(x, y), Math.atan2(y, x)];
}

/** The other way round. What no screen can show loses strength, not its hue. */
function asSeen(l: number, strength: number, hue: number): Rgb {
  for (let k = strength; ; k = Math.max(0, k - 0.004)) {
    const [x, y] = [k * Math.cos(hue), k * Math.sin(hue)];
    const [a, b, c] = [(l + 0.3963377774 * x + 0.2158037573 * y) ** 3, (l - 0.1055613458 * x - 0.0638541728 * y) ** 3, (l - 0.0894841775 * x - 1.291485548 * y) ** 3];
    const colour: Rgb = [4.0767416621 * a - 3.3077115913 * b + 0.2309699292 * c, -1.2684380046 * a + 2.6097574011 * b - 0.3413193965 * c, -0.0041960863 * a - 0.7034186147 * b + 1.707614701 * c];
    if (k === 0 || colour.every((v) => v >= -0.0005 && v <= 1.0005)) return colour.map((v) => curved(Math.min(1, Math.max(0, v)))) as Rgb;
  }
}

/** WCAG contrast against the dark glass of the widgets (#131318). */
function contrastOnDark(colour: Rgb): number {
  const luminance = (c: Rgb) => 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]);
  return (luminance(colour) + 0.05) / (luminance([0x13 / 255, 0x13 / 255, 0x18 / 255]) + 0.05);
}

const BINS = 36;

/**
 * The accent the widgets take from a picture: the colour one would name when
 * asked for that of the picture. How much of it there is counts, how strong
 * and how bright it is. Null for a grey picture. The widgets do the same
 * (`accent` in vendor/smooth/crates/shapes/src/color.rs, MIT or Apache-2.0,
 * Smooth contributors), so the preview has the colour of the real ones.
 */
export function vividColour(data: ArrayLike<number>): string | null {
  // Weight; then, weighted once more by strength: sum, direction of the hue, lightness, strength.
  const bins = Array.from({ length: BINS }, () => [0, 0, 0, 0, 0, 0]);
  for (let i = 0; i + 3 < data.length; i += 4) {
    const [l, k, h] = seen([data[i]! / 255, data[i + 1]! / 255, data[i + 2]! / 255]);
    const weight = k * Math.min(1, Math.max(0, (k - 0.03) / 0.05)) * l * l;
    if (weight <= 0) continue;
    const turn = (h / (2 * Math.PI) + 1) % 1;
    const sure = weight * k;
    const bin = bins[Math.floor(turn * BINS) % BINS]!;
    [weight, sure, sure * k * Math.cos(h), sure * k * Math.sin(h), sure * l, sure * k].forEach((v, part) => (bin[part]! += v));
  }
  const around = (i: number) => [bins[(i + BINS - 1) % BINS]!, bins[i]!, bins[(i + 1) % BINS]!];
  const spread = (i: number) => 0.6 * around(i).reduce((sum, bin) => sum + bin[0]!, 0) + 0.4 * bins[i]![0]!;
  const best = bins.reduce((top, _, i) => (spread(i) > spread(top) ? i : top), 0);
  if (around(best).reduce((sum, bin) => sum + bin[0]!, 0) <= (data.length / 4) * 0.0002) return null;
  const [sure, x, y, light, strong] = [1, 2, 3, 4, 5].map((part) => around(best).reduce((sum, bin) => sum + bin[part]!, 0)) as [number, number, number, number, number];
  // A dull colour gets a little help, so that a button still looks like one.
  const own = strong / sure;
  const strength = own < 0.13 ? Math.min(0.13, Math.max(0.07, own * 1.2)) : Math.min(0.21, own);
  let l = Math.min(0.88, Math.max(0.64, light / sure));
  let colour = asSeen(l, strength, Math.atan2(y, x));
  while (l < 1 && contrastOnDark(colour) < 5) colour = asSeen((l += 0.01), strength, Math.atan2(y, x));
  return `#${colour.map((v) => Math.round(v * 255).toString(16).padStart(2, '0')).join('')}`;
}

function loaded(image: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = image;
  });
}

function accentOf(picture: HTMLImageElement): string | null {
  const canvas = document.createElement('canvas');
  // As many points as the widgets look at: thin lines of a strong colour count, too.
  canvas.width = 320;
  canvas.height = 180;
  const context = canvas.getContext('2d', { willReadFrequently: true });
  if (!context) return null;
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return vividColour(context.getImageData(0, 0, canvas.width, canvas.height).data);
}

/** No preview is wider than that. The whole picture of a 4K screen takes 33 MB for as long as it is shown. */
const WIDEST = 1600;
/** Which wallpaper `latest` is, so that the same one is not sent again. */
let known: string | null = null;

/** Null while it is still the one there is. */
async function load(): Promise<Wallpaper | null> {
  const { image, color, stamp } = await invoke<{ image: string | null; color: string | null; stamp?: string | null }>('window_wallpaper', { known });
  if (stamp && stamp === known) return color === latest.color ? null : { ...latest, color };
  const whole = image && pictureUrl(image);
  const picture = whole ? await loaded(whole) : null;
  const small = picture && (await smallerPicture(picture, WIDEST));
  if (small) dropPicture(whole);
  known = stamp ?? null;
  return { image: small || whole, color, accent: picture && accentOf(picture), ready: true };
}

/** The last one that was read, for all previews. */
let latest: Wallpaper = { image: null, color: null, accent: null, ready: false };
let reading: Promise<void> | null = null;
const listeners = new Set<(wallpaper: Wallpaper) => void>();

function read(): Promise<void> {
  reading ??= load()
    .then((wallpaper) => {
      if (!wallpaper) return;
      const old = latest.image;
      latest = wallpaper;
      // The previews show it until they are told of the new one.
      if (old !== latest.image) window.setTimeout(() => dropPicture(old), 1000);
    })
    .catch(() => {
      latest = { ...latest, ready: true };
    })
    .finally(() => {
      reading = null;
      listeners.forEach((tell) => tell(latest));
    });
  return reading;
}

/** The desktop wallpaper for the preview. It may have changed when the user comes back to the app. */
export function useWallpaper(): Wallpaper {
  const [wallpaper, setWallpaper] = useState<Wallpaper>(latest);
  useEffect(() => {
    // Only one of many previews looks for a new one.
    if (listeners.size === 0) window.addEventListener('focus', refocus);
    listeners.add(setWallpaper);
    if (latest.ready) setWallpaper(latest);
    else void read();
    return () => {
      listeners.delete(setWallpaper);
      if (listeners.size === 0) window.removeEventListener('focus', refocus);
    };
  }, []);
  return wallpaper;
}

function refocus() {
  void read();
}
