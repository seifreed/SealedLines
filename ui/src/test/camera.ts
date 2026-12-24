// Cámara y lienzo sintéticos para las pruebas de lectura de códigos.
import { afterEach, beforeEach, vi } from "vitest";

/**
 * Cámara sintética: una imagen fija y una pista que se puede detener y que
 * avisa, como la real, cuando termina por su cuenta (`ended`).
 */
export function fakeCamera() {
  const track = Object.assign(new EventTarget(), { stop: vi.fn() });
  const stream = { getTracks: () => [track] } as unknown as MediaStream;
  const getUserMedia = vi.fn(() => Promise.resolve(stream));
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia },
  });
  return { track, stream, getUserMedia };
}

/** Retira la cámara sintética: el equipo vuelve a no tener ninguna. */
export function removeCamera(): void {
  Reflect.deleteProperty(navigator, "mediaDevices");
}

function define(target: object, name: string, get: () => number): void {
  Object.defineProperty(target, name, { configurable: true, get });
}

/** Imagen blanca del tamaño del lienzo, como la que devolvería el navegador. */
function whiteImage(this: HTMLCanvasElement) {
  return {
    drawImage: () => undefined,
    getImageData: () => ({
      width: this.width,
      height: this.height,
      data: new Uint8ClampedArray(this.width * this.height * 4).fill(255),
    }),
  } as unknown as CanvasRenderingContext2D;
}

/**
 * Vídeo de 1600×1200 con imagen disponible y un lienzo que devuelve píxeles
 * blancos: jsdom no implementa ninguno de los dos.
 */
export function installCameraStubs(): void {
  beforeEach(() => {
    vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    Object.defineProperty(HTMLMediaElement.prototype, "srcObject", {
      configurable: true,
      writable: true,
      value: null,
    });
    define(HTMLMediaElement.prototype, "readyState", () => 4);
    define(HTMLVideoElement.prototype, "videoWidth", () => 1600);
    define(HTMLVideoElement.prototype, "videoHeight", () => 1200);
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
      whiteImage as never,
    );
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    removeCamera();
  });
}
