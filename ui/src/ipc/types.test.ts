// La proyección decide (docs/decisions/0019, 0021 y 0026): lo que la
// interfaz no debe leer no tiene tipo que leer. Aquí se comprueba que el tipo
// lo impide; lo que un tipo no puede impedir lo avisan al escribir las reglas
// de `lint/decided.js`, y no se repite con otra herramienta.
import type { View, WireView } from "./types";

it("la proyección decide: el código de diagnóstico viaja, pero la interfaz no puede leerlo", () => {
  // Compararlo o pintarlo no compila.
  expectTypeOf<NonNullable<View["error_code"]>>().not.toBeString();
  expectTypeOf<View["error_code"]>().not.toEqualTypeOf<
    WireView["error_code"]
  >();
  // En el cable sigue siendo lo que era: el contrato no cambia.
  expectTypeOf<WireView["error_code"]>().toEqualTypeOf<string | null>();
});

it("la proyección decide: lo que dice el núcleo no es nunca un texto que buscar o comparar", () => {
  expectTypeOf<NonNullable<View["notice"]>>().not.toBeString();
  expectTypeOf<NonNullable<View["error"]>>().not.toBeString();
});
