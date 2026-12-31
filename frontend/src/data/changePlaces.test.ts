import { describe, expect, it } from 'vitest';
import { ROUTES } from '../components/app-shell/routes';
import { CHANGE_KINDS } from '../lib/changelog';
import { CHANGELOG } from './changelog';
import { CHANGE_PLACES, placeOfChange } from './changePlaces';

const sources = import.meta.glob<string>(['../components/widgets/*.{ts,tsx}', '../components/settings/*.tsx', '../components/desktop/*.tsx'], { query: '?raw', import: 'default', eager: true });
const text = Object.entries(sources).filter(([path]) => !path.includes('.test.')).map(([, source]) => source).join('\n');

const lines = Object.entries(CHANGE_PLACES).flatMap(([version, all]) => all.map(([starts, view, spot]) => ({ version, starts, view, spot })));

describe('places of changes', () => {
  it.each(lines)('$version: "$starts" is one point of the changelog', ({ version, starts, view, spot }) => {
    const { changes } = CHANGELOG.find((release) => release.version === version)!;
    const points = CHANGE_KINDS.flatMap((kind) => changes[kind]).filter((point) => point.startsWith(starts));
    expect(points).toHaveLength(1);
    expect(ROUTES.some(({ id }) => id === view)).toBe(true);
    expect(placeOfChange(version, points[0]!)).toEqual(spot ? { view, spot } : { view });
  });
  it.each(lines.filter(({ spot }) => spot))('"$spot" is written on a page', ({ spot }) => {
    expect([`'${spot}'`, `"${spot}"`, `>${spot}<`].some((written) => text.includes(written))).toBe(true);
  });
  it('has no place for what works by itself', () => {
    expect(placeOfChange('1.6.2', 'One error on a page emptied the whole window')).toBeNull();
    expect(placeOfChange('0.0.1', 'Widgets at the edges')).toBeNull();
  });
});
