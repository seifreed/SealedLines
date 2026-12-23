// Proyecciones y acciones de la frontera con el núcleo. Cada conjunto cerrado
// repite los valores que emite `crates/desktop/src/view/`. La proyección llega
// decidida: la interfaz no deduce permisos ni límites de otros campos.
// Motivo y tabla de campos: docs/decisions/0019-la-proyeccion-decide.md.
import type { ImportWarning, Notice, Refusal } from "./text";

export type Mode = "source" | "viewer";
/** Alcance del borrado de pánico: el almacén del modo elegido o los dos. */
export type WipeScope = "current" | "all";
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
/** Número de la etapa del ejemplo ficticio, tal como viaja. */
export type DemoStage = 0 | 1 | 2;

declare const UNREAD: unique symbol;
/**
 * Campo que cruza la frontera y la interfaz no lee. Su tipo no dice qué
 * lleva: compararlo, pintarlo o decidir con él no compila.
 */
export interface Unread<Name extends string> {
  readonly [UNREAD]: Name;
}
/** Los campos que la interfaz no lee, tal como los escribe el núcleo. */
export interface Wire {
  /** Código estable del fallo: es para el diagnóstico. */
  error_code: string;
  /** Número de la etapa del ejemplo: la interfaz se guía por `phase`. */
  stage: DemoStage;
}
/** Los mismos campos, tal como los tiene la interfaz: ilegibles. */
export interface Seen {
  error_code: Unread<"error_code">;
  stage: Unread<"stage">;
}
/** Una de las dos formas de ver esos campos. */
export type Fields = Wire | Seen;
/** Etapa del ejemplo ficticio: entrega hecha, petición hecha o ampliación incorporada. */
export type DemoPhase = "delivered" | "requested" | "granted";
/** Posiciones que nombran los textos del ejemplo ficticio. */
export interface DemoScript {
  /** Posición de la entrega inicial. */
  delivered: number;
  /** Posición que el lector pide. */
  requested: number;
  /** Posiciones que siguen privadas cuando el ejemplo termina. */
  withheld: number[];
}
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
  /** El tramo tal como lo ve quien recibe; vacío en el expediente del lector. */
  recipient: Line[];
}
export interface Exposure {
  total: number;
  shared: number;
  private: number;
  /** Parte privada, en centésimas de punto porcentual: 6667 es el 66,67 %. */
  private_hundredths: number;
  /** Fechas de cabecera del archivo original que quedan compartidas. */
  dates_shared: number;
  /** Nombres de cabecera del archivo original que quedan compartidos. */
  names_shared: number;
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
/** Trozo de un texto: lo que se ve tal cual o el código de un carácter invisible. */
export type Segment = { text: string } | { code: string };
/**
 * Registros entre los que cabe un tramo: el primero y el último que pueden
 * entrar en uno. Fuera de ellos solo hay barreras.
 */
export interface RangeBounds {
  first: number;
  last: number;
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
  warnings: ImportWarning[];
  truncated: boolean;
  /** Primera y última línea del archivo; nulo si la fuente no las tiene. */
  lines: [number, number] | null;
  /** El texto lleva caracteres invisibles o bidireccionales. */
  invisible: boolean;
  /** `text` con cada carácter invisible ya señalado; nulo si no lleva el aviso. */
  marked: Segment[] | null;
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
  /** Tamaño máximo del archivo de una conversación, en bytes. */
  import_max_bytes: number;
  /** Número máximo de registros de una conversación. */
  import_max_records: number;
  /** Número máximo de píxeles de una imagen para el lector de códigos. */
  scan_max_pixels: number;
}

/** Un expediente en la lista del almacén. */
export interface CaseSummary {
  id: string;
  /** Etiqueta que escribió la persona; nulo si el expediente no tiene. */
  label: string | null;
  /** Principio del recibo, para nombrar un expediente sin etiqueta. */
  short_id: string;
}

export type ScreenAs<F extends Fields> =
  | { type: "home" }
  | { type: "unlock"; exists: boolean }
  | {
      type: "cases";
      page: number;
      cases: CaseSummary[];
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
      /** Nulo si ningún registro puede entrar en un tramo. */
      bounds: RangeBounds | null;
    }
  | { type: "range"; lines: Line[]; warnings: ImportWarning[] }
  | { type: "draft"; lines: Line[] }
  | { type: "case"; case: CaseView }
  | { type: "preview"; preview: Preview }
  | { type: "codes"; kind: OperationKind; bytes: number; frames: CodeFrame[] }
  | { type: "scan"; received: number; total: number }
  | {
      type: "demo";
      stage: F["stage"];
      lines: Line[];
      receipt_id: string;
      files: string[] | null;
      exposure: Exposure;
      /** Posiciones ya entregadas que la fuente ficticia ve al decidir. */
      authorized: number[];
      /** Posición que el lector ficticio ha pedido, desde que la pide. */
      proposed: number[];
      phase: DemoPhase;
      script: DemoScript;
    };
/** Pantalla que pinta la interfaz. */
export type Screen = ScreenAs<Seen>;
/** La variante de `Screen` con ese `type`: la proyección de una pantalla. */
export type ScreenOf<
  T extends Screen["type"],
  F extends Fields = Seen,
> = Extract<ScreenAs<F>, { type: T }>;

export interface ViewAs<F extends Fields> {
  mode: Mode | null;
  locked: boolean;
  screen: ScreenAs<F>;
  /** Aviso de estado vigente, si hay alguno. */
  notice: Notice | null;
  /** Motivo del fallo de la última acción, para la persona. */
  error: Refusal | null;
  /** Código estable del fallo, para el diagnóstico; nulo si no hay. */
  error_code: F["error_code"] | null;
  /** Ayuda que acompaña al fallo, si el núcleo decide que la merece. */
  help: Help | null;
  limits: Limits;
}
/** La proyección que pinta la interfaz. */
export type View = ViewAs<Seen>;
/**
 * La proyección tal como la escribe el núcleo, con todos sus campos
 * legibles. Solo la usan las pruebas, que hacen de núcleo.
 */
export type WireView = ViewAs<Wire>;
/** Una pantalla tal como la escribe el núcleo. */
export type WireScreen = ScreenAs<Wire>;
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
  | { type: "panic"; scope: WipeScope; confirmed: boolean }
  | {
      type: "set_duress";
      current: string;
      phrase: string;
      confirmation: string;
    }
  | { type: "clear_duress" }
  | { type: "demo_step"; approve: boolean }
  | { type: "demo_check"; different_receipt: boolean };
