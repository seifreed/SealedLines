// Contrato de tipos con el núcleo, lado de las acciones: cada acción que el
// tipo `Action` permite enviar es, campo a campo, la entrada de su nombre en
// la dorada compartida `crates/desktop/tests/golden/actions.json`, que la
// prueba `crates/desktop/tests/ipc_golden.rs` afirma que el núcleo lee.
import { golden } from "../test/golden";
import type { Action } from "./types";

/**
 * Una muestra por acción. El tipo exige una entrada por cada `type` de
 * `Action`, ninguna de más, y que cada una sea una acción válida de ese tipo.
 */
const ACTIONS = {
  status: { type: "status" },
  interact: { type: "interact" },
  home: { type: "home" },
  lock: { type: "lock" },
  select_mode: { type: "select_mode", mode: "viewer" },
  unlock: { type: "unlock", phrase: "frase", confirmation: "otra" },
  list: { type: "list", page: 3 },
  open_case: { type: "open_case", id: "caso" },
  import: { type: "import", filter: "Conversación" },
  review_page: { type: "review_page", page: 2, query: "busca" },
  mark_barrier: { type: "mark_barrier", record: 7 },
  set_date_order: { type: "set_date_order", day_first: true },
  prepare_range: { type: "prepare_range", start: 4, end: 9 },
  accept_range: {
    type: "accept_range",
    boundaries: true,
    participants: false,
    warnings: true,
  },
  preview_initial: { type: "preview_initial", label: "rótulo", slots: [1, 5] },
  commit: {
    type: "commit",
    preview_id: "vista",
    confirm_all: true,
    codes: true,
    file: "entrega",
  },
  choose_exchange: { type: "choose_exchange", filter: "Archivo" },
  codes_done: { type: "codes_done" },
  scan_start: { type: "scan_start" },
  scan_frame: { type: "scan_frame", width: 64, height: 48, luma: "AAEC" },
  scan_cancel: { type: "scan_cancel" },
  accept_delivery: { type: "accept_delivery", preview_id: "vista" },
  decide: {
    type: "decide",
    preview_id: "vista",
    approve: true,
    confirm_all: false,
    codes: true,
    file: "ampliacion",
  },
  request: { type: "request", position: 12, codes: true, file: "solicitud" },
  compare: { type: "compare", id: "abc" },
  cancel_request: { type: "cancel_request", position: 3 },
  reactivate_request: { type: "reactivate_request", position: 4 },
  retry: { type: "retry", operation: "op" },
  delete: { type: "delete", confirmed: true },
  share_again: { type: "share_again" },
  discard: { type: "discard" },
  cancel_preview: { type: "cancel_preview" },
  demo: {
    type: "demo",
    label: "ejemplo",
    other_label: "otro",
    texts: ["uno", "dos", "tres"],
  },
  demo_step: { type: "demo_step", approve: false },
  demo_check: { type: "demo_check", different_receipt: true },
  demo_recipient: { type: "demo_recipient" },
  panic: { type: "panic", scope: "current", confirmed: true },
  set_duress: {
    type: "set_duress",
    current: "a",
    phrase: "b",
    confirmation: "c",
  },
  clear_duress: { type: "clear_duress" },
} satisfies { [K in Action["type"]]: Action & { type: K } };

it("contrato: cada acción que envía la interfaz es el JSON que lee el núcleo", () => {
  expect(ACTIONS).toEqual(golden.actions);
});
