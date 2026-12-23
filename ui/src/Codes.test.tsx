import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import axe from "axe-core";
import { App } from "./App";
import { CodesScreen, FRAME_MS, lumaBase64, modulePath } from "./Codes";
import { resetReports } from "./report";
import type { Action, CodeFrame, Preview, View } from "./types";

const state = vi.hoisted(() => ({
  view: null as View | null,
  actions: [] as Action[],
  listeners: new Map<string, () => void>(),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: async () => undefined }),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string, args: { action: Action }) => {
    if (command !== "dispatch") return undefined;
    state.actions.push(args.action);
    return state.view;
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, callback: () => void) => {
    state.listeners.set(name, callback);
    return () => state.listeners.delete(name);
  }),
}));

/** Matriz sintética: los bits indicados, por filas, empaquetados en base64. */
function frame(size: number, dark: number[]): CodeFrame {
  const packed = new Uint8Array(Math.ceil((size * size) / 8));
  for (const i of dark)
    packed[i >> 3] = (packed[i >> 3] ?? 0) | (0x80 >> (i & 7));
  return { size, modules: btoa(String.fromCharCode(...packed)) };
}
const first = frame(3, [0, 1, 4, 8]);
const frames = [first, frame(3, [2]), frame(3, [3, 4, 5])];
const open = (screenView: View["screen"], mode: View["mode"] = "viewer") => ({
  mode,
  locked: false,
  screen: screenView,
  message: "",
  error: null,
  error_code: null,
});
const preview = (purpose: Preview["purpose"]): Preview => ({
  exposure: null,
  id: "ticket",
  purpose,
  receipt_id: "RECIBO_FICTICIO",
  label: "Destino ficticio",
  lines: [],
  cumulative: [],
  positions: [2],
  all_visible: false,
  previously_denied: false,
});
const sent = (type: string) => state.actions.filter((a) => a.type === type);

/** Cámara sintética: una pista que se puede detener y una imagen fija. */
function fakeCamera() {
  const track = { stop: vi.fn() };
  const stream = { getTracks: () => [track] } as unknown as MediaStream;
  const getUserMedia = vi.fn(async () => stream);
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia },
  });
  return { track, getUserMedia };
}
const originalMatchMedia = window.matchMedia;
beforeEach(() => {
  resetReports();
  state.actions = [];
  state.listeners.clear();
  state.view = open({ type: "home" }, null);
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
  Object.defineProperty(HTMLMediaElement.prototype, "srcObject", {
    configurable: true,
    writable: true,
    value: null,
  });
  Object.defineProperty(HTMLMediaElement.prototype, "readyState", {
    configurable: true,
    get: () => 4,
  });
  Object.defineProperty(HTMLVideoElement.prototype, "videoWidth", {
    configurable: true,
    get: () => 1600,
  });
  Object.defineProperty(HTMLVideoElement.prototype, "videoHeight", {
    configurable: true,
    get: () => 1200,
  });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    function (this: HTMLCanvasElement) {
      const canvas = this;
      return {
        drawImage: () => undefined,
        getImageData: () => ({
          width: canvas.width,
          height: canvas.height,
          data: new Uint8ClampedArray(canvas.width * canvas.height * 4).fill(
            255,
          ),
        }),
      } as unknown as CanvasRenderingContext2D;
    } as never,
  );
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  window.matchMedia = originalMatchMedia;
  Reflect.deleteProperty(navigator, "mediaDevices");
});

it("QR: el trazado dibuja solo los módulos oscuros, con margen claro", () => {
  // Fila 0: dos módulos seguidos; fila 1: el central; fila 2: el último.
  expect(modulePath(3, first.modules)).toBe(
    "M4 4h2v1h-2zM5 5h1v1h-1zM6 6h1v1h-1z",
  );
  expect(modulePath(3, frame(3, []).modules)).toBe("");
});

it("QR: la luminancia reduce cada píxel a un byte", () => {
  const rgba = new Uint8ClampedArray([
    0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 255,
  ]);
  const bytes = [...atob(lumaBase64(rgba))].map((c) => c.charCodeAt(0));
  expect(bytes).toEqual([0, 255, 76]);
  // Imágenes grandes: sin desbordar la pila al convertir.
  expect(atob(lumaBase64(new Uint8ClampedArray(800 * 600 * 4))).length).toBe(
    800 * 600,
  );
});

