// Contrato de tipos con el núcleo. Cada instantánea es el JSON exacto de la
// prueba dorada `crates/protocol/tests/ipc_golden.rs`, que se lee tal cual, y
// un valor que debe cumplir `types.ts`: el compilador comprueba el tipo y la
// prueba, que ambos son el mismo JSON, campo a campo y en el mismo orden.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Action, Line, Screen, View } from "./types";

const golden = readFileSync(
  join(import.meta.dirname, "../../../crates/protocol/tests/ipc_golden.rs"),
  "utf8",
);
/** Todas las cadenas literales `r#"…"#` de la prueba dorada. */
const literals = new Set(
  Array.from(golden.matchAll(/r#"(.*?)"#/gs), (match) => match[1] ?? ""),
);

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
const FRAME = `{{"mode":"source","locked":false,"screen":{screen},"message":"mensaje","error":null,"error_code":null}}`;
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
const view = <S extends Screen>(screen: S) =>
  ({
    mode: "source",
    locked: false,
    screen,
    message: "mensaje",
    error: null,
    error_code: null,
  }) as const;

/**
 * La dorada usa «abcd» como cotejo, un valor que el núcleo nunca emite: su
 * tipo es un texto libre y el de la interfaz, un conjunto cerrado. Aquí se
 * sustituye por un valor real; el resto de la instantánea no se toca.
 */
const UNREAL_COMPARISON = `"comparison":"abcd"`;
const REAL_COMPARISON = `"comparison":"pendiente"`;

const VIEWS = [
  [
    `{"mode":null,"locked":true,"screen":{"type":"home"},"message":"","error":"fallo","error_code":"CODIGO"}`,
    {
      mode: null,
      locked: true,
      screen: { type: "home" },
      message: "",
      error: "fallo",
      error_code: "CODIGO",
    },
  ],
  [
    `{"mode":"viewer","locked":false,"screen":{"type":"unlock","exists":true},"message":"mensaje","error":null,"error_code":null}`,
    { ...view({ type: "unlock", exists: true }), mode: "viewer" },
  ],
  [
    framed(
      raw(`{"type":"cases","page":1,"cases":[{"id":"id","label":"rótulo"}]}`),
    ),
    view({ type: "cases", page: 1, cases: [{ id: "id", label: "rótulo" }] }),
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
        `"warnings":["aviso"],"truncated":false}]}`,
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
        },
      ],
    }),
  ],
  [
    framed(
      raw(
        `{"type":"import","page":0,"total":0,"profile":"telegram","date_order":null,`,
        `"date_by_person":true,"date_question":null,"rows":[]}`,
      ),
    ),
    view({
      type: "import",
      page: 0,
      total: 0,
      profile: "telegram",
      date_order: null,
      date_by_person: true,
      date_question: null,
      rows: [],
    }),
  ],
  [
    framed(
      format(
        [
          `{{"type":"case","case":{{"receipt_id":"recibo","label":null,"lines":{},`,
          `"authorized":[2],"comparison":"abcd","requests":[[3,"pendiente"]],`,
          `"operations":[["op",true]],"new_positions":[2]}}}}`,
        ],
        { 0: LINES },
      ),
    ).replace(UNREAL_COMPARISON, REAL_COMPARISON),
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
          `"files":["a.slines"],"exposure":{}}}`,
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
    }),
  ],
] as const satisfies readonly (readonly [string, View])[];

