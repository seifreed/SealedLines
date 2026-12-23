import { captureLuma, clearCanvas, lumaBase64 } from "./luma";

afterEach(() => {
  vi.restoreAllMocks();
});

it("QR: la luminancia reduce cada píxel a un byte", () => {
  const rgba = new Uint8ClampedArray([
    0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 255,
  ]);
  const bytes = Array.from(atob(lumaBase64(rgba)), (c) => c.charCodeAt(0));
  expect(bytes).toEqual([0, 255, 76]);
  // Imágenes grandes: sin desbordar la pila al convertir.
  expect(atob(lumaBase64(new Uint8ClampedArray(800 * 600 * 4))).length).toBe(
    800 * 600,
  );
});

/** El máximo de píxeles que admite el núcleo simulado. */
const MAX_PIXELS = 1_000_000;

function videoOf(width: number, height: number, readyState = 4) {
  const video = document.createElement("video");
  for (const [name, value] of [
    ["videoWidth", width],
    ["videoHeight", height],
    ["readyState", readyState],
  ] as const)
    Object.defineProperty(video, name, { value });
  return video;
}

it("QR: sin imagen disponible o sin contexto de dibujo no se captura nada", () => {
  const canvas = document.createElement("canvas");
  expect(captureLuma(videoOf(640, 480, 1), canvas, MAX_PIXELS)).toBeNull();
  expect(captureLuma(videoOf(0, 480), canvas, MAX_PIXELS)).toBeNull();
  expect(captureLuma(videoOf(640, 0), canvas, MAX_PIXELS)).toBeNull();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  expect(captureLuma(videoOf(640, 480), canvas, MAX_PIXELS)).toBeNull();
});

it("QR: una imagen pequeña no se amplía y el lienzo se vacía al terminar", () => {
  const canvas = document.createElement("canvas");
  const drawImage = vi.fn();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    drawImage,
    getImageData: (_x: number, _y: number, width: number, height: number) => ({
      width,
      height,
      data: new Uint8ClampedArray(width * height * 4),
    }),
  } as unknown as CanvasRenderingContext2D);
  const video = videoOf(4, 2);
  const frame = captureLuma(video, canvas, MAX_PIXELS);
  expect(frame).toEqual({ width: 4, height: 2, luma: btoa("\0".repeat(8)) });
  expect(drawImage).toHaveBeenCalledExactlyOnceWith(video, 0, 0, 4, 2);
  clearCanvas(canvas);
  expect([canvas.width, canvas.height]).toEqual([0, 0]);
});

it("QR: la imagen se reduce a lo que prefiere la interfaz y nunca pasa de lo que admite el núcleo", () => {
  const canvas = document.createElement("canvas");
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    drawImage: vi.fn(),
    getImageData: (_x: number, _y: number, width: number, height: number) => ({
      width,
      height,
      data: new Uint8ClampedArray(width * height * 4),
    }),
  } as unknown as CanvasRenderingContext2D);
  const size = (maxPixels: number) => {
    const frame = captureLuma(videoOf(1280, 720), canvas, maxPixels);
    return [frame?.width, frame?.height];
  };
  // Con margen, manda el tamaño que prefiere la interfaz.
  expect(size(MAX_PIXELS)).toEqual([800, 450]);
  // Si el núcleo admite menos, manda su límite.
  expect(size(10_000)).toEqual([100, 56]);
  expect(size(640 * 640)).toEqual([640, 360]);
});
