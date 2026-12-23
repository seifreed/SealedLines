// Proyecciones y acciones de la frontera con el núcleo. Cada conjunto cerrado
// repite los valores que emite `crates/desktop/src/view/`. La proyección llega
// decidida: la interfaz no deduce permisos ni límites de otros campos.
// Motivo y tabla de campos: docs/decisions/0019-la-proyeccion-decide.md.
export type Mode = "source" | "viewer";
/** Cotejo del identificador del recibo en el modo de comprobación. */
export type Comparison = "pendiente" | "cotejado" | "discrepancia";
/** Estado local de una petición de contexto. */
export type RequestState = "satisfecha" | "pendiente" | "cancelada";
/** Para qué se revisa una salida antes de confirmarla. */
export type PreviewPurpose = "initial" | "grant" | "delivery" | "retry";
/** Qué es una salida reservada o un documento de intercambio. */
export type OperationKind = "initial" | "request" | "grant";
/** Por qué se puede, o no, pedir la posición anterior a una visible. */
export type PreviousStatus = "eligible" | "start" | "visible";
/** «Pedir el anterior» de una línea visible del lector. */
export interface PreviousOption {
  /** Posición de la línea visible. */
  position: number;
  status: PreviousStatus;
  /** Posición que se pediría; nulo si el núcleo no aceptaría la petición. */
  request: number | null;
}
/** Fuente detectada por el importador. */
export type ImportProfile = "android" | "ios" | "telegram";
/** Orden de los campos de fecha en las cabeceras del archivo. */
export type DateOrder = "day_month" | "month_day" | "year_first";
/** Paso del ejemplo ficticio: petición, decisión de la fuente y comprobación. */
export type DemoStage = 0 | 1 | 2;
export type Line =
  | { kind: "private"; position: number }
  | { kind: "revealed"; position: number; alias: string; text: string };
export interface CaseView {
  receipt_id: string;
  label: string | null;
  lines: Line[];
  authorized: number[];
  comparison: Comparison | null;
  requests: [number, RequestState][];
  operations: [string, boolean][];
  new_positions: number[];
  /** Admite abrir un intercambio, leer códigos y pedir más contexto. */
  can_exchange: boolean;
  /** Posiciones cuya petición el núcleo aceptaría ahora. */
  requestable: number[];
  /** «Pedir el anterior» de cada línea visible del lector. */
  previous: PreviousOption[];
  /** Posiciones de `requests` cuya petición se puede cancelar ahora. */
  cancellable: number[];
  /** Posiciones de `requests` cuya petición se puede reactivar ahora. */
  reactivable: number[];
  /** Qué es cada salida de `operations`, por su nombre. */
  operation_kinds: Record<string, OperationKind>;
}
export interface Exposure {
  total: number;
  shared: number;
  private: number;
  private_percent: string;
}
export interface Preview {
  exposure: Exposure | null;
  id: string;
  purpose: PreviewPurpose;
  receipt_id: string;
  label: string | null;
  lines: Line[];
  cumulative: Line[];
  positions: number[];
  all_visible: boolean;
  previously_denied: boolean;
}
/** Matriz de un código: `size` módulos por lado, un bit por módulo en base64. */
export interface CodeFrame {
  size: number;
  modules: string;
}
/** Un registro del archivo importado, tal como se revisa antes de fijar el tramo. */
export interface ReviewRow {
  record: number;
  first_line: number;
  last_line: number;
  header: string;
  label: string | null;
  text: string;
  barrier: boolean;
  warnings: string[];
  truncated: boolean;
  /** Primera y última línea del archivo; nulo si la fuente no las tiene. */
  lines: [number, number] | null;
  /** El texto lleva caracteres invisibles o bidireccionales. */
  invisible: boolean;
}
/** Por qué no se pudo leer el archivo elegido como conversación. */
export type ImportReason =
  "input" | "encoding" | "header" | "json" | "size" | "count";
