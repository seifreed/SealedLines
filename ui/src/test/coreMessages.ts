// Todo lo que el núcleo dice a la persona, con los datos de muestra de la
// prueba dorada `crates/desktop/tests/ipc_golden_text.rs`. `every` no compila
// si a una lista le falta una clave de `ipc/text.ts`; `contract.text.test.ts`
// comprueba que cada lista es, letra a letra, la de la dorada.
import type { ImportWarning, Notice, Refusal, Rejection } from "../ipc/text";

/** Mensaje con clave, o advertencia que es su propia clave. */
type KeyOf<M> = M extends { key: infer K } ? K : M;

/** Una lista con todas las claves de `M`, sin que falte ninguna. */
const every =
  <M>() =>
  <const V extends readonly M[]>(
    values: V &
      ([Exclude<KeyOf<M>, KeyOf<V[number]>>] extends [never] ? V : never),
  ): readonly M[] =>
    values;

export const NOTICES = every<Notice>()([
  { key: "locked" },
  { key: "vault_open" },
  { key: "case_removed" },
  { key: "export_cancelled" },
  { key: "request_denied" },
  { key: "file_written" },
  { key: "file_pending" },
  { key: "delivery_verified" },
  { key: "grant_verified", args: { position: 7 } },
  { key: "already_verified" },
  { key: "codes_shown" },
  { key: "codes_withdrawn" },
  { key: "scan_started" },
  { key: "scan_cancelled" },
  { key: "scan_done" },
  { key: "duress_saved" },
  { key: "duress_cleared" },
  { key: "demo_started" },
  { key: "demo_other_receipt" },
  { key: "demo_tampered" },
  { key: "demo_granted", args: { position: 7 } },
  { key: "demo_denied", args: { position: 7 } },
]);

export const REFUSALS = every<Refusal>()([
  { key: "no_mode" },
  { key: "other_mode" },
  { key: "unlock_first" },
  { key: "lock_first" },
  { key: "no_import" },
  { key: "no_demo" },
  { key: "no_case" },
  { key: "no_range" },
  { key: "no_codes" },
  { key: "review_range" },
  { key: "review_selection" },
  { key: "review_draft" },
  { key: "label_taken" },
  { key: "review_request" },
  { key: "review_delivery" },
  { key: "wrong_preview" },
  { key: "reopen_scanner" },
  { key: "page_out_of_range" },
  { key: "unreadable_file" },
  { key: "only_requests" },
  { key: "only_deliveries" },
  { key: "repeat_phrase" },
  { key: "confirm_wipe" },
  { key: "confirm_delete" },
  { key: "directory" },
  { key: "phrase_policy", args: { min_chars: 15, max_bytes: 512 } },
  { key: "demo_no_request" },
  { key: "demo_no_delivery" },
  { key: "demo_prepare" },
  { key: "demo_not_granted" },
  { key: "demo_verifier" },
  { key: "format" },
  { key: "version" },
  { key: "limit" },
  { key: "profile" },
  { key: "internal" },
  { key: "signature" },
  { key: "unknown_receipt" },
  { key: "receipt_conflict" },
  { key: "compare_mismatch" },
  { key: "request_mismatch" },
  { key: "already_exposed" },
  { key: "consent_required" },
  { key: "filler" },
  { key: "import_input" },
  { key: "import_size", args: { max_mebibytes: 10 } },
  { key: "import_encoding" },
  { key: "import_header" },
  { key: "import_count", args: { max_records: 50_000 } },
  { key: "import_range", args: { max_messages: 256 } },
  { key: "import_barrier" },
  { key: "import_participants", args: { max_participants: 26 } },
  { key: "import_review" },
  { key: "import_date_order" },
  { key: "import_json" },
  { key: "codes_empty" },
  { key: "codes_too_large" },
  { key: "codes_frame" },
  { key: "codes_version" },
  { key: "codes_foreign" },
  { key: "codes_digest" },
  { key: "codes_image" },
  { key: "vault_exists" },
  { key: "vault_unopenable" },
  { key: "vault_engine" },
  { key: "vault_mode" },
  { key: "vault_busy" },
  { key: "vault_write" },
  { key: "vault_wipe" },
  { key: "vault_wipe_residue" },
  { key: "duress_current" },
  { key: "duress_same" },
  { key: "duress_write" },
]);

export const REJECTIONS = every<Rejection>()([
  { key: "unauthorized_window" },
  { key: "task_failed" },
  { key: "controller_poisoned" },
  { key: "monitor_unavailable" },
]);

export const WARNINGS = every<ImportWarning>()([
  "continuation",
  "ambiguous_date",
  "clock_backwards",
  "delimiters",
  "invisible",
  "similar_labels",
  "edited",
  "forwarded",
]);
