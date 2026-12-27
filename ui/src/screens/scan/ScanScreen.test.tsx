import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
} from "@testing-library/react";
import type { Action, View } from "../../ipc/types";
import {
  fakeCamera,
  installCameraStubs,
  removeCamera,
} from "../../test/camera";
import {
  casesOf,
  expectAccessible,
  openView as open,
  previewOf,
  sent,
  core as state,
  project,
  show,
} from "../../test/harness";
import { heldCore } from "../../test/held";
import { cameraFailure } from "./useCamera";

installCameraStubs();

/**
 * Un rato de reloj ficticio: decenas de capturas al ritmo del lector (una
 * cada 120 ms). Basta para ver que se captura y que deja de capturarse; un
 * minuto eran quinientas por tramo y no cabía en el plazo de un equipo lento.
 */
const A_WHILE_MS = 5_000;

it("QR: el lector envía luminancia reducida y suelta la cámara al cambiar de pantalla", async () => {
  const camera = fakeCamera();
  /** Lo que el vídeo tenía conectado cada vez que se le pidió arrancar. */
  const connected: unknown[] = [];
  vi.spyOn(HTMLMediaElement.prototype, "play").mockImplementation(function (
    this: HTMLMediaElement,
  ) {
    connected.push(this.srcObject);
    return Promise.resolve();
  });
  await show(open({ type: "scan", received: 0, total: 0 }));
  await screen.findByText("Buscando el primer código…");
  expect(camera.getUserMedia).toHaveBeenCalledExactlyOnceWith({
    audio: false,
    video: {
      facingMode: "environment",
      width: { ideal: 1280 },
      height: { ideal: 720 },
    },
  });
  await waitFor(() => expect(sent("scan_frame").length).toBeGreaterThan(0));
  // El vídeo enseña la cámara dentro de la página, y ya la tenía al arrancar.
  const video = screen.getByLabelText<HTMLVideoElement>("Vista de la cámara");
  expect(video.srcObject).toBe(camera.stream);
  expect(video.playsInline).toBe(true);
  expect(connected).toEqual([camera.stream]);
  screen.getByText("Intercambio sin archivos");
  screen.getByText(/Apunta la cámara a los códigos del otro equipo/);
  // Con la cámara en marcha no se ofrece el archivo.
  expect(screen.queryByRole("button", { name: /Abrir un archivo/ })).toBeNull();
  const image = sent("scan_frame")[0] as Extract<
    Action,
    { type: "scan_frame" }
  >;
  // 1600×1200 reducido a 800 de lado mayor; un byte por píxel.
  expect([image.width, image.height]).toEqual([800, 600]);
  expect(atob(image.luma).length).toBe(800 * 600);
  expect(camera.track.stop).not.toHaveBeenCalled();
  // El núcleo anuncia progreso y después pasa al resumen: la cámara se cierra.
  await project(open({ type: "scan", received: 2, total: 5 }));
  // El progreso se anuncia: es una región de estado, no un párrafo mudo.
  const progress = await screen.findByText("Tramas recibidas: 2 de 5");
  expect(screen.getAllByRole("status")).toContain(progress);
  expect(progress.getAttribute("aria-live")).toBe("polite");
  const bar = screen.getByRole<HTMLProgressElement>("progressbar", {
    name: "Tramas recibidas",
  });
  expect([bar.value, bar.max]).toEqual([2, 5]);
  await expectAccessible();
  await project(
    open({
      type: "preview",
      preview: previewOf({ purpose: "delivery" }),
    }),
  );
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(camera.track.stop).toHaveBeenCalledOnce();
});

it("QR: con la primera trama ya hay barra de progreso", async () => {
  fakeCamera();
  await show(open({ type: "scan", received: 1, total: 1 }));
  await screen.findByText("Tramas recibidas: 1 de 1");
  expect(
    screen.getByRole<HTMLProgressElement>("progressbar", {
      name: "Tramas recibidas",
    }).max,
  ).toBe(1);
});

it("QR: al cerrar la pantalla, el lienzo intermedio no retiene ninguna imagen", async () => {
  vi.useFakeTimers();
  fakeCamera();
  const canvases: HTMLCanvasElement[] = [];
  const create = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation(
    (name: string, options?: ElementCreationOptions) => {
      const element = create(name, options);
      if (element instanceof HTMLCanvasElement) canvases.push(element);
      return element;
    },
  );
  await show(open({ type: "scan", received: 0, total: 0 }));
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  expect(canvases.map(({ width, height }) => [width, height])).toEqual([
    [800, 600],
  ]);
  await project(
    open({ type: "preview", preview: previewOf({ purpose: "delivery" }) }),
  );
  expect(canvases.map(({ width, height }) => [width, height])).toEqual([
    [0, 0],
  ]);
});

