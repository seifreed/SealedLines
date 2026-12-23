// Lienzo intermedio de la lectura: reduce la imagen de la cámara a luminancia.

/** Lado mayor de la imagen reducida que la interfaz prefiere enviar. */
const CAPTURE_SIDE = 800;
/** Píxeles que se convierten de una vez, para no desbordar la pila. */
const CHUNK = 8192;
/** `HTMLMediaElement.HAVE_CURRENT_DATA`: ya hay una imagen que leer. */
const HAVE_CURRENT_DATA = 2;

/** Imagen reducida de la cámara: un byte de luminancia por píxel, en base64. */
export interface LumaFrame {
  width: number;
  height: number;
  luma: string;
}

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

/**
 * Dibuja la imagen actual del vídeo en el lienzo, reducida, y la devuelve como
 * luminancia. Nunca supera `maxPixels`, el tamaño que el núcleo admite. Nulo
 * si el vídeo aún no tiene imagen o no hay contexto de dibujo.
 */
export function captureLuma(
  source: HTMLVideoElement,
  canvas: HTMLCanvasElement,
  maxPixels: number,
): LumaFrame | null {
  const width = source.videoWidth;
  const height = source.videoHeight;
  if (source.readyState < HAVE_CURRENT_DATA || width <= 0 || height <= 0)
    return null;
  // Con los dos lados por debajo de la raíz del máximo, la imagen cabe.
  const side = Math.min(CAPTURE_SIDE, Math.floor(Math.sqrt(maxPixels)));
  const scale = Math.min(1, side / Math.max(width, height));
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) return null;
  context.drawImage(source, 0, 0, canvas.width, canvas.height);
  const image = context.getImageData(0, 0, canvas.width, canvas.height);
  return {
    width: image.width,
    height: image.height,
    luma: lumaBase64(image.data),
  };
}

/** Vacía el lienzo: no queda ninguna imagen retenida. */
export function clearCanvas(canvas: HTMLCanvasElement): void {
  canvas.width = 0;
  canvas.height = 0;
}
