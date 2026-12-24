// Textos de lo que dice el núcleo, en inglés. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Vault locked. Drafts have been discarded",
  vault_open: "Vault open. The passphrase has no remote recovery",
  case_removed:
    "Case file deleted from this vault only. Shared copies remain outside your control",
  export_cancelled: "Cancelled. No file has been created",
  request_denied:
    "Request denied on this device only. No reply has been created",
  file_written:
    "File created. Send it over a private channel. This does not confirm receipt",
  file_pending:
    "The file may have been saved. You can repeat the export from the outputs",
  delivery_verified:
    "The signature matches the included key. You have not yet compared the receipt with the source",
  grant_verified: "Message {position} matches the initial receipt",
  already_verified:
    "It had already been checked. The case file has not been changed",
  codes_shown:
    "Show these codes to the camera of the other device. No file has been written and this does not confirm receipt",
  codes_withdrawn:
    "Codes withdrawn. The output is still available in this case file; showing it does not confirm receipt",
  scan_started:
    "Point the camera at the codes on the other device. Images are not stored",
  scan_cancelled: "Reading cancelled. The camera has been closed",
  scan_done: "Codes read. The camera has been closed",
  duress_saved:
    "Duress phrase saved. If someone forces you to open this mode, type it instead of your own",
  duress_cleared: "This mode no longer has a duress phrase",
  wipe_unfinished:
    "A panic wipe did not finish: what you asked to destroy may still be on this device. Run the wipe again",
  demo_started: "Fictional conversation in memory. It is not saved or exported",
  demo_other_receipt:
    "The verifier rejected the other receipt. The last valid reading and its reference are kept",
  demo_tampered:
    "The verifier rejected the modified copy. The last valid reading is kept. Changes made before the first signature are outside this check",
  demo_granted:
    "The extension keeps the same initial receipt. Only {position} is added",
  demo_denied:
    "Local decision by the source: no reply has been created. Message {position} is still private",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Choose a mode",
  other_mode: "This operation belongs to the other mode",
  unlock_first: "Unlock the vault",
  lock_first: "Lock the vault before opening another",
  no_import: "Import a conversation",
  no_demo: "Open the fictional example",
  no_case: "Open a case file",
  no_draft: "Prepare a range",
  no_codes: "There are no codes on screen",
  review_range: "Review the range",
  review_selection: "Review the selection again",
  review_draft: "Check the recipient label and choose at least one message",
  label_taken:
    "There is already a case file with that label. Use a different one for this recipient",
  review_request: "Review the request",
  review_delivery: "Review the delivery",
  wrong_preview: "The view does not correspond to this decision",
  reopen_scanner: "Open the code reader again",
  page_out_of_range: "Page out of range",
  unreadable_file: "Incompatible or unreadable file",
  only_requests: "Only requests can be opened in this mode",
  only_deliveries: "Only deliveries or extensions can be opened in this mode",
  repeat_phrase: "Repeat the passphrase to create the vault",
  confirm_wipe: "Confirm the wipe to continue",
  confirm_delete: "Confirm that you want to delete this case file",
  monitor_unavailable: "System lock monitoring is not available",
  directory: "The private directory cannot be prepared",
  phrase_policy:
    "Check the passphrase and its confirmation ({min_chars} characters to {max_bytes} bytes)",
  demo_not_granted: "Authorise the fictional context first",
  demo_verifier: "The trial did not keep the valid reading",
  format: "This delivery cannot be read",
  version: "Format from another version",
  limit: "The file exceeds the allowed limit",
  profile: "The profile could not be checked",
  internal: "The delivery could not be generated. Nothing has been created",
  signature: "The delivery could not be verified",
  unknown_receipt: "The initial delivery for this case is missing",
  receipt_conflict: "The reference differs from the one you keep",
  compare_mismatch: "The identifiers do not match. Confirm it with the source",
  request_mismatch: "There is no pending request that matches this message",
  already_exposed: "That position is already authorised in this case file",
  consent_required: "Confirm that the whole range will become visible",
  filler: "That position is padding: there is no message to share",
  import_input: "That file could not be opened. Choose a conversation file",
  import_size:
    "The file exceeds the maximum size of {max_mebibytes} MiB. No part of it has been read",
  import_encoding: "The file is not readable UTF-8 text",
  import_header:
    "The file does not have the format of an exported conversation",
  import_count: "The file has more than {max_records} records",
  import_range:
    "Choose a continuous range of 1 to {max_messages} messages within the file",
  import_barrier:
    "The range crosses an event, an attachment or an unsuitable message. Choose other ends",
  import_participants:
    "The range has more than {max_participants} participants. Choose a smaller one",
  import_review: "The review has changed. Review the range again",
  import_date_order:
    "First say whether the dates in the file start with the day or the month",
  import_json: "The file is not the export of a Telegram chat",
  codes_empty: "There is nothing to show as codes",
  codes_too_large:
    "This output is too large to show as codes. Save it as a file",
  codes_frame: "That code does not belong to a SealedLines exchange",
  codes_version:
    "The codes use a format from another version. Use the exchange by file",
  codes_foreign:
    "That code belongs to another transfer. Cancel the reading and start again",
  codes_digest:
    "The codes read do not form an intact transfer. The reading starts again",
  codes_image: "The camera image could not be read",
  vault_exists: "The vault already exists. It has not been replaced",
  vault_unopenable: "The vault cannot be opened",
  vault_engine: "Local encryption is not available",
  vault_mode: "The vault belongs to another mode",
  vault_busy: "The vault is open in another session",
  vault_write: "The operation could not be saved",
  vault_wipe:
    "The wipe could not be completed. The vault may still be on this device. Try again",
  vault_wipe_residue:
    "The vault can no longer be opened, but some files remain in the data folder. Try again or delete them by hand",
  duress_current: "The current vault passphrase is not correct",
  duress_same: "The duress phrase must be different from the vault passphrase",
  duress_write: "The change could not be saved. Nothing has been modified",
  finish_draft:
    "There is a conversation or a draft in progress. Finish it or discard it before continuing",
  destination_taken:
    "A file with that name already exists and it is never replaced. Save it under another name or in another folder. Nothing has been saved",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Unauthorised window",
  task_failed: "The operation could not be completed",
  controller_poisoned: "Restart the application",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Message with continuation lines: check its boundaries",
  ambiguous_date: "Ambiguous date: you set the order of day and month",
  clock_backwards: "The time goes backwards: the order of the TXT is kept",
  delimiters: "Several delimiters: confirm where the body begins",
  invisible: "There are invisible or bidirectional characters",
  similar_labels: "There are similar labels: participants are not merged",
  edited: "Edited message: the exported text is kept, with its mark",
  forwarded: "Forwarded message: the alias is that of whoever forwarded it",
};

const labels: Catalog["core"]["labels"] = {
  receipt: "Receipt {short_id}…",
};

export const core: Catalog["core"] = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
};