it("QR: entre dos imágenes enviadas al lector pasan 120 ms", async () => {
  vi.useFakeTimers();
  fakeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await act(() => vi.advanceTimersByTimeAsync(0));
  const before = sent("scan_frame").length;
  expect(before).toBe(1);
  await act(() => vi.advanceTimersByTimeAsync(119));
  expect(sent("scan_frame").length).toBe(before);
  await act(() => vi.advanceTimersByTimeAsync(1));
  expect(sent("scan_frame").length).toBe(before + 1);
  await act(() => vi.advanceTimersByTimeAsync(1_200));
  expect(sent("scan_frame").length).toBe(before + 11);
});

it("QR: si el vídeo no arranca con la cámara ya concedida, se suelta y se explica", async () => {
  const camera = fakeCamera();
  vi.spyOn(HTMLMediaElement.prototype, "play").mockRejectedValue(
    new DOMException("Centinela", "AbortError"),
  );
  await show(open({ type: "scan", received: 0, total: 0 }));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("La cámara está ocupada o no responde");
  expect(document.body.textContent).not.toContain("Centinela");
  // La cámara no queda encendida mientras se enseña el fallo.
  expect(camera.track.stop).toHaveBeenCalledOnce();
  expect(sent("scan_frame")).toHaveLength(0);
});

it("QR: mientras se busca el primer código no hay barra de progreso", async () => {
  fakeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await screen.findByText("Buscando el primer código…");
  expect(screen.queryByRole("progressbar")).toBeNull();
});

it("QR: con la pantalla cerrada no se captura ni se envía ninguna imagen más", async () => {
  // Reloj ficticio: las capturas se cuentan por su ritmo, sin esperar.
  vi.useFakeTimers();
  fakeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  expect(sent("scan_frame").length).toBeGreaterThan(1);
  await project(
    open({ type: "preview", preview: previewOf({ purpose: "delivery" }) }),
  );
  screen.getByRole("button", { name: "Guardar y mostrar mensajes" });
  const before = sent("scan_frame").length;
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  expect(sent("scan_frame").length).toBe(before);
});

it("QR: bloquear, cubrir la vista y cancelar sueltan la cámara", async () => {
  for (const close of [
    () => act(() => state.listeners.get("privacy-lock")?.()),
    () => act(() => state.listeners.get("privacy-cover")?.()),
    () =>
      fireEvent.click(
        screen.getByRole("button", { name: "Cancelar la lectura" }),
      ),
  ]) {
    const camera = fakeCamera();
    const { unmount } = await show(
      open({ type: "scan", received: 0, total: 0 }),
    );
    await screen.findByText("Buscando el primer código…");
    // Lo que el núcleo responderá a la cancelación.
    state.view = open(casesOf());
    close();
    await waitFor(() => expect(camera.track.stop).toHaveBeenCalledOnce());
    unmount();
  }
  expect(sent("scan_cancel")).toHaveLength(1);
});

it("QR: si el permiso llega con la pantalla ya cerrada, la cámara se suelta", async () => {
  const camera = fakeCamera();
  let grant: (stream: MediaStream) => void = () => undefined;
  const stream = { getTracks: () => [camera.track] } as unknown as MediaStream;
  camera.getUserMedia.mockImplementation(
    () => new Promise<MediaStream>((resolve) => (grant = resolve)),
  );
  const { unmount } = await show(open({ type: "scan", received: 0, total: 0 }));
  await screen.findByText("Abriendo la cámara…");
  unmount();
  await act(() => {
    grant(stream);
    return Promise.resolve();
  });
  expect(camera.track.stop).toHaveBeenCalledOnce();
  expect(sent("scan_frame")).toHaveLength(0);
});

it("QR: sin cámara o sin permiso se explica y se vuelve al archivo", async () => {
  const cases: [(() => void) | null, string, string][] = [
    [null, "La cámara no está disponible en este equipo", "viewer"],
    [
      () =>
        fakeCamera().getUserMedia.mockRejectedValue(
          new DOMException("denegado", "NotAllowedError"),
        ),
      "No hay permiso para usar la cámara",
      "source",
    ],
    [
      () =>
        fakeCamera().getUserMedia.mockRejectedValue(
          new DOMException("ausente", "NotFoundError"),
        ),
      "No se ha encontrado ninguna cámara",
      "viewer",
    ],
    [
      () =>
        fakeCamera().getUserMedia.mockRejectedValue(
          new DOMException("ocupada", "NotReadableError"),
        ),
      "La cámara está ocupada o no responde",
      "viewer",
    ],
  ];
  for (const [prepare, message, mode] of cases) {
    removeCamera();
    prepare?.();
    state.actions = [];
    const { unmount } = await show(
      open({ type: "scan", received: 0, total: 0 }, mode as View["mode"]),
    );
    const alert = await screen.findByText(message, { exact: false });
    expect(alert.getAttribute("role")).toBe("alert");
    expect(alert.textContent).toContain("intercambio por archivo");
    expect(screen.queryByLabelText("Vista de la cámara")).toBeNull();
    expect(sent("scan_frame")).toHaveLength(0);
    fireEvent.click(
      screen.getByRole("button", {
        name:
          mode === "source"
            ? "Abrir un archivo de petición"
            : "Abrir un archivo de entrega o ampliación",
      }),
    );
    await waitFor(() => expect(sent("choose_exchange")).toHaveLength(1));
    fireEvent.click(screen.getByRole("button", { name: "Volver" }));
    await waitFor(() => expect(sent("scan_cancel")).toHaveLength(1));
    unmount();
  }
});

