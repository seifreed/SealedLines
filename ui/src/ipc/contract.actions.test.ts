// Contrato de tipos con el núcleo, lado de las acciones: cada una es el JSON
// exacto que lee la prueba dorada `crates/desktop/tests/ipc_golden.rs` y un
// valor que debe cumplir `Action`.
import { golden, literals } from "../test/golden";
import type { Action } from "./types";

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

// Si `types.ts` gana una acción sin instantánea, esto no compila.
type Uncovered<All, Seen> = [Exclude<All, Seen>] extends [never] ? true : never;
const everyAction: Uncovered<
  Action["type"],
  (typeof ACTIONS)[number][1]["type"]
> = true;

it("contrato: cada acción que envía la interfaz es el JSON que lee el núcleo", () => {
  expect(everyAction).toBe(true);
  const declared = /const ACTIONS: \[\(&str, Check\); (\d+)\]/.exec(golden);
  expect(Number(declared?.[1])).toBe(ACTIONS.length);
  for (const [json, action] of ACTIONS) {
    expect(literals).toContain(json);
    expect(JSON.stringify(action)).toBe(json);
  }
});
