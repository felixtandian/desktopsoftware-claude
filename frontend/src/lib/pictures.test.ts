import { afterEach, describe, expect, it, vi } from 'vitest';
import { dropPicture, pictureUrl } from './pictures';

const [create, revoke] = [URL.createObjectURL, URL.revokeObjectURL];
afterEach(() => {
  [URL.createObjectURL, URL.revokeObjectURL] = [create, revoke];
});

describe('pictureUrl', () => {
  it('keeps the picture itself, not its text', async () => {
    const made: Blob[] = [];
    URL.createObjectURL = vi.fn((blob: Blob) => `blob:${made.push(blob)}`) as typeof URL.createObjectURL;
    expect(pictureUrl(`data:image/png;base64,${btoa('\x89PNG\xff')}`)).toBe('blob:1');
    expect(made[0]?.type).toBe('image/png');
    expect(made[0]?.size).toBe(5);
    expect(pictureUrl('/widget-preview/wallpaper.jpg')).toBe('/widget-preview/wallpaper.jpg');
  });
  it('gives back only what it has made', () => {
    URL.revokeObjectURL = vi.fn();
    ['blob:1', '/a.png', null, undefined].forEach(dropPicture);
    expect(URL.revokeObjectURL).toHaveBeenCalledTimes(1);
  });
});
