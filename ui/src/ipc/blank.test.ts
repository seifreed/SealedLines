import { BLANK_VIEW, WITHDRAWN_VIEW } from "./blank";

it("sin proyección del núcleo no se adelanta ningún límite ni se enseña nada del almacén", () => {
  expect(BLANK_VIEW).toEqual({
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
  });
  // La vista retirada es la misma, sin afirmar que esté bloqueado.
  expect(WITHDRAWN_VIEW).toEqual({ ...BLANK_VIEW, locked: false });
});
