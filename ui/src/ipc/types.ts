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
}
/** Los mismos campos, tal como los tiene la interfaz: ilegibles. */
export interface Seen {
  error_code: Unread<"error_code">;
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
  | {
      kind: "revealed";
      position: number;
      /** Alias y texto ya partidos por el núcleo: el carácter señalado no cruza. */
      alias: Segment[];
      text: Segment[];
    };
/** Una petición hecha con el expediente y lo que el núcleo admite hacer con ella. */
export interface RequestView {
  position: number;
  state: RequestState;
  /** Se puede cancelar ahora. */
  cancellable: boolean;
  /** Se puede reactivar ahora. */
  reactivable: boolean;
}
/** Una salida reservada del expediente. */
export interface OperationView {
  /** Nombre de la salida: el que cita la acción que la repite. */
  name: string;
  kind: OperationKind;
  /** Consta como escrita. */
  written: boolean;
  /** Se puede exportar otra vez ahora. */
  retryable: boolean;
}
export interface CaseView {
  receipt_id: string;
  label: string | null;
  lines: Line[];
  authorized: number[];
  comparison: Comparison | null;
  requests: RequestView[];
  operations: OperationView[];
  new_positions: number[];
  /** Admite abrir un intercambio, leer códigos y pedir más contexto. */
  can_exchange: boolean;
  /** Admite compartir de nuevo desde su tramo: solo el de la fuente. */
  can_share_again: boolean;
  /** Posiciones cuya petición el núcleo aceptaría ahora. */
  requestable: number[];
  /** «Pedir el anterior» de cada línea visible del lector. */
  previous: PreviousOption[];
  /** El tramo tal como lo ve quien recibe; vacío en el expediente del lector. */
  recipient: Line[];
}
export interface Exposure {
  total: number;
  shared: number;
  private: number;
  /** Parte privada, en centésimas de punto porcentual: 6667 es el 66,67 %. */
  private_hundredths: number;
}
export interface Preview {
  exposure: Exposure | null;
  id: string;
  purpose: PreviewPurpose;
  /**
   * Qué clase de salida deja confirmarla: con ella se elige el nombre que se
   * propone para su archivo. Nulo si la vista es de una entrada.
   */
  output: OperationKind | null;
  receipt_id: string;
  label: string | null;
  lines: Line[];
  cumulative: Line[];
  /** Posiciones de `cumulative` que quedarían autorizadas a quien recibe. */
  authorized: number[];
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
/**
 * Un registro del archivo importado, tal como se revisa antes de fijar el
 * tramo. Cabecera, etiqueta y texto llegan ya partidos: un carácter invisible
 * o bidireccional solo cruza como su código.
 */
export interface ReviewRow {
  record: number;
  header: Segment[];
  label: Segment[] | null;
  text: Segment[];
  barrier: boolean;
  warnings: ImportWarning[];
  truncated: boolean;
  /** Primera y última línea del archivo; nulo si la fuente no las tiene. */
  lines: [number, number] | null;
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

/** Pantalla que pinta la interfaz. */
export type Screen =
  | { type: "home" }
  | { type: "unlock"; exists: boolean }
  | {
      type: "cases";
      page: number;
      cases: CaseSummary[];
      has_next: boolean;
      /** El almacén abierto admite importar una conversación. */
      can_import: boolean;
    }
  | {
      type: "import";
      page: number;
      /** Búsqueda que produjo esta lista; vacía si no se filtra. */
      query: string;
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
/** La variante de `Screen` con ese `type`: la proyección de una pantalla. */
export type ScreenOf<T extends Screen["type"]> = Extract<Screen, { type: T }>;

export interface ViewAs<F extends Fields> {
  mode: Mode | null;
  locked: boolean;
  screen: Screen;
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
export type Action =
  | {
      type:
        | "status"
        | "interact"
        | "home"
        | "lock"
        | "codes_done"
        | "scan_start"
        | "scan_cancel"
        | "share_again"
        | "discard"
        | "cancel_preview"
        | "demo_recipient";
    }
  /**
   * Abre el ejemplo ficticio. La conversación sintética la redacta la
   * interfaz, del catálogo del idioma activo: el núcleo no escribe textos.
   */
  | { type: "demo"; label: string; other_label: string; texts: string[] }
  /**
   * Las dos acciones que abren un diálogo nativo para elegir un archivo.
   * `filter` es el nombre que el diálogo da a su filtro, del catálogo del
   * idioma activo: el núcleo no escribe textos.
   */
  | { type: "import" | "choose_exchange"; filter: string }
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
  /**
   * `file`, en esta acción y en las dos siguientes que la llevan, es el
   * nombre que se propone para el archivo de la salida, sin extensión y del
   * catálogo del idioma activo: el núcleo no escribe textos.
   */
  | {
      type: "commit";
      preview_id: string;
      confirm_all: boolean;
      codes?: boolean;
      file?: string;
    }
  | { type: "scan_frame"; width: number; height: number; luma: string }
  | { type: "accept_delivery"; preview_id: string }
  | {
      type: "decide";
      preview_id: string;
      approve: boolean;
      confirm_all: boolean;
      codes?: boolean;
      file?: string;
    }
  | { type: "request"; position: number; codes?: boolean; file?: string }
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
