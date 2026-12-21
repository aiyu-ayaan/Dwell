/** Makes a picture 128 by 128 and small enough to be stored with the app. Nothing of it is cut off. */
export async function shrink(file: File): Promise<string> {
  let picture: ImageBitmap;
  try { picture = await createImageBitmap(file); } catch { throw new Error('This file is not a picture that Dwell can read. Use PNG, JPEG or WebP.'); }
  const size = 128, k = Math.min(size / picture.width, size / picture.height), canvas = Object.assign(document.createElement('canvas'), { width: size, height: size });
  canvas.getContext('2d')!.drawImage(picture, (size - picture.width * k) / 2, (size - picture.height * k) / 2, picture.width * k, picture.height * k);
  // A browser that cannot write WebP gives PNG, which is below the limit at this size.
  return [.9, .6, .3].map(q => canvas.toDataURL('image/webp', q)).find(url => url.length <= 100_000) ?? canvas.toDataURL('image/jpeg', .6);
}
