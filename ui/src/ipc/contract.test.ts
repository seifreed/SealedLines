// Contrato de tipos con el núcleo, lado de lo que la interfaz recibe. Cada
// proyección de muestra es un valor que debe cumplir `types.ts` (lo comprueba
// el compilador) y, campo a campo, la entrada de su nombre en la dorada
// compartida `crates/desktop/tests/golden/views.json`, que la prueba
// `crates/desktop/tests/ipc_golden_views.rs` afirma que el núcleo escribe. Lo
// mismo cada conjunto cerrado con `golden/sets.json`. Las acciones están en
// `contract.actions.test.ts` y los mensajes en `contract.text.test.ts`.
import { golden } from "../test/golden";
import type { CoreEvent } from "./events";
import type { UiErrorKind } from "./report";
import type {
  Comparison,
  DateOrder,
  DemoPhase,
  Exposure,
  ImportProfile,
  ImportReason,
  Limits,
  Line,
  Mode,
  OperationKind,
  PreviewPurpose,
  PreviousStatus,
  RequestState,
  Screen,
  WipeScope,
  WireView,
} from "./types";

const lines = (): Line[] => [
  { kind: "private", position: 1 },
  {
    kind: "revealed",
    position: 2,
    alias: [{ text: "A" }],
    text: [{ text: "Texto " }, { code: "U+202E" }, { text: "sintético" }],
  },
];
const exposure: Exposure = {
  total: 2,
  shared: 1,
  private: 1,
  private_hundredths: 5000,
};
const limits: Limits = {
  phrase_min_chars: 15,
  phrase_max_bytes: 512,
  label_max_chars: 64,
  import_max_bytes: 10485760,
  import_max_records: 50000,
  scan_max_pixels: 1000000,
};
/** La envoltura de un almacén abierto en modo fuente, sin fallo. */
const view = <S extends Screen>(screen: S) => ({
  mode: "source" as const,
  locked: false,
  screen,
  notice: { key: "vault_open" as const },
  error: null,
  error_code: null,
  help: null,
  limits,
});

const VIEWS = {
  home_refused: {
    mode: null,
    locked: true,
    screen: { type: "home" },
    notice: null,
    error: { key: "import_header" },
    error_code: "CODIGO",
    help: { topic: "import", reason: "header" },
    limits,
  },
  unlock_viewer: { ...view({ type: "unlock", exists: true }), mode: "viewer" },
  cases: view({
    type: "cases",
    page: 1,
    cases: [{ id: "id", label: "rótulo", short_id: "id" }],
    has_next: true,
    can_import: true,
  }),
  range: view({ type: "range", lines: lines(), warnings: ["edited"] }),
  draft: view({ type: "draft", lines: lines() }),
  codes: view({
    type: "codes",
    kind: "initial",
    bytes: 10,
    frames: [{ size: 2, modules: "gA==" }],
  }),
  scan: view({ type: "scan", received: 1, total: 4 }),
  import: view({
    type: "import",
    page: 0,
    query: "busca",
    total: 1,
    profile: "android",
    date_order: "day_month",
    date_by_person: false,
    date_question: [3, 4],
    rows: [
      {
        record: 1,
        header: [{ text: "cabe" }, { code: "U+202E" }, { text: "cera" }],
        label: [{ text: "A" }, { code: "U+200B" }],
        text: [{ text: "te" }, { code: "U+200B" }, { text: "xto" }],
        barrier: true,
        warnings: ["invisible"],
        truncated: false,
        lines: [1, 2],
      },
    ],
    has_next: true,
    bounds: { first: 1, last: 1 },
  }),
  import_telegram: view({
    type: "import",
    page: 0,
    query: "",
    total: 1,
    profile: "telegram",
    date_order: null,
    date_by_person: true,
    date_question: null,
    rows: [
      {
        record: 1,
        header: [],
        label: null,
        text: [{ text: "texto" }],
        barrier: false,
        warnings: [],
        truncated: true,
        lines: null,
      },
    ],
    has_next: false,
    bounds: null,
  }),
  case: view({
    type: "case",
    case: {
      receipt_id: "recibo",
      label: null,
      lines: lines(),
      authorized: [2],
      comparison: "pendiente",
      requests: [
        {
          position: 3,
          state: "pendiente",
          cancellable: true,
          reactivable: false,
        },
      ],
      operations: [
        { name: "op", kind: "grant", written: true, retryable: true },
      ],
      new_positions: [2],
      can_exchange: true,
      can_share_again: false,
      requestable: [1],
      previous: [{ position: 2, status: "eligible", request: 1 }],
      recipient: [{ kind: "private", position: 1 }],
    },
  }),
  preview: view({
    type: "preview",
    preview: {
      exposure,
      id: "vista",
      purpose: "initial",
      output: "initial",
      receipt_id: "recibo",
      label: "rótulo",
      lines: lines(),
      cumulative: [],
      authorized: [2],
      positions: [2],
      all_visible: false,
      previously_denied: true,
    },
  }),
  demo: view({
    type: "demo",
    lines: lines(),
    receipt_id: "recibo",
    files: ["a.slines"],
    exposure,
    authorized: [3],
    proposed: [2],
    phase: "granted",
    script: { delivered: 3, requested: 2, withheld: [1] },
  }),
} satisfies Record<string, WireView>;