it("QR: la pantalla sin cámara es accesible y un fallo se clasifica solo por su nombre", async () => {
  removeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await screen.findByRole("alert");
  await expectAccessible();
  expect(
    [
      { name: "SecurityError" },
      { name: "OverconstrainedError" },
      { name: "AbortError" },
      { name: "TypeError", message: "Centinela" },
      "texto suelto",
      null,
    ].map(cameraFailure),
  ).toEqual([
    "denied",
    "missing",
    "busy",
    "unavailable",
    "unavailable",
    "unavailable",
  ]);
});

it("QR: si la cámara se desenchufa durante la lectura, se suelta, se explica y no se envía nada más", async () => {
  vi.useFakeTimers();
  const camera = fakeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  const video = screen.getByLabelText<HTMLVideoElement>("Vista de la cámara");
  expect(video.srcObject).toBe(camera.stream);
  act(() => {
    camera.track.dispatchEvent(new Event("ended"));
  });
  // El vídeo deja de tener la cámara conectada.
  expect(video.srcObject).toBeNull();
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("La cámara no está disponible");
  expect(alert.textContent).toContain("intercambio por archivo");
  expect(screen.queryByLabelText("Vista de la cámara")).toBeNull();
  expect(camera.track.stop).toHaveBeenCalledOnce();
  const before = sent("scan_frame").length;
  expect(before).toBeGreaterThan(1);
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  expect(sent("scan_frame").length).toBe(before);
  // Queda el intercambio por archivo, como cuando no hay cámara.
  screen.getByRole("button", {
    name: "Abrir un archivo de entrega o ampliación",
  });
  // Al salir no se vuelve a detener una cámara ya soltada.
  cleanup();
  expect(camera.track.stop).toHaveBeenCalledOnce();
});

it("QR: si la imagen de la cámara deja de poder leerse, se suelta, se explica y no se envía nada más", async () => {
  vi.useFakeTimers();
  const camera = fakeCamera();
  await show(open({ type: "scan", received: 0, total: 0 }));
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  screen.getByLabelText("Vista de la cámara");
  const before = sent("scan_frame").length;
  expect(before).toBeGreaterThan(1);
  expect(camera.track.stop).not.toHaveBeenCalled();
  // El lienzo deja de entregar píxeles, como cuando el sistema retira la
  // imagen sin terminar la pista.
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    (() => ({
      drawImage: () => undefined,
      getImageData: () => {
        throw new DOMException("Centinela", "InvalidStateError");
      },
    })) as never,
  );
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("La cámara no está disponible");
  expect(alert.textContent).toContain("intercambio por archivo");
  expect(document.body.textContent).not.toContain("Centinela");
  expect(screen.queryByLabelText("Vista de la cámara")).toBeNull();
  expect(camera.track.stop).toHaveBeenCalledOnce();
  expect(sent("scan_frame").length).toBe(before);
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  expect(sent("scan_frame").length).toBe(before);
  screen.getByRole("button", {
    name: "Abrir un archivo de entrega o ampliación",
  });
});

it("QR: con una imagen en vuelo la pantalla no queda ocupada y se puede cancelar la lectura", async () => {
  vi.useFakeTimers();
  fakeCamera();
  const scanning = open({ type: "scan", received: 0, total: 0 });
  await show(scanning);
  const held = heldCore(scanning);
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  // El núcleo aún no ha respondido a la imagen.
  expect(held.inFlight()).toEqual(["scan_frame"]);
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("false");
  const cancel = screen.getByRole<HTMLButtonElement>("button", {
    name: "Cancelar la lectura",
  });
  expect(cancel.matches(":disabled")).toBe(false);
  fireEvent.click(cancel);
  expect(held.inFlight()).toEqual(["scan_frame", "scan_cancel"]);
});

it("QR: el rechazo de una imagen se lee y la siguiente imagen admitida lo retira", async () => {
  vi.useFakeTimers();
  fakeCamera();
  const scanning = open({ type: "scan", received: 0, total: 0 });
  await show(scanning);
  const held = heldCore(scanning);
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  await held.answer("scan_frame", {
    ...scanning,
    error: { key: "codes_foreign" },
  });
  expect(screen.getByRole("alert").textContent).toContain(
    "Ese código pertenece a otro envío",
  );
  // La respuesta de una imagen es un resultado, no una consulta que calla:
  // si el núcleo ya no rechaza, el fallo anterior deja de estar a la vista.
  await act(() => vi.advanceTimersByTimeAsync(A_WHILE_MS));
  await held.answer("scan_frame", scanning);
  expect(screen.queryByRole("alert")).toBeNull();
});

it("QR: las tramas recibidas se cuentan con los millares del idioma", async () => {
  fakeCamera();
  await show(open({ type: "scan", received: 1_000, total: 1_200 }));
  await screen.findByText("Tramas recibidas: 1 000 de 1 200");
});
