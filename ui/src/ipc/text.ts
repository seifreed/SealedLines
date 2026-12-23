// Lo que el núcleo dice a la persona, tal como cruza la frontera: claves
// estables con sus datos, nunca un texto redactado. Repite las claves de
// `crates/desktop/src/view/text.rs` y de `bridge.rs`; la prueba dorada
// `crates/desktop/tests/ipc_golden_text.rs` fija las mismas grafías.
// El texto lo pone el catálogo del idioma activo al pintar. Motivo:
// docs/decisions/0026-mensajes-por-clave.md.

/** Aviso de estado: lo que el núcleo cuenta tras una acción. */
export type Notice =
  | {
      key:
        | "locked"
        | "vault_open"
        | "case_removed"
        | "export_cancelled"
        | "request_denied"
        | "file_written"
        | "file_pending"
        | "delivery_verified"
        | "already_verified"
        | "codes_shown"
        | "codes_withdrawn"
        | "scan_started"
        | "scan_cancelled"
        | "scan_done"
        | "duress_saved"
        | "duress_cleared"
        | "demo_started"
        | "demo_other_receipt"
        | "demo_tampered";
    }
  | {
      key: "grant_verified" | "demo_granted" | "demo_denied";
      args: { position: number };
    };
/** Motivo por el que una acción no se ha hecho. */
export type Refusal =
  | {
      key:
        | "no_mode"
        | "other_mode"
        | "unlock_first"
        | "lock_first"
        | "no_import"
        | "no_demo"
        | "no_case"
        | "no_range"
        | "no_codes"
        | "review_range"
        | "review_selection"
        | "review_draft"
        | "label_taken"
        | "review_request"
        | "review_delivery"
        | "wrong_preview"
        | "reopen_scanner"
        | "page_out_of_range"
        | "unreadable_file"
        | "only_requests"
        | "only_deliveries"
        | "repeat_phrase"
        | "confirm_wipe"
        | "confirm_delete"
        | "directory"
        | "demo_no_request"
        | "demo_no_delivery"
        | "demo_prepare"
        | "demo_not_granted"
        | "demo_verifier"
        | "format"
        | "version"
        | "limit"
        | "profile"
        | "internal"
        | "signature"
        | "unknown_receipt"
        | "receipt_conflict"
        | "compare_mismatch"
        | "request_mismatch"
        | "already_exposed"
        | "consent_required"
        | "filler"
        | "import_input"
        | "import_encoding"
        | "import_header"
        | "import_barrier"
        | "import_review"
        | "import_date_order"
        | "import_json"
        | "codes_empty"
        | "codes_too_large"
        | "codes_frame"
        | "codes_version"
        | "codes_foreign"
        | "codes_digest"
        | "codes_image"
        | "vault_exists"
        | "vault_unopenable"
        | "vault_engine"
        | "vault_mode"
        | "vault_busy"
        | "vault_write"
        | "vault_wipe"
        | "vault_wipe_residue"
        | "duress_current"
        | "duress_same"
        | "duress_write";
    }
  | {
      key: "phrase_policy";
      args: { min_chars: number; max_bytes: number };
    }
  | {
      key: "import_size";
      args: { max_mebibytes: number };
    }
  | {
      key: "import_count";
      args: { max_records: number };
    }
  | {
      key: "import_range";
      args: { max_messages: number };
    }
  | {
      key: "import_participants";
      args: { max_participants: number };
    };
/** Rechazo del adaptador: la llamada no llegó al controlador. */
export interface Rejection {
  key:
    | "unauthorized_window"
    | "task_failed"
    | "controller_poisoned"
    | "monitor_unavailable";
}
/** Advertencia del importador sobre un registro o un tramo. */
export type ImportWarning =
  | "continuation"
  | "ambiguous_date"
  | "clock_backwards"
  | "delimiters"
  | "invisible"
  | "similar_labels"
  | "edited"
  | "forwarded";
