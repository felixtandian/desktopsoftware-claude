import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { parseReleaseNotes } from '../../lib/changelog';
import { ReleaseSections } from './ChangelogPage';

afterEach(cleanup);
const release = parseReleaseNotes('1.6.2', '### Added\n\n- **Widgets at the edges**: they go there.\n- Works by itself.\n\n### Fixed\n\n- The Quarantine page no longer freezes.\n')!;

describe('Go there', () => {
  it('is on each change that can be seen in the app, under what kind it is', () => {
    const go = vi.fn();
    render(<ReleaseSections release={release} onGo={go} />);
    const [added, fixed] = [screen.getByRole('region', { name: 'New' }), screen.getByRole('region', { name: 'Fixed' })];
    const buttons = [...within(added).getAllByRole('button'), ...within(fixed).getAllByRole('button')];
    expect(buttons.map((button) => button.textContent)).toEqual(['Go there: Widgets at the edges', 'Go there: Clean / Quarantine']);
    buttons.forEach((button) => fireEvent.click(button));
    expect(go.mock.calls).toEqual([[{ view: 'widgetBar', spot: 'Widgets at the edges' }], [{ view: 'quarantine' }]]);
  });
  it('is not there before the update is installed', () => {
    render(<ReleaseSections release={release} />);
    expect(screen.queryAllByRole('button')).toHaveLength(0);
  });
});