it("QR: los códigos avanzan en bucle y se pueden pasar a mano", async () => {
  vi.useFakeTimers();
  const done = vi.fn();
  render(
    <CodesScreen kind="initial" bytes={420} frames={frames} onDone={done} />,
  );
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  act(() => void vi.advanceTimersByTime(FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 2 de 3" })).toBeTruthy();
  act(() => void vi.advanceTimersByTime(2 * FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Código siguiente" })).toBeNull();
  // Avance manual: la animación se detiene y el teclado decide.
  fireEvent.click(
    screen.getByRole("checkbox", { name: "Avance manual, sin animación" }),
  );
  act(() => void vi.advanceTimersByTime(5 * FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Código anterior" }));
  expect(screen.getByRole("img", { name: "Código 3 de 3" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Código siguiente" }));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  expect(screen.getByText("Primera entrega", { exact: false })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Retirar los códigos" }));
  expect(done).toHaveBeenCalledOnce();
});

it("QR: con movimiento reducido no hay animación y se avanza a mano", () => {
  vi.useFakeTimers();
  window.matchMedia = ((query: string) => ({
    matches: query === "(prefers-reduced-motion: reduce)",
  })) as typeof window.matchMedia;
  render(
    <CodesScreen kind="grant" bytes={420} frames={frames} onDone={() => {}} />,
  );
  act(() => void vi.advanceTimersByTime(10 * FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  expect(
    screen.getByRole<HTMLInputElement>("checkbox", {
      name: "Avance manual, sin animación",
    }).checked,
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Código siguiente" }));
  expect(screen.getByRole("img", { name: "Código 2 de 3" })).toBeTruthy();
});

it("QR: un único código no ofrece animación ni avance", () => {
  render(
    <CodesScreen
      kind="request"
      bytes={164}
      frames={frames.slice(0, 1)}
      onDone={() => {}}
    />,
  );
  expect(screen.getByRole("img", { name: "Código 1 de 1" })).toBeTruthy();
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByText("Petición", { exact: false })).toBeTruthy();
});

it("QR: sin tramas la pantalla no falla y se puede retirar", () => {
  const done = vi.fn();
  render(<CodesScreen kind="initial" bytes={0} frames={[]} onDone={done} />);
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe(
    "No hay códigos que mostrar.",
  );
  fireEvent.click(screen.getByRole("button", { name: "Retirar los códigos" }));
  expect(done).toHaveBeenCalledOnce();
});

it("QR: la pantalla de códigos sale del núcleo y es accesible", async () => {
  state.view = open(
    { type: "codes", kind: "initial", bytes: 420, frames },
    "source",
  );
  const { container } = render(<App />);
  await screen.findByRole("img", { name: /^Código \d de 3$/ });
  const result = await axe.run(container, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(result.violations).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Retirar los códigos" }));
  await waitFor(() => expect(sent("codes_done")).toHaveLength(1));
  // Al cubrir la vista, los códigos dejan de mostrarse.
  act(() => state.listeners.get("privacy-cover")?.());
  expect(screen.queryByRole("img")).toBeNull();
});

it("QR: la revisión ofrece mostrar la salida como códigos", async () => {
  state.view = open({ type: "preview", preview: preview("initial") }, "source");
  const { unmount } = render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Mostrar como códigos" }),
  );
  await waitFor(() =>
    expect(sent("commit")).toEqual([
      { type: "commit", preview_id: "ticket", confirm_all: false, codes: true },
    ]),
  );
  unmount();
  state.view = open({ type: "preview", preview: preview("grant") }, "source");
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Mostrar como códigos" }),
  );
  await waitFor(() =>
    expect(sent("decide")).toEqual([
      {
        type: "decide",
        preview_id: "ticket",
        approve: true,
        confirm_all: false,
        codes: true,
      },
    ]),
  );
});

it("QR: una entrega recibida no ofrece códigos y todo el tramo exige confirmación", async () => {
  state.view = open({ type: "preview", preview: preview("delivery") });
  const { unmount } = render(<App />);
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(
    screen.queryByRole("button", { name: "Mostrar como códigos" }),
  ).toBeNull();
  unmount();
  state.view = open(
    {
      type: "preview",
      preview: { ...preview("initial"), all_visible: true },
    },
    "source",
  );
  render(<App />);
  const codes = await screen.findByRole<HTMLButtonElement>("button", {
    name: "Mostrar como códigos",
  });
  expect(codes.disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  expect(codes.disabled).toBe(false);
});

it("QR: la petición puede mostrarse como códigos desde su confirmación", async () => {
  state.view = open({
    type: "case",
    case: {
      receipt_id: "RECIBO_FICTICIO",
      label: null,
      lines: [
        { kind: "private", position: 1 },
        { kind: "revealed", position: 2, alias: "A", text: "Texto ficticio" },
      ],
      authorized: [],
      comparison: "pendiente",
      requests: [],
      operations: [],
      new_positions: [],
    },
  });
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Pedir este mensaje" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Mostrar como códigos" }));
  await waitFor(() =>
    expect(sent("request")).toEqual([
      { type: "request", position: 1, codes: true },
    ]),
  );
  // El camino por archivo se conserva.
  fireEvent.click(screen.getByRole("button", { name: "Pedir este mensaje" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirmar" }));
  await waitFor(() =>
    expect(sent("request")[1]).toEqual({ type: "request", position: 1 }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Leer con la cámara" }));
  await waitFor(() => expect(sent("scan_start")).toHaveLength(1));
});

it("QR: el lector envía luminancia reducida y suelta la cámara al cambiar de pantalla", async () => {
  const camera = fakeCamera();
  state.view = open({ type: "scan", received: 0, total: 0 });
  render(<App />);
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
  const image = sent("scan_frame")[0] as Extract<
    Action,
    { type: "scan_frame" }
  >;
  // 1600×1200 reducido a 800 de lado mayor; un byte por píxel.
  expect([image.width, image.height]).toEqual([800, 600]);
  expect(atob(image.luma).length).toBe(800 * 600);
  expect(camera.track.stop).not.toHaveBeenCalled();
  // El núcleo anuncia progreso y después pasa al resumen: la cámara se cierra.
  state.view = open({ type: "scan", received: 2, total: 5 });
  await screen.findByText("Tramas recibidas: 2 de 5");
  expect(
    screen.getByRole<HTMLProgressElement>("progressbar", {
      name: "Tramas recibidas",
    }).value,
  ).toBe(2);
  state.view = open({ type: "preview", preview: preview("delivery") });
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(camera.track.stop).toHaveBeenCalledOnce();
  const before = sent("scan_frame").length;
  await new Promise((resolve) => setTimeout(resolve, 300));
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
    state.view = open({ type: "scan", received: 0, total: 0 });
    const { unmount } = render(<App />);
    await screen.findByText("Buscando el primer código…");
    state.view = open({ type: "cases", page: 0, cases: [] });
    close();
    await waitFor(() => expect(camera.track.stop).toHaveBeenCalledOnce());
    unmount();
  }
  expect(sent("scan_cancel")).toHaveLength(1);
});

it("QR: si el permiso llega con la pantalla ya cerrada, la cámara se suelta", async () => {
  const camera = fakeCamera();
  let grant: (stream: MediaStream) => void = () => {};
  const stream = { getTracks: () => [camera.track] } as unknown as MediaStream;
  camera.getUserMedia.mockImplementation(
    () => new Promise<MediaStream>((resolve) => (grant = resolve)),
  );
  state.view = open({ type: "scan", received: 0, total: 0 });
  const { unmount } = render(<App />);
  await screen.findByText("Abriendo la cámara…");
  unmount();
  await act(async () => grant(stream));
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
    Reflect.deleteProperty(navigator, "mediaDevices");
    prepare?.();
    state.actions = [];
    state.view = open(
      { type: "scan", received: 0, total: 0 },
      mode as View["mode"],
    );
    const { unmount } = render(<App />);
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
