import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type { CodeFrame } from "../../ipc/types";
import { modulePath } from "../../lib/qr";
import {
  expectAccessible,
  openView as open,
  sent,
  core as state,
  show,
} from "../../test/harness";
import { CodesScreen } from "./CodesScreen";

/** Matriz sintética: los bits indicados, por filas, empaquetados en base64. */
function frame(size: number, dark: number[]): CodeFrame {
  const packed = new Uint8Array(Math.ceil((size * size) / 8));
  for (const i of dark)
    packed[i >> 3] = (packed[i >> 3] ?? 0) | (0x80 >> (i & 7));
  return { size, modules: btoa(String.fromCharCode(...packed)) };
}
const first = frame(3, [0, 1, 4, 8]);
const frames = [first, frame(3, [2]), frame(3, [3, 4, 5])];

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("QR: el trazado dibuja solo los módulos oscuros, con margen claro", () => {
  // Fila 0: dos módulos seguidos; fila 1: el central; fila 2: el último.
  expect(modulePath(3, first.modules)).toBe(
    "M4 4h2v1h-2zM5 5h1v1h-1zM6 6h1v1h-1z",
  );
  expect(modulePath(3, frame(3, []).modules)).toBe("");
});

it("QR: los códigos avanzan en bucle y se pueden pasar a mano", () => {
  vi.useFakeTimers();
  const done = vi.fn();
  render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames }}
      send={done}
    />,
  );
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  // Cada código queda 300 ms en pantalla: ni uno menos.
  act(() => void vi.advanceTimersByTime(299));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  act(() => void vi.advanceTimersByTime(1));
  expect(screen.getByRole("img", { name: "Código 2 de 3" })).toBeTruthy();
  act(() => void vi.advanceTimersByTime(600));
  expect(screen.getByRole("img", { name: "Código 1 de 3" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Código siguiente" })).toBeNull();
  // Avance manual: la animación se detiene y los botones deciden.
  fireEvent.click(
    screen.getByRole("checkbox", { name: "Avance manual, sin animación" }),
  );
  act(() => void vi.advanceTimersByTime(1_500));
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
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(prefers-reduced-motion: reduce)",
  }));
  render(
    <CodesScreen
      screen={{ type: "codes", kind: "grant", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  act(() => void vi.advanceTimersByTime(3_000));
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
      screen={{
        type: "codes",
        kind: "request",
        bytes: 164,
        frames: frames.slice(0, 1),
      }}
      send={vi.fn()}
    />,
  );
  expect(screen.getByRole("img", { name: "Código 1 de 1" })).toBeTruthy();
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByText("Petición", { exact: false })).toBeTruthy();
});

it("QR: sin tramas la pantalla no falla y se puede retirar", () => {
  const done = vi.fn();
  render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 0, frames: [] }}
      send={done}
    />,
  );
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe(
    "No hay códigos que mostrar.",
  );
  expect(screen.getByRole("heading", { level: 1 }).className).toBe(
    "title-plain error",
  );
  fireEvent.click(screen.getByRole("button", { name: "Retirar los códigos" }));
  expect(done).toHaveBeenCalledOnce();
});

it("QR: la pantalla de códigos sale del núcleo y es accesible", async () => {
  await show(
    open({ type: "codes", kind: "initial", bytes: 420, frames }, "source"),
  );
  await screen.findByRole("img", { name: /^Código \d de 3$/ });
  await expectAccessible();
  fireEvent.click(screen.getByRole("button", { name: "Retirar los códigos" }));
  await waitFor(() => expect(sent("codes_done")).toHaveLength(1));
  // Al cubrir la vista, los códigos dejan de mostrarse.
  act(() => state.listeners.get("privacy-cover")?.());
  expect(screen.queryByRole("img")).toBeNull();
});

