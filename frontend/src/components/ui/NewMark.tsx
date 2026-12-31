import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { useHighlights } from '../../stores/highlights';

/** How many new things are behind a button. Its frame glows with `is-new`. */
export function NewCount({ count, className }: { count: number; className?: string }) {
  if (count === 0) return null;
  return (
    <span className={cn('new-count tabular', className)} title={`${count} new`}>
      {count}<span className="sr-only"> new</span>
    </span>
  );
}

/** So long the pointer rests on it: what only passes by while scrolling has not been seen. */
export const REST_MS = 250;

/**
 * Marks an option that has come with an update. Whoever points at it, clicks it
 * or changes something in it has found it, and the mark goes at once. Nothing
 * moves then: the glow lies around the option and takes no room.
 */
export function NewSpot({ id, children, className }: { id: string | undefined; children: ReactNode; className?: string }) {
  const fresh = useHighlights((s) => s.on && id !== undefined && s.fresh.includes(id));
  const see = useHighlights((s) => s.see);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  if (!id) return <>{children}</>;
  const found = () => {
    window.clearTimeout(timer.current);
    see([id]);
  };
  const act = fresh && {
    onPointerEnter: () => {
      timer.current = window.setTimeout(found, REST_MS);
    },
    onPointerLeave: () => window.clearTimeout(timer.current),
    onPointerDownCapture: found,
    onFocusCapture: found,
    onChangeCapture: found,
  };
  return (
    <div className={cn('new-spot', fresh && 'new-spot-on', className)} {...act}>
      {fresh && <span className="new-tag">New</span>}
      {children}
    </div>
  );
}
