import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { App } from "../../App";
import type { Action, View } from "../../ipc/types";
import {
  fakeCamera,
  installCameraStubs,
  removeCamera,
} from "../../test/camera";
import {
  expectAccessible,
  openView as open,
  previewOf,
  sent,
  core as state,
} from "../../test/harness";
import { cameraFailure } from "./useCamera";

installCameraStubs();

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
  await expectAccessible();
  state.view = open({
    type: "preview",
    preview: previewOf({ purpose: "delivery" }),
  });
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
    state.view = open({ type: "cases", page: 0, cases: [], has_next: false });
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
  state.view = open({ type: "scan", received: 0, total: 0 });
  const { unmount } = render(<App />);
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

it("QR: la pantalla sin cámara es accesible y un fallo se clasifica solo por su nombre", async () => {
  removeCamera();
  state.view = open({ type: "scan", received: 0, total: 0 });
  render(<App />);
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