// Si `types.ts` gana una pantalla sin muestra, `VIEWS` deja de caber en este
// tipo y la prueba no compila: lo comprueba `tsc`, no una aserción en ejecución.
type WithEveryScreen<Views> = [
  Exclude<Screen["type"], (typeof VIEWS)[keyof typeof VIEWS]["screen"]["type"]>,
] extends [never]
  ? Views
  : never;

it("contrato: cada proyección que escribe el núcleo es un `View` válido, campo a campo", () => {
  const views: WithEveryScreen<typeof VIEWS> = VIEWS;
  expect(views).toEqual(golden.views);
});

/** Todos los valores de un conjunto cerrado, sin que falte ninguno. */
const closed = <T extends string>() => {
  return <const V extends readonly T[]>(
    values: V & ([Exclude<T, V[number]>] extends [never] ? V : never),
  ): readonly T[] => values;
};
const SETS = {
  comparison: closed<Comparison>()(["pendiente", "cotejado", "discrepancia"]),
  request_state: closed<RequestState>()([
    "satisfecha",
    "pendiente",
    "cancelada",
  ]),
  preview_purpose: closed<PreviewPurpose>()([
    "initial",
    "grant",
    "delivery",
    "retry",
  ]),
  operation_kind: closed<OperationKind>()(["initial", "request", "grant"]),
  previous_status: closed<PreviousStatus>()(["eligible", "start", "visible"]),
  import_profile: closed<ImportProfile>()(["android", "ios", "telegram"]),
  date_order: closed<DateOrder>()(["day_month", "month_day", "year_first"]),
  import_reason: closed<ImportReason>()([
    "input",
    "encoding",
    "header",
    "json",
    "size",
    "count",
  ]),
  // Lo que la interfaz envía: modo, alcance del pánico y clase de un fallo.
  mode: closed<Mode>()(["source", "viewer"]),
  wipe_scope: closed<WipeScope>()(["current", "all"]),
  ui_error_kind: closed<UiErrorKind>()([
    "render",
    "unhandled_error",
    "unhandled_rejection",
    "ipc_rejected",
  ]),
  // Los avisos que el adaptador emite y las etapas del ejemplo ficticio.
  core_event: closed<CoreEvent>()([
    "privacy-lock",
    "privacy-cover",
    "privacy-focus",
    "vault-status",
  ]),
  demo_phase: closed<DemoPhase>()(["delivered", "requested", "granted"]),
};

it("contrato: cada conjunto cerrado tiene los valores que define el núcleo, en su orden", () => {
  // Un valor de más o de menos en `types.ts` no compila; otra grafía u otro
  // conjunto no es la dorada.
  expect(SETS).toEqual(golden.sets);
});
