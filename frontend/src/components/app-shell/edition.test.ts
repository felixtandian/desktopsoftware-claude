import { describe, expect, it, vi } from 'vitest';

vi.mock('../../lib/edition', () => ({ STORE: true, APP_NAME: 'Desktop Utility & Widgets', SHORT_NAME: 'Desktop Utility' }));

describe('the edition for the Microsoft Store', () => {
  it('has no page that needs an administrator, writes to the registry, or offers updates', async () => {
    const { ROUTES, isHere, routeFor } = await import('./routes');
    expect(ROUTES.map((route) => route.id).filter((id) => /updater|programs|driver|debloat|startup|services|effects|changelog/.test(id))).toEqual([]);
    expect(ROUTES.some((route) => route.mode === 'drivers')).toBe(false);
    expect(['dashboard', 'performance', 'cleaner', 'power', 'widgets', 'settings'].every((id) => ROUTES.some((route) => route.id === id))).toBe(true);
    expect(isHere('widgets')).toBe(true);
    // Saved links to them still have a name instead of an error.
    expect(routeFor('updater').label).toBe('Updates');
  });

  it('does not find them in the search either', async () => {
    const { isHere } = await import('./routes');
    const { PLACES } = await import('../search/places');
    expect(PLACES.length).toBeGreaterThan(50);
    expect(PLACES.every((place) => isHere(place.view))).toBe(true);
    expect(PLACES.some((place) => /administrator/i.test(place.title))).toBe(false);
  });

  it('cleans only what needs no administrator', async () => {
    const { CLEAN_GROUPS, CLEAN_TARGETS } = await import('../../types/maintenance');
    expect(CLEAN_TARGETS.length).toBeGreaterThan(8);
    expect(CLEAN_TARGETS.some((target) => target.admin)).toBe(false);
    expect(CLEAN_GROUPS.map((group) => group.id)).not.toContain('windows');
  });
});
