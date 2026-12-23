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
