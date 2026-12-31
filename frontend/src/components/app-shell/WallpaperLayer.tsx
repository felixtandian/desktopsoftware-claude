import { useEffect, useRef, useState } from 'react';
import { invoke, insideTauri } from '../../lib/bridge';
import { dropPicture, pictureUrl } from '../../lib/pictures';

interface Wallpaper {
  image: string | null;
  color: string | null;
}

/**
 * Measures the wallpaper and sets on <html>: --wall-lo / --wall-hi (the
 * brightness of its darkest and brightest parts, 1st and 99th percentile)
 * and --wall-busy (spread of brightness). tokens.css derives the tint from
 * them: light mode follows the darkest parts, dark mode the brightest, so a
 * white sailboat on a dark sea can't wash out dark-mode text.
 */
function measure(wallpaper: Wallpaper) {
  const root = document.documentElement.style;
  const apply = (lo: number, hi: number, busy: number) => {
    root.setProperty('--wall-lo', lo.toFixed(3));
    root.setProperty('--wall-hi', hi.toFixed(3));
    root.setProperty('--wall-busy', busy.toFixed(3));
  };
  if (wallpaper.image) {
    const img = new Image();
    img.onload = () => {
      // A tiny copy is enough for averages, and costs nothing to read.
      const canvas = document.createElement('canvas');
      canvas.width = 48;
      canvas.height = 27;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      if (!ctx) return;
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const values: number[] = [];
      for (let i = 0; i < data.length; i += 4) values.push((0.2126 * data[i]! + 0.7152 * data[i + 1]! + 0.0722 * data[i + 2]!) / 255);
      const mean = values.reduce((sum, value) => sum + value, 0) / values.length;
      const spread = Math.sqrt(values.reduce((sum, value) => sum + (value - mean) ** 2, 0) / values.length);
      const sorted = [...values].sort((x, y) => x - y);
      const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] ?? mean;
      apply(at(0.01), at(0.99), spread);
    };
    img.src = wallpaper.image;
  } else if (wallpaper.color) {
    const [r = 0, g = 0, b = 0] = (wallpaper.color.match(/\d+/g) ?? []).map(Number);
    const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
    apply(luma, luma, 0);
  }
}

/** The picture, blurred as `blur` pixels would on a screen 1920 wide, and small. */
async function softened(image: string, blur: number): Promise<string> {
  const img = new Image();
  img.src = image;
  await img.decode();
  const width = 384;
  const height = Math.max(1, Math.round((width * img.naturalHeight) / img.naturalWidth));
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d');
  if (!ctx) return image;
  const soft = (blur * width) / 1920;
  ctx.filter = `blur(${soft}px) saturate(1.35)`;
  // A little larger than the canvas, or its edges would fade to nothing.
  const over = soft * 2;
  ctx.drawImage(img, -over, -over, width + 2 * over, height + 2 * over);
  return canvas.toDataURL('image/jpeg', 0.9);
}

/**
 * The painted Acrylic/Glass backdrop: the desktop wallpaper, blurred, laid
 * out at the monitor's size and shifted by the window's position, so it lines
 * up with the real desktop and moves as the window moves, like Mica.
 *
 * It is blurred once, into a small picture. The full one would take some 30 MB
 * decoded, and a CSS blur of that size far more on the graphics card.
 */
export function WallpaperLayer({ kind }: { kind: string }) {
  const active = kind === 'acrylic' || kind === 'glass';
  const [wallpaper, setWallpaper] = useState<Wallpaper | null>(null);
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!active || !insideTauri) return;
    let disposed = false;
    invoke<Wallpaper>('window_wallpaper')
      .then(async ({ image: sent, color }) => {
        const value = { image: sent && pictureUrl(sent), color };
        measure(value);
        const image = value.image && (await softened(value.image, kind === 'acrylic' ? 64 : 48));
        dropPicture(value.image);
        if (!disposed) setWallpaper({ ...value, image });
      })
      .catch(() => !disposed && setWallpaper({ image: null, color: null }));
    return () => {
      disposed = true;
    };
  }, [active, kind]);

  // Runs once the layer exists (it renders only after the wallpaper loads),
  // then again on every move, resize or DPI change.
  const ready = Boolean(wallpaper?.image || wallpaper?.color);
  useEffect(() => {
    if (!active || !insideTauri || !ready) return;
    let disposed = false;
    const cleanups: (() => void)[] = [];
    void import('@tauri-apps/api/window').then(async ({ currentMonitor, getCurrentWindow }) => {
      const win = getCurrentWindow();
      const place = async () => {
        const [position, monitor, scale] = await Promise.all([win.outerPosition(), currentMonitor(), win.scaleFactor()]);
        const el = layer.current;
        if (disposed || !el || !monitor) return;
        // Everything in CSS pixels: the monitor box, and where the window sits in it.
        el.style.width = `${monitor.size.width / scale}px`;
        el.style.height = `${monitor.size.height / scale}px`;
        el.style.transform = `translate3d(${(monitor.position.x - position.x) / scale}px, ${(monitor.position.y - position.y) / scale}px, 0)`;
      };
      await place();
      const unMoved = await win.onMoved(() => void place());
      const unResized = await win.onResized(() => void place());
      const unScale = await win.onScaleChanged(() => void place());
      cleanups.push(unMoved, unResized, unScale);
      if (disposed) cleanups.forEach((fn) => fn());
    });
    return () => {
      disposed = true;
      cleanups.forEach((fn) => fn());
    };
  }, [active, ready]);

  if (!active || !wallpaper || (!wallpaper.image && !wallpaper.color)) return null;
  return (
    <div className="wallpaper-clip" aria-hidden>
      <div
        ref={layer}
        className="wallpaper-layer"
        // Full window until the first placement measures the monitor.
        style={{
          width: '100vw',
          height: '100vh',
          backgroundColor: wallpaper.color ?? undefined,
          backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined,
        }}
      />
    </div>
  );
}
