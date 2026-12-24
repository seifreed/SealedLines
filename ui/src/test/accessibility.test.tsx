// Todas las pantallas pasan la comprobación automática de accesibilidad del
// documento completo, sin excepciones: un `h1`, niveles consecutivos, idioma,
// título y todo el contenido dentro de un punto de referencia.
import { render, screen, within } from "@testing-library/react";
import { ErrorBoundary } from "../components/ErrorBoundary";
import type { DemoPhase } from "../ipc/types";
import { fakeCamera, installCameraStubs } from "./camera";
import {
  casesOf,
  caseOf,
  demoOf,
  emit,
  expectAccessible,
  exposureOf,
  hidden,
  importOf,
  openView,
  previewOf,
  revealed,
  rowOf,
  show,
  viewOf,
  type Screen,
  type ScreenOf,
  type View,
} from "./harness";

installCameraStubs();

const lines = [hidden(1), revealed(2, "A", "Texto ficticio"), hidden(3)];
const exposure = exposureOf({
  total: 3,
  shared: 1,
  private: 2,
  private_hundredths: 6667,
});
const demo = (phase: DemoPhase): ScreenOf<"demo"> =>
  demoOf(phase, {
    lines,
    files: ["ARCHIVO_FICTICIO"],
    exposure,
    authorized: [2],
    proposed: [1],
  });

/** Una proyección por pantalla; una pantalla nueva sin la suya no compila. */
const SCREENS: Record<Screen["type"], View[]> = {
  home: [viewOf()],
  unlock: [
    viewOf({ mode: "source", screen: { type: "unlock", exists: false } }),
    viewOf({ mode: "viewer", screen: { type: "unlock", exists: true } }),
  ],
  cases: [
    openView(
      casesOf({
        cases: [{ id: "id", label: "Expediente ficticio", short_id: "id" }],
        has_next: true,
      }),
      "source",
    ),
  ],
  import: [
    openView(
      importOf({
        date_order: null,
        date_question: [3, 4],
        rows: [
          rowOf({
            header: [{ code: "U+200E" }, { text: "3/4/26, 9:15 - " }],
            label: [{ text: "Ir" }, { code: "U+202E" }, { text: "is" }],
            text: [{ text: "Texto" }, { code: "U+200B" }],
            truncated: true,
            warnings: ["edited"],
          }),
        ],
      }),
      "source",
    ),
    {
      ...openView(casesOf()),
      mode: "source",
      error: { key: "import_header" },
      help: { topic: "import", reason: "header" },
    },
  ],
  range: [openView({ type: "range", lines, warnings: ["edited"] }, "source")],
  draft: [openView({ type: "draft", lines }, "source")],
  case: [
    openView({
      type: "case",
      case: caseOf({
        lines,
        requests: [
          {
            position: 1,
            state: "pendiente",
            cancellable: true,
            reactivable: false,
          },
        ],
        previous: [{ position: 2, status: "eligible", request: 1 }],
        operations: [
          { name: "op", kind: "request", written: false, retryable: true },
        ],
      }),
    }),
    openView(
      {
        type: "case",
        case: caseOf({
          lines,
          label: "Redacción A",
          comparison: null,
          authorized: [2],
          operations: [
            {
              name: "inicial",
              kind: "initial",
              written: true,
              retryable: true,
            },
          ],
        }),
      },
      "source",
    ),
  ],
  preview: [
    openView(
      {
        type: "preview",
        preview: previewOf({
          purpose: "grant",
          exposure,
          lines,
          cumulative: lines,
          all_visible: true,
          previously_denied: true,
        }),
      },
      "source",
    ),
    openView({ type: "preview", preview: previewOf({ purpose: "delivery" }) }),
  ],
  codes: [
    openView(
      {
        type: "codes",
        kind: "request",
        bytes: 10,
        frames: [
          { size: 2, modules: "gA==" },
          { size: 2, modules: "gA==" },
        ],
      },
      "viewer",
    ),
    openView(
      { type: "codes", kind: "initial", bytes: 0, frames: [] },
      "source",
    ),
  ],
  scan: [openView({ type: "scan", received: 1, total: 4 })],
  demo: [
    viewOf({ screen: demo("delivered") }),
    viewOf({ screen: demo("requested") }),
    viewOf({ screen: demo("granted") }),
  ],
};

const ALL = Object.values(SCREENS)
  .flat()
  .map((view, index): [string, View] => [
    `${view.screen.type} · ${index}`,
    view,
  ]);

it.each(ALL)(
  "accesibilidad: la pantalla «%s» pasa sin excepciones",
  async (_, view) => {
    fakeCamera();
    await show(view);
    await expectAccessible();
    // El título único es el que recibe el foco al llegar a la pantalla.
    expect(screen.getByRole("heading", { level: 1 }).tabIndex).toBe(-1);
  },
);

it("accesibilidad: la vista cubierta y un diálogo abierto también pasan", async () => {
  const { user } = await show(SCREENS.cases[0]);
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  screen.getByRole("dialog", { name: "Frase de coacción" });
  await expectAccessible();
  emit("privacy-cover");
  await screen.findByRole("heading", { name: "Vista cubierta" });
  await expectAccessible();
});

it("accesibilidad: el aviso de fallo de la interfaz también pasa", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const Broken = (): never => {
    throw new Error("Fallo ficticio");
  };
  render(
    <ErrorBoundary onError={() => undefined}>
      <Broken />
    </ErrorBoundary>,
  );
  await expectAccessible();
  vi.restoreAllMocks();
});

/** El texto que describe a un control: el de los elementos que cita. */
const describedBy = (control: Element) =>
  (control.getAttribute("aria-describedby") ?? "")
    .split(" ")
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ")
    .trim();

it.each<[string, View]>([
  [
    "los registros de un archivo",
    openView(
      importOf({ total: 2, rows: [rowOf(), rowOf({ record: 2 })] }),
      "source",
    ),
  ],
  [
    "los huecos, los anteriores, las peticiones y las salidas de un expediente",
    openView({
      type: "case",
      case: caseOf({
        lines: [
          hidden(1),
          revealed(2, "A", "Texto ficticio"),
          hidden(3),
          revealed(4, "A", "Texto ficticio"),
        ],
        requestable: [1, 3],
        previous: [
          { position: 2, status: "eligible", request: 1 },
          { position: 4, status: "eligible", request: 3 },
        ],
        requests: [1, 3, 5, 7].map((position) => ({
          position,
          state: position % 4 === 1 ? "pendiente" : "cancelada",
          cancellable: position % 4 === 1,
          reactivable: position % 4 === 3,
        })),
        operations: [
          {
            name: "salida uno",
            kind: "request",
            written: false,
            retryable: false,
          },
          {
            name: "salida dos",
            kind: "grant",
            written: false,
            retryable: false,
          },
        ],
      }),
    }),
  ],
])(
  "accesibilidad: en %s, los botones que se repiten por fila dicen de qué fila son",
  async (_, view) => {
    await show(view);
    const buttons = within(screen.getByRole("main")).getAllByRole("button");
    const named = (name: string | null) =>
      buttons.filter((button) => button.textContent === name);
    const repeated = buttons.filter(
      (button) => named(button.textContent).length > 1,
    );
    expect(repeated.length).toBeGreaterThan(1);
    const said = repeated.map(
      (button) => `${button.textContent} · ${describedBy(button)}`,
    );
    expect(repeated.map(describedBy)).not.toContain("");
    expect(new Set(said).size).toBe(said.length);
    await expectAccessible();
  },
);
