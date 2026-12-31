/**
 * Pictures from the backend come as `data:` URLs, some of them megabytes long.
 * Such a text in the page is kept once for each place that shows it, and again
 * in every style that was worked out for it. As an address that starts with
 * `blob:` the picture itself is kept once, outside of the page.
 */

const DATA_URL = /^data:([\w/+.-]+);base64,/;

/** The same picture under a short address. What is not a `data:` URL stays as it is. */
export function pictureUrl(image: string): string {
  const [start, type] = DATA_URL.exec(image) ?? [];
  if (!start || !type || typeof URL.createObjectURL !== 'function') return image;
  const text = atob(image.slice(start.length));
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i += 1) bytes[i] = text.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type }));
}

/** Gives back what `pictureUrl` has made. Nothing may show it any more. */
export function dropPicture(url: string | null | undefined): void {
  if (url?.startsWith('blob:')) URL.revokeObjectURL(url);
}

/** A loaded picture, no wider than `width`. Null where that cannot be done. */
export async function smallerPicture(picture: HTMLImageElement, width: number): Promise<string | null> {
  const scale = Math.min(1, width / picture.naturalWidth);
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(picture.naturalWidth * scale);
  canvas.height = Math.round(picture.naturalHeight * scale);
  const context = canvas.getContext('2d');
  if (!context || typeof URL.createObjectURL !== 'function') return null;
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.92));
  return blob && URL.createObjectURL(blob);
}
