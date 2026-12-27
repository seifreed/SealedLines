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
  // Cada canal pesa lo suyo: rojo 77, verde 150 y azul 29, sobre 256.
  const channels = new Uint8ClampedArray([
    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 10, 20, 30, 0,
  ]);
  expect(
    Array.from(atob(lumaBase64(channels)), (c) => c.charCodeAt(0)),
  ).toEqual([76, 149, 28, (10 * 77 + 20 * 150 + 30 * 29) >> 8]);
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
  // Con un contexto que sí dibuja: lo que falta es la imagen.
  const context = vi
    .spyOn(HTMLCanvasElement.prototype, "getContext")
    .mockReturnValue({
      drawImage: vi.fn(),
      getImageData: (
        _x: number,
        _y: number,
        width: number,
        height: number,
      ) => ({
        width,
        height,
        data: new Uint8ClampedArray(width * height * 4),
      }),
    } as unknown as CanvasRenderingContext2D);
  expect(captureLuma(videoOf(640, 480, 1), canvas, MAX_PIXELS)).toBeNull();
  expect(captureLuma(videoOf(0, 480), canvas, MAX_PIXELS)).toBeNull();
  expect(captureLuma(videoOf(640, 0), canvas, MAX_PIXELS)).toBeNull();
  expect(captureLuma(videoOf(0, 0, 1), canvas, MAX_PIXELS)).toBeNull();
  // Un solo píxel ya es una imagen.
  expect(captureLuma(videoOf(1, 1), canvas, MAX_PIXELS)).toEqual({
    width: 1,
    height: 1,
    luma: btoa("\0"),
  });
  context.mockReturnValue(null);
  expect(captureLuma(videoOf(640, 480), canvas, MAX_PIXELS)).toBeNull();
});

it("QR: con la imagen actual disponible ya se captura, sin esperar a tener las siguientes", () => {
  const canvas = document.createElement("canvas");
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    drawImage: vi.fn(),
    getImageData: (_x: number, _y: number, width: number, height: number) => ({
      width,
      height,
      data: new Uint8ClampedArray(width * height * 4),
    }),
  } as unknown as CanvasRenderingContext2D);
  // HAVE_CURRENT_DATA es 2: hay imagen que dibujar.
  expect(captureLuma(videoOf(4, 2, 2), canvas, MAX_PIXELS)).toEqual({
    width: 4,
    height: 2,
    luma: btoa("\0".repeat(8)),
  });
});

it("QR: una imagen pequeña no se amplía y el lienzo se vacía al terminar", () => {
  const canvas = document.createElement("canvas");
  const drawImage = vi.fn();
  const read = vi.fn();
  const getContext = vi
    .spyOn(HTMLCanvasElement.prototype, "getContext")
    .mockReturnValue({
      drawImage,
      getImageData: (x: number, y: number, width: number, height: number) => {
        // Se lee lo que ya se ha dibujado, desde la esquina.
        read(x, y, drawImage.mock.calls.length);
        return {
          width,
          height,
          data: new Uint8ClampedArray(width * height * 4),
        };
      },
    } as unknown as CanvasRenderingContext2D);
  const video = videoOf(4, 2);
  const frame = captureLuma(video, canvas, MAX_PIXELS);
  expect(frame).toEqual({ width: 4, height: 2, luma: btoa("\0".repeat(8)) });
  expect(drawImage).toHaveBeenCalledExactlyOnceWith(video, 0, 0, 4, 2);
  expect(read).toHaveBeenCalledExactlyOnceWith(0, 0, 1);
  // El lienzo se lee muchas veces por segundo: se pide uno preparado para eso.
  expect(getContext).toHaveBeenCalledExactlyOnceWith("2d", {
    willReadFrequently: true,
  });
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
  // Tampoco cuando el límite no es un cuadrado perfecto ni la imagen
  // apaisada: el lado se redondea hacia abajo.
  const square = (maxPixels: number) => {
    const frame = captureLuma(videoOf(1000, 1000), canvas, maxPixels);
    return [frame?.width, frame?.height];
  };
  expect(square(10)).toEqual([3, 3]);
  expect(square(99)).toEqual([9, 9]);
  expect(square(100)).toEqual([10, 10]);
  // Una imagen vertical se reduce por su alto, y una estrechísima conserva al
  // menos un píxel de ancho.
  const tall = captureLuma(videoOf(720, 1280), canvas, MAX_PIXELS);
  expect([tall?.width, tall?.height]).toEqual([450, 800]);
  const narrow = captureLuma(videoOf(1, 1000), canvas, 100);
  expect([narrow?.width, narrow?.height]).toEqual([1, 10]);
  // Una imagen estrechísima conserva al menos un píxel de alto.
  const thin = captureLuma(videoOf(1000, 1), canvas, 100);
  expect([thin?.width, thin?.height]).toEqual([10, 1]);
});
