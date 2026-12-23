// Contrato de tipos con el núcleo. Cada instantánea es el JSON exacto de la
// prueba dorada `crates/desktop/tests/ipc_golden.rs`, que se lee tal cual, y
// un valor que debe cumplir `types.ts`: el compilador comprueba el tipo y la
// prueba, que ambos son el mismo JSON, campo a campo y en el mismo orden. Las
// acciones están en `contract.actions.test.ts`.
import { golden, literals } from "../test/golden";
import type {
  Comparison,
  DateOrder,
  ImportProfile,
  ImportReason,
  Line,
  OperationKind,
  PreviewPurpose,
  PreviousStatus,
  RequestState,
  Screen,
  View,
} from "./types";

/** Lo que hace `format!` de Rust con unos trozos ya presentes en la dorada. */
function format(pieces: string[], args: Record<string, string> = {}): string {
  let next = 0;
  for (const piece of pieces) expect(literals).toContain(piece);
  return pieces
    .join("")
    .replace(/\{\{|\}\}|\{(\w*)\}/g, (token, name: string | undefined) => {
      if (token === "{{") return "{";
      if (token === "}}") return "}";
      return args[name === "" ? String(next++) : (name ?? "")] ?? token;
    });
}

/** Trozos que la dorada une sin `format!`: se comprueban y se pegan tal cual. */
function raw(...pieces: string[]): string {
  for (const piece of pieces) expect(literals).toContain(piece);
  return pieces.join("");
}

const LINES = `[{"kind":"private","position":1},{"kind":"revealed","position":2,"alias":"A","text":"Texto sintético"}]`;
const EXPOSURE = `{"total":2,"shared":1,"private":1,"private_percent":"50,00"}`;
const LIMITS = `{"phrase_min_chars":15,"phrase_max_bytes":512,"label_max_chars":64}`;
const FRAME = `{{"mode":"source","locked":false,"screen":{screen},"message":"mensaje","error":null,"error_code":null,"help":null,"limits":{${LIMITS}}}}`;
const framed = (screen: string) => format([FRAME], { screen });

const lines = [
  { kind: "private", position: 1 },
  { kind: "revealed", position: 2, alias: "A", text: "Texto sintético" },
] as const satisfies readonly Line[];
const exposure = {
  total: 2,
  shared: 1,
  private: 1,
  private_percent: "50,00",
} as const;
const limits = {
  phrase_min_chars: 15,
  phrase_max_bytes: 512,
  label_max_chars: 64,
} as const;
const view = <S extends Screen>(screen: S) =>
  ({
    mode: "source",
    locked: false,
    screen,
    message: "mensaje",
    error: null,
    error_code: null,
    help: null,
    limits,
  }) as const;

