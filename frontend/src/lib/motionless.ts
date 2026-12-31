import { useEffect, useRef, useState } from 'react';

/** Below this many points a gauge simply shows the new value. */
const SMALL = 3;

/**
 * Whether a gauge should glide to `value` (0-100). Readings arrive every
 * second and mostly differ a little; gliding each time would keep the window
 * painting without a pause, for a movement nobody sees.
 */
export function useGlide(value: number): boolean {
  const last = useRef(value);
  const far = Math.abs(value - last.current) >= SMALL;
  useEffect(() => {
    last.current = value;
  }, [value]);
  return far;
}

/** False for the first frame, so that a gauge can fill up when it appears. */
export function useShown(): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setShown(true));
    return () => cancelAnimationFrame(frame);
  }, []);
  return shown;
}
