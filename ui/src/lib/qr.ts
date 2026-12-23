/** Margen claro alrededor del código, en módulos. */
export const QUIET = 4;

/** Trazado SVG de los módulos oscuros: un rectángulo por tramo horizontal. */
export function modulePath(size: number, modules: string): string {
  const packed = atob(modules);
  const dark = (i: number) =>
    (packed.charCodeAt(i >> 3) & (0x80 >> (i & 7))) !== 0;
  let path = "";
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      if (!dark(y * size + x)) continue;
      let end = x;
      while (end + 1 < size && dark(y * size + end + 1)) end++;
      const width = end - x + 1;
      path += `M${x + QUIET} ${y + QUIET}h${width}v1h-${width}z`;
      x = end;
    }
  return path;
}

/** Píxeles que se convierten de una vez, para no desbordar la pila. */
const CHUNK = 8192;

/** Luminancia reducida de una imagen RGBA, un byte por píxel, en base64. */
export function lumaBase64(rgba: Uint8ClampedArray): string {
  let binary = "";
  for (let start = 0; start < rgba.length; start += 4 * CHUNK) {
    const end = Math.min(rgba.length, start + 4 * CHUNK);
    const chunk = new Array<number>((end - start) / 4);
    for (let i = start, j = 0; i < end; i += 4, j++)
      chunk[j] =
        ((rgba[i] ?? 0) * 77 +
          (rgba[i + 1] ?? 0) * 150 +
          (rgba[i + 2] ?? 0) * 29) >>
        8;
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}