/** Ayuda que el núcleo pide enseñar junto al fallo de una acción. */
export interface Help {
  topic: "import";
  reason: ImportReason;
}
/** Límites del núcleo que un formulario enseña o aplica mientras se escribe. */
export interface Limits {
  phrase_min_chars: number;
  phrase_max_bytes: number;
  label_max_chars: number;
}

export type Screen =
  | { type: "home" }
  | { type: "unlock"; exists: boolean }
  | {
      type: "cases";
      page: number;
      cases: { id: string; label: string }[];
      has_next: boolean;
    }
  | {
      type: "import";
      page: number;
      total: number;
      profile: ImportProfile;
      date_order: DateOrder | null;
      date_by_person: boolean;
      date_question: [number, number] | null;
      rows: ReviewRow[];
      has_next: boolean;
    }
  | { type: "range"; lines: Line[]; warnings: string[] }
  | { type: "draft"; lines: Line[] }
  | { type: "case"; case: CaseView }
  | { type: "preview"; preview: Preview }
  | { type: "codes"; kind: OperationKind; bytes: number; frames: CodeFrame[] }
  | { type: "scan"; received: number; total: number }
  | {
      type: "demo";
      stage: DemoStage;
      lines: Line[];
      receipt_id: string;
      files: string[] | null;
      exposure: Exposure;
      /** Posiciones ya entregadas que la fuente ficticia ve al decidir. */
      authorized: number[];
      /** Posición que el lector ficticio ha pedido, desde que la pide. */
      proposed: number[];
    };
/** La variante de `Screen` con ese `type`: la proyección de una pantalla. */
export type ScreenOf<T extends Screen["type"]> = Extract<Screen, { type: T }>;

export interface View {
  mode: Mode | null;
  locked: boolean;
  screen: Screen;
  message: string;
  error: string | null;
  /** Código estable del fallo; el núcleo lo envía siempre, nulo si no hay. */
  error_code: string | null;
  /** Ayuda que acompaña al fallo, si el núcleo decide que la merece. */
  help: Help | null;
  limits: Limits;
}
export type Action =
  | {
      type:
        | "status"
        | "interact"
        | "home"
        | "lock"
        | "import"
        | "choose_exchange"
        | "codes_done"
        | "scan_start"
        | "scan_cancel"
        | "share_again"
        | "discard"
        | "demo"
        | "demo_recipient";
    }
  | { type: "select_mode"; mode: Mode }
  | { type: "unlock"; phrase: string; confirmation: string | null }
  | { type: "list"; page: number }
  | { type: "open_case" | "compare"; id: string }
  | { type: "review_page"; page: number; query: string }
  | { type: "mark_barrier"; record: number }
  | { type: "set_date_order"; day_first: boolean }
  | { type: "prepare_range"; start: number; end: number }
  | {
      type: "accept_range";
      boundaries: boolean;
      participants: boolean;
      warnings: boolean;
    }
  | { type: "preview_initial"; label: string; slots: number[] }
  | {
      type: "commit";
      preview_id: string;
      confirm_all: boolean;
      codes?: boolean;
    }
  | { type: "scan_frame"; width: number; height: number; luma: string }
  | { type: "accept_delivery"; preview_id: string }
  | {
      type: "decide";
      preview_id: string;
      approve: boolean;
      confirm_all: boolean;
      codes?: boolean;
    }
  | { type: "request"; position: number; codes?: boolean }
  | { type: "cancel_request" | "reactivate_request"; position: number }
  | { type: "retry"; operation: string }
  | { type: "delete"; confirmed: boolean }
  | { type: "panic"; scope: "current" | "all"; confirmed: boolean }
  | {
      type: "set_duress";
      current: string;
      phrase: string;
      confirmation: string;
    }
  | { type: "clear_duress" }
  | { type: "demo_step"; approve: boolean }
  | { type: "demo_check"; different_receipt: boolean };
