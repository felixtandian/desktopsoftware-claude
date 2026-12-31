import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { WidgetsAreOn } from './WidgetsAreOn';

vi.mock('../../lib/edition', () => ({ STORE: true, APP_NAME: 'Desktop Utility & Widgets', SHORT_NAME: 'Desktop Utility' }));
vi.mock('../../lib/bridge', async (original) => ({ ...(await original<typeof import('../../lib/bridge')>()), invoke: vi.fn() }));

it('asks in the Store edition before anything is turned on', async () => {
  const call = vi.mocked(invoke);
  call.mockImplementation(async (command) => (command === 'widgets_introduce' ? true : { running: true }));
  render(<WidgetsAreOn />);
  expect(await screen.findByText('Turn on your new taskbar?')).toBeTruthy();
  expect(call).not.toHaveBeenCalledWith('widgets_start', expect.anything());
  fireEvent.click(screen.getByRole('button', { name: 'Turn on' }));
  await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_start', { trial: false }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});