const VIEWS = [
  [
    `{"mode":null,"locked":true,"screen":{"type":"home"},"message":"","error":"fallo","error_code":"CODIGO","help":{"topic":"import","reason":"header"},"limits":${LIMITS}}`,
    {
      mode: null,
      locked: true,
      screen: { type: "home" },
      message: "",
      error: "fallo",
      error_code: "CODIGO",
      help: { topic: "import", reason: "header" },
      limits,
    },
  ],
  [
    `{"mode":"viewer","locked":false,"screen":{"type":"unlock","exists":true},"message":"mensaje","error":null,"error_code":null,"help":null,"limits":${LIMITS}}`,
    { ...view({ type: "unlock", exists: true }), mode: "viewer" },
  ],
  [
    framed(
      raw(
        `{"type":"cases","page":1,"cases":[{"id":"id","label":"rótulo"}],"has_next":true}`,
      ),
    ),
    view({
      type: "cases",
      page: 1,
      cases: [{ id: "id", label: "rótulo" }],
      has_next: true,
    }),
  ],
  [
    framed(
      format([`{{"type":"range","lines":{LINES},"warnings":["aviso"]}}`], {
        LINES,
      }),
    ),
    view({ type: "range", lines: [...lines], warnings: ["aviso"] }),
  ],
  [
    framed(format([`{{"type":"draft","lines":{LINES}}}`], { LINES })),
    view({ type: "draft", lines: [...lines] }),
  ],
  [
    framed(
      raw(
        `{"type":"codes","kind":"initial","bytes":10,"frames":[{"size":2,"modules":"gA=="}]}`,
      ),
    ),
    view({
      type: "codes",
      kind: "initial",
      bytes: 10,
      frames: [{ size: 2, modules: "gA==" }],
    }),
  ],
  [
    framed(raw(`{"type":"scan","received":1,"total":4}`)),
    view({ type: "scan", received: 1, total: 4 }),
  ],
  [
    framed(
      raw(
        `{"type":"import","page":0,"total":1,"profile":"android","date_order":"day_month",`,
        `"date_by_person":false,"date_question":[3,4],"rows":[{"record":1,"first_line":1,`,
        `"last_line":2,"header":"cabecera","label":"A","text":"texto","barrier":true,`,
        `"warnings":["aviso"],"truncated":false,"lines":[1,2],"invisible":true}],`,
        `"has_next":true}`,
      ),
    ),
    view({
      type: "import",
      page: 0,
      total: 1,
      profile: "android",
      date_order: "day_month",
      date_by_person: false,
      date_question: [3, 4],
      rows: [
        {
          record: 1,
          first_line: 1,
          last_line: 2,
          header: "cabecera",
          label: "A",
          text: "texto",
          barrier: true,
          warnings: ["aviso"],
          truncated: false,
          lines: [1, 2],
          invisible: true,
        },
      ],
      has_next: true,
    }),
  ],
  [
    framed(
      raw(
        `{"type":"import","page":0,"total":1,"profile":"telegram","date_order":null,`,
        `"date_by_person":true,"date_question":null,"rows":[{"record":1,"first_line":1,`,
        `"last_line":1,"header":"","label":null,"text":"texto","barrier":false,`,
        `"warnings":[],"truncated":true,"lines":null,"invisible":false}],`,
        `"has_next":false}`,
      ),
    ),
    view({
      type: "import",
      page: 0,
      total: 1,
      profile: "telegram",
      date_order: null,
      date_by_person: true,
      date_question: null,
      rows: [
        {
          record: 1,
          first_line: 1,
          last_line: 1,
          header: "",
          label: null,
          text: "texto",
          barrier: false,
          warnings: [],
          truncated: true,
          lines: null,
          invisible: false,
        },
      ],
      has_next: false,
    }),
  ],
  [
    framed(
      format(
        [
          `{{"type":"case","case":{{"receipt_id":"recibo","label":null,"lines":{},`,
          `"authorized":[2],"comparison":"pendiente","requests":[[3,"pendiente"]],`,
          `"operations":[["op",true]],"new_positions":[2],"can_exchange":true,`,
          `"requestable":[1],"previous":[{{"position":2,"status":"eligible","request":1}}],`,
          `"cancellable":[3],"reactivable":[4],"operation_kinds":{{"op":"grant"}}}}}}`,
        ],
        { 0: LINES },
      ),
    ),
    view({
      type: "case",
      case: {
        receipt_id: "recibo",
        label: null,
        lines: [...lines],
        authorized: [2],
        comparison: "pendiente",
        requests: [[3, "pendiente"]],
        operations: [["op", true]],
        new_positions: [2],
        can_exchange: true,
        requestable: [1],
        previous: [{ position: 2, status: "eligible", request: 1 }],
        cancellable: [3],
        reactivable: [4],
        operation_kinds: { op: "grant" },
      },
    }),
  ],
  [
    framed(
      format(
        [
          `{{"type":"preview","preview":{{"exposure":{},"id":"vista","purpose":"initial",`,
          `"receipt_id":"recibo","label":"rótulo","lines":{},"cumulative":[],`,
          `"positions":[2],"all_visible":false,"previously_denied":true}}}}`,
        ],
        { 0: EXPOSURE, 1: LINES },
      ),
    ),
    view({
      type: "preview",
      preview: {
        exposure,
        id: "vista",
        purpose: "initial",
        receipt_id: "recibo",
        label: "rótulo",
        lines: [...lines],
        cumulative: [],
        positions: [2],
        all_visible: false,
        previously_denied: true,
      },
    }),
  ],
  [
    framed(
      format(
        [
          `{{"type":"demo","stage":2,"lines":{},"receipt_id":"recibo",`,
          `"files":["a.slines"],"exposure":{},"authorized":[3],"proposed":[2]}}`,
        ],
        { 0: LINES, 1: EXPOSURE },
      ),
    ),
    view({
      type: "demo",
      stage: 2,
      lines: [...lines],
      receipt_id: "recibo",
      files: ["a.slines"],
      exposure,
      authorized: [3],
      proposed: [2],
    }),
  ],
] as const satisfies readonly (readonly [string, View])[];

// Si `types.ts` gana una pantalla sin instantánea, esto no compila.
type Uncovered<All, Seen> = [Exclude<All, Seen>] extends [never] ? true : never;
const everyScreen: Uncovered<
  Screen["type"],
  (typeof VIEWS)[number][1]["screen"]["type"]
> = true;

it("contrato: cada proyección de la prueba dorada es un `View` válido, campo a campo", () => {
  expect(everyScreen).toBe(true);
  for (const [json, value] of VIEWS) {
    expect(JSON.stringify(value)).toBe(json);
    expect(JSON.parse(json)).toEqual(value);
  }
  // Las dos envolturas completas están en la dorada tal cual.
  expect(literals).toContain(VIEWS[0][0]);
  expect(literals).toContain(VIEWS[1][0]);
  expect(golden).toContain(`const LINES: &str = r#"${LINES}"#;`);
  expect(golden).toContain(`const EXPOSURE: &str = r#"${EXPOSURE}"#;`);
});

/** Todos los valores de un conjunto cerrado, sin que falte ninguno. */
const closed = <T extends string>() => {
  return <const V extends readonly T[]>(
    values: V & ([Exclude<T, V[number]>] extends [never] ? V : never),
  ): readonly T[] => values;
};
const CLOSED_SETS = [
  closed<Comparison>()(["pendiente", "cotejado", "discrepancia"]),
  closed<RequestState>()(["satisfecha", "pendiente", "cancelada"]),
  closed<PreviewPurpose>()(["initial", "grant", "delivery", "retry"]),
  closed<OperationKind>()(["initial", "request", "grant"]),
  closed<PreviousStatus>()(["eligible", "start", "visible"]),
  closed<ImportProfile>()(["android", "ios", "telegram"]),
  closed<DateOrder>()(["day_month", "month_day", "year_first"]),
  closed<ImportReason>()([
    "input",
    "encoding",
    "header",
    "json",
    "size",
    "count",
  ]),
];

it("contrato: cada conjunto cerrado tiene los mismos valores que emite el núcleo", () => {
  // Un valor de más o de menos en `types.ts` no compila; otra grafía no
  // está en la dorada.
  for (const values of CLOSED_SETS)
    expect(literals).toContain(JSON.stringify(values));
});
