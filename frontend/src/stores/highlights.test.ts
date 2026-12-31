import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ROUTES } from '../components/app-shell/routes';
import { ISLANDS, islandInfo } from '../components/widgets/catalog';
import { TOOLS } from '../components/widgets/features';
import { settingsOf } from '../components/widgets/settings';
import { HIGHLIGHTS } from '../data/highlights';

const load = async () => {
  vi.resetModules();
  return (await import('./highlights')).useHighlights;
};
const newest = HIGHLIGHTS.filter((item) => item.version === '1.6.2').map((item) => item.id);

describe('what an update has brought', () => {
  beforeEach(() => localStorage.clear());

  it('is marked after an update, and only until it has been seen', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.1');
    let store = await load();
    expect(store.getState().fresh).toEqual(newest);
    store.getState().see(['atEdges', 'gauges']);
    // The new version has been started, and once more.
    localStorage.setItem('aio-last-seen-version', '1.6.2');
    store = await load();
    expect(store.getState().fresh).toEqual(newest.filter((id) => id !== 'atEdges' && id !== 'gauges'));
  });

  it('is not marked for somebody who has just installed the app', async () => {
    let store = await load();
    expect(store.getState().fresh).toEqual([]);
    localStorage.setItem('aio-last-seen-version', '1.6.2');
    store = await load();
    expect(store.getState().fresh).toEqual([]);
  });

  it('is marked for those who tried this version before it had highlights', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.2');
    expect((await load()).getState().fresh).toEqual(newest);
  });

  it('can be switched off, and shown again', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.1');
    const store = await load();
    store.getState().setOn(false);
    expect((await load()).getState().on).toBe(false);
    store.getState().see(newest);
    store.getState().again();
    expect(store.getState()).toMatchObject({ on: true, fresh: newest });
    expect((await load()).getState()).toMatchObject({ on: true, fresh: newest });
  });

  it('names things that are really there', () => {
    for (const { id, view, title } of HIGHLIGHTS) {
      expect(ROUTES.some((route) => route.id === view), id).toBe(true);
      if (view === 'widgetInside') expect(TOOLS.some((tool) => tool.name === title), id).toBe(true);
      else if (ISLANDS.some((island) => island.id === id)) expect(islandInfo(id).label, id).toBe(title);
      else if (view !== 'settings') expect(settingsOf(view).find((setting) => setting.title === title)?.keys, id).toContain(id);
    }
  });
});