it("QR: el texto dice cuántos códigos son y cuánto contienen, con el plural que toca", () => {
  const { rerender } = render(
    <CodesScreen
      screen={{ type: "codes", kind: "grant", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  screen.getByText("Intercambio sin archivos · Ampliación");
  screen.getByText(
    "En el otro equipo, elige «Leer con la cámara» y apunta a esta pantalla. Son 3 códigos que se repiten en bucle hasta que el otro equipo los tenga todos. Contienen los mismos 420 bytes que el archivo de intercambio.",
  );
  rerender(
    <CodesScreen
      screen={{
        type: "codes",
        kind: "grant",
        bytes: 164,
        frames: frames.slice(0, 1),
      }}
      send={vi.fn()}
    />,
  );
  screen.getByText(
    "En el otro equipo, elige «Leer con la cámara» y apunta a esta pantalla. Es un único código. Contiene los mismos 164 bytes que el archivo de intercambio.",
  );
  // Una cifra larga se escribe como las demás del idioma.
  rerender(
    <CodesScreen
      screen={{ type: "codes", kind: "grant", bytes: 12_345, frames }}
      send={vi.fn()}
    />,
  );
  screen.getByText(/Contienen los mismos 12 345 bytes/);
});

it("QR: si el núcleo proyecta menos códigos, la posición sigue dentro de los que hay", () => {
  vi.useFakeTimers();
  const { rerender } = render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  act(() => void vi.advanceTimersByTime(600));
  screen.getByRole("img", { name: "Código 3 de 3" });
  rerender(
    <CodesScreen
      screen={{
        type: "codes",
        kind: "initial",
        bytes: 420,
        frames: frames.slice(0, 2),
      }}
      send={vi.fn()}
    />,
  );
  screen.getByRole("img", { name: "Código 1 de 2" });
  // Y la animación sigue dando la vuelta a los que hay ahora.
  act(() => void vi.advanceTimersByTime(300));
  screen.getByRole("img", { name: "Código 2 de 2" });
  act(() => void vi.advanceTimersByTime(300));
  screen.getByRole("img", { name: "Código 1 de 2" });
});

it("QR: el código es un cuadro blanco con sus módulos negros, del lado de la matriz más los márgenes", () => {
  vi.useFakeTimers();
  const { rerender } = render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  const image = () => screen.getByRole("img");
  const attributes = (element: Element | null) =>
    Object.fromEntries(
      Array.from(element?.attributes ?? [], ({ name, value }) => [name, value]),
    );
  // Lado 3 más cuatro módulos claros a cada lado.
  expect(image().getAttribute("viewBox")).toBe("0 0 11 11");
  expect(image().getAttribute("shape-rendering")).toBe("crispEdges");
  expect(attributes(image().querySelector("rect"))).toEqual({
    width: "11",
    height: "11",
    fill: "#ffffff",
  });
  const path = () => attributes(image().querySelector("path"));
  expect(path()).toEqual({ d: modulePath(3, first.modules), fill: "#000000" });
  // Cada código que pasa trae su propio trazado.
  act(() => void vi.advanceTimersByTime(300));
  expect(path().d).toBe("M6 4h1v1h-1z");
  // También cuando solo cambia el lado: los mismos bits son otro módulo.
  const same = frame(3, [3]);
  const wider = { size: 4, modules: same.modules };
  rerender(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames: [same] }}
      send={vi.fn()}
    />,
  );
  expect(path().d).toBe("M4 5h1v1h-1z");
  rerender(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames: [wider] }}
      send={vi.fn()}
    />,
  );
  expect(path().d).toBe("M7 4h1v1h-1z");
  expect(image().getAttribute("viewBox")).toBe("0 0 12 12");
});

it("QR: con dos códigos ya hay avance manual; con uno no queda ningún temporizador; y avisa de quién puede verlos", () => {
  vi.useFakeTimers();
  const { unmount } = render(
    <CodesScreen
      screen={{
        type: "codes",
        kind: "initial",
        bytes: 420,
        frames: frames.slice(0, 2),
      }}
      send={vi.fn()}
    />,
  );
  screen.getByRole("checkbox", { name: "Avance manual, sin animación" });
  screen.getByText(/Quien vea o grabe esta pantalla obtiene lo mismo/);
  expect(vi.getTimerCount()).toBe(1);
  unmount();
  expect(vi.getTimerCount()).toBe(0);
  render(
    <CodesScreen
      screen={{
        type: "codes",
        kind: "initial",
        bytes: 420,
        frames: frames.slice(0, 1),
      }}
      send={vi.fn()}
    />,
  );
  expect(vi.getTimerCount()).toBe(0);
});

it("QR: en un motor sin consulta de preferencias hay animación", () => {
  vi.stubGlobal("matchMedia", undefined);
  render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  expect(
    screen.getByRole<HTMLInputElement>("checkbox", {
      name: "Avance manual, sin animación",
    }).checked,
  ).toBe(false);
});

it("QR: la posición solo se anuncia al avanzar a mano; con la animación no se lee cada código que pasa", () => {
  render(
    <CodesScreen
      screen={{ type: "codes", kind: "initial", bytes: 420, frames }}
      send={vi.fn()}
    />,
  );
  const position = () => screen.getByText(/^Código \d de 3$/);
  expect(position().getAttribute("aria-live")).toBe("off");
  fireEvent.click(
    screen.getByRole("checkbox", { name: "Avance manual, sin animación" }),
  );
  expect(position().getAttribute("aria-live")).toBe("polite");
});

it("QR: la posición de un código se cuenta con los millares del idioma", () => {
  render(
    <CodesScreen
      screen={{
        type: "codes",
        kind: "initial",
        bytes: 420,
        frames: Array.from({ length: 1_200 }, () => first),
      }}
      send={vi.fn()}
    />,
  );
  screen.getByRole("img", { name: "Código 1 de 1 200" });
  // También la del código que se enseña: del primero se retrocede al último.
  fireEvent.click(
    screen.getByRole("checkbox", { name: "Avance manual, sin animación" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Código anterior" }));
  screen.getByRole("img", { name: "Código 1 200 de 1 200" });
});