const ACTIONS = [
  [`{"type":"status"}`, { type: "status" }],
  [`{"type":"interact"}`, { type: "interact" }],
  [`{"type":"home"}`, { type: "home" }],
  [`{"type":"lock"}`, { type: "lock" }],
  [
    `{"type":"select_mode","mode":"viewer"}`,
    { type: "select_mode", mode: "viewer" },
  ],
  [
    `{"type":"unlock","phrase":"frase","confirmation":"otra"}`,
    { type: "unlock", phrase: "frase", confirmation: "otra" },
  ],
  [`{"type":"list","page":3}`, { type: "list", page: 3 }],
  [`{"type":"open_case","id":"caso"}`, { type: "open_case", id: "caso" }],
  [`{"type":"import"}`, { type: "import" }],
  [
    `{"type":"review_page","page":2,"query":"busca"}`,
    { type: "review_page", page: 2, query: "busca" },
  ],
  [`{"type":"mark_barrier","record":7}`, { type: "mark_barrier", record: 7 }],
  [
    `{"type":"set_date_order","day_first":true}`,
    { type: "set_date_order", day_first: true },
  ],
  [
    `{"type":"prepare_range","start":4,"end":9}`,
    { type: "prepare_range", start: 4, end: 9 },
  ],
  [
    `{"type":"accept_range","boundaries":true,"participants":false,"warnings":true}`,
    {
      type: "accept_range",
      boundaries: true,
      participants: false,
      warnings: true,
    },
  ],
  [
    `{"type":"preview_initial","label":"rótulo","slots":[1,5]}`,
    { type: "preview_initial", label: "rótulo", slots: [1, 5] },
  ],
  [
    `{"type":"commit","preview_id":"vista","confirm_all":true,"codes":true}`,
    { type: "commit", preview_id: "vista", confirm_all: true, codes: true },
  ],
  [`{"type":"choose_exchange"}`, { type: "choose_exchange" }],
  [`{"type":"codes_done"}`, { type: "codes_done" }],
  [`{"type":"scan_start"}`, { type: "scan_start" }],
  [
    `{"type":"scan_frame","width":64,"height":48,"luma":"AAEC"}`,
    { type: "scan_frame", width: 64, height: 48, luma: "AAEC" },
  ],
  [`{"type":"scan_cancel"}`, { type: "scan_cancel" }],
  [
    `{"type":"accept_delivery","preview_id":"vista"}`,
    { type: "accept_delivery", preview_id: "vista" },
  ],
  [
    `{"type":"decide","preview_id":"vista","approve":true,"confirm_all":false,"codes":true}`,
    {
      type: "decide",
      preview_id: "vista",
      approve: true,
      confirm_all: false,
      codes: true,
    },
  ],
  [
    `{"type":"request","position":12,"codes":true}`,
    { type: "request", position: 12, codes: true },
  ],
  [`{"type":"compare","id":"abc"}`, { type: "compare", id: "abc" }],
  [
    `{"type":"cancel_request","position":3}`,
    { type: "cancel_request", position: 3 },
  ],
  [
    `{"type":"reactivate_request","position":4}`,
    { type: "reactivate_request", position: 4 },
  ],
  [`{"type":"retry","operation":"op"}`, { type: "retry", operation: "op" }],
  [`{"type":"delete","confirmed":true}`, { type: "delete", confirmed: true }],
  [`{"type":"share_again"}`, { type: "share_again" }],
  [`{"type":"discard"}`, { type: "discard" }],
  [`{"type":"demo"}`, { type: "demo" }],
  [
    `{"type":"demo_step","approve":false}`,
    { type: "demo_step", approve: false },
  ],
  [
    `{"type":"demo_check","different_receipt":true}`,
    { type: "demo_check", different_receipt: true },
  ],
  [`{"type":"demo_recipient"}`, { type: "demo_recipient" }],
  [
    `{"type":"panic","scope":"current","confirmed":true}`,
    { type: "panic", scope: "current", confirmed: true },
  ],
  [
    `{"type":"set_duress","current":"a","phrase":"b","confirmation":"c"}`,
    { type: "set_duress", current: "a", phrase: "b", confirmation: "c" },
  ],
  [`{"type":"clear_duress"}`, { type: "clear_duress" }],
] as const satisfies readonly (readonly [string, Action])[];

// Si `types.ts` gana una pantalla o una acción sin instantánea, esto no compila.
type Uncovered<All, Seen> = [Exclude<All, Seen>] extends [never] ? true : never;
const everyScreen: Uncovered<
  Screen["type"],
  (typeof VIEWS)[number][1]["screen"]["type"]
> = true;
const everyAction: Uncovered<
  Action["type"],
  (typeof ACTIONS)[number][1]["type"]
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

it("contrato: la dorada sigue usando un cotejo que el núcleo no emite", () => {
  // Cuando la dorada use un valor real, esta sustitución sobra y debe retirarse.
  expect(golden).toContain(UNREAL_COMPARISON);
});

it("contrato: cada acción que envía la interfaz es el JSON que lee el núcleo", () => {
  expect(everyAction).toBe(true);
  const declared = /const ACTIONS: \[\(&str, Check\); (\d+)\]/.exec(golden);
  expect(Number(declared?.[1])).toBe(ACTIONS.length);
  for (const [json, action] of ACTIONS) {
    expect(literals).toContain(json);
    expect(JSON.stringify(action)).toBe(json);
  }
});
