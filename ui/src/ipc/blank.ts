import type { View } from "./types";

/**
 * Lo que la interfaz pinta cuando no tiene una proyección del núcleo: antes de
 * su primera respuesta y cuando avisa de que ha bloqueado. Es la pantalla de
 * inicio, que no tiene formularios, sin modo, sin mensaje y sin ningún límite
 * adelantado: los reales llegan con la siguiente respuesta.
 */
export const BLANK_VIEW: View = {
  mode: null,
  locked: true,
  screen: { type: "home" },
  message: "",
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
