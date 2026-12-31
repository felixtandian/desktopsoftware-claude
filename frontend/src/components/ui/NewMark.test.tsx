import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useHighlights } from '../../stores/highlights';
import { NewSpot, REST_MS } from './NewMark';

const mark = () => screen.queryByText('New');
const card = () => screen.getByText('A switch').parentElement!;

describe('the mark on a new option', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    localStorage.clear();
    useHighlights.setState({ on: true, fresh: ['one', 'two'] });
    render(<NewSpot id="one"><button type="button">A switch</button></NewSpot>);
    expect(mark()).not.toBeNull();
  });
  afterEach(() => vi.useRealTimers());

  it('goes when the pointer rests on it, and stays when it only passes', () => {
    fireEvent.pointerEnter(card());
    act(() => vi.advanceTimersByTime(REST_MS / 2));
    fireEvent.pointerLeave(card());
    act(() => vi.advanceTimersByTime(1000));
    expect(mark()).not.toBeNull();
    fireEvent.pointerEnter(card());
    act(() => vi.advanceTimersByTime(REST_MS));
    expect(mark()).toBeNull();
    expect(useHighlights.getState().fresh).toEqual(['two']);
  });

  it.each([
    ['a click', () => fireEvent.pointerDown(screen.getByText('A switch'))],
    ['the keyboard', () => fireEvent.focusIn(screen.getByText('A switch'))],
  ])('goes at once with %s', (_, use) => {
    use();
    expect(mark()).toBeNull();
    expect(localStorage.getItem('aio-highlights-seen')).toBe('one');
  });
});
