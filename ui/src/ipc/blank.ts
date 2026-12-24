import type { View } from "./types";

/**
 * Lo que la interfaz pinta cuando no tiene una proyección del núcleo: antes de
 * su primera respuesta y cuando avisa de que ha bloqueado. Es la pantalla de
 * inicio, que no tiene formularios, sin modo, sin aviso y sin ningún límite
 * adelantado: los reales llegan con la siguiente respuesta.
 */
export const BLANK_VIEW: View = {
  mode: null,
  locked: true,
  screen: { type: "home" },
  notice: null,
  error: null,
  error_code: null,
  help: null,
  limits: {
    phrase_min_chars: 0,
    phrase_max_bytes: 0,
    label_max_chars: 0,
    import_max_bytes: 0,
    import_max_records: 0,
    scan_max_pixels: 0,
  },
};

/**
 * Lo que queda a la vista cuando la persona pide bloquear o borrar y el
 * núcleo aún no ha respondido: la misma pantalla sin nada del almacén. No
 * dice que esté bloqueado, porque eso solo lo sabe el núcleo; si su respuesta
 * no llega, la cabecera sigue ofreciendo el bloqueo.
 */
export const WITHDRAWN_VIEW: View = { ...BLANK_VIEW, locked: false };
