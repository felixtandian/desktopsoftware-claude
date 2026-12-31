import { AnimatePresence, motion } from 'motion/react';
import { cn } from '../../lib/cn';
import { springSnappy } from '../../lib/motion';
import type { RouteDef } from '../app-shell/routes';
import { useNewOn } from '../../stores/highlights';
import { Badge } from '../ui/Display';
import { NewCount } from '../ui/NewMark';
import { Tooltip } from '../ui/Tooltip';

/** Text that fades out while the rail narrows, so labels never wrap mid-animation. */
export function Label({ show, children, className }: { show: boolean; children: React.ReactNode; className?: string }) {
  return (
    <AnimatePresence initial={false}>
      {show && (
        <motion.span
          initial={{ opacity: 0, x: -4 }}
          animate={{ opacity: 1, x: 0, transition: { delay: 0.06, duration: 0.16 } }}
          exit={{ opacity: 0, transition: { duration: 0.06 } }}
          className={cn('truncate whitespace-nowrap', className)}
        >
          {children}
        </motion.span>
      )}
    </AnimatePresence>
  );
}

export function NavItem({ route, expanded, active, badge, onSelect }: { route: RouteDef; expanded: boolean; active: boolean; badge: string | undefined; onSelect: () => void }) {
  const Icon = route.icon;
  const fresh = useNewOn({ view: route.id });
  const button = (
    <button
      type="button"
      onClick={onSelect}
      aria-current={active ? 'page' : undefined}
      aria-label={expanded ? undefined : route.label}
      className={cn(
        'relative flex h-9 w-full items-center gap-3 rounded-[12px] text-left text-[13px] font-medium outline-none transition-colors',
        expanded ? 'px-3' : 'justify-center px-0',
        active ? 'text-text' : 'text-muted hover:bg-[var(--hover)] hover:text-text',
        fresh > 0 && 'is-new',
      )}
    >
      {active && (
        <motion.span
          layoutId="nav-active-pill"
          transition={springSnappy}
          className="absolute inset-0 rounded-[12px]"
          style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}
          aria-hidden
        />
      )}
      <Icon size={17} strokeWidth={active ? 2.2 : 1.8} className={cn('relative shrink-0', active && 'text-accent')} aria-hidden />
      <Label show={expanded} className="relative flex-1">
        {route.label}
      </Label>
      {expanded && route.soon && (
        <span className="relative rounded-full px-1.5 text-[9.5px] font-semibold uppercase tracking-wider text-faint" style={{ background: 'var(--surface-sunken)' }}>
          Soon
        </span>
      )}
      {badge && expanded && (
        <Badge tone={route.id === 'notifications' ? 'accent' : 'neutral'} className="relative">
          {badge}
        </Badge>
      )}
      <NewCount count={fresh} className={expanded ? 'relative' : 'absolute right-1 top-0.5'} />
      {badge && !expanded && <span className="absolute right-3 top-2 h-1.5 w-1.5 rounded-full bg-accent" aria-hidden />}
    </button>
  );
  return expanded ? button : (
    <Tooltip content={badge ? `${route.label} · ${badge}` : route.label} side="right">
      {button}
    </Tooltip>
  );
}
