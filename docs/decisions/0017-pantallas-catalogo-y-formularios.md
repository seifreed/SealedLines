# 0017 · Pantallas, catálogo de textos y formularios de la interfaz

2026-12-23. Reparto de `ui/src/` en pantallas sin cambiar su comportamiento ni la API IPC.

## Motivo

`App.tsx` reunía todas las pantallas, sus trece estados de formulario y todos los textos. No se podía probar una pantalla sola, añadir un idioma ni saber qué reglas del núcleo repetía la interfaz.

## Decisión

1. **Una pantalla por archivo** en `ui/src/screens/`. Cada una recibe su proyección tipada (`ScreenOf<"…">`) y `send`. `App.tsx` queda en la carcasa: cabecera, avisos, pantalla, pie y diálogos.
2. **El enrutado vive en `screens/CurrentScreen.tsx`, en dos `switch` exhaustivos.** Once pantallas en un solo `switch` superan la complejidad 10. `switch-exhaustiveness-check` no acepta `default`, así que un guardián de tipo separa dos grupos y cada `switch` cubre el suyo. Una pantalla nueva sin rama no compila ni pasa el análisis.
3. **Los formularios viven en `state/useForms.ts`, no dentro de cada pantalla.** La cubierta de privacidad retira las pantallas del DOM al perder el foco; con estado local, cada cambio de ventana borraría lo marcado. El almacén conserva las reglas anteriores, ahora como funciones puras con prueba: otra pantalla descarta selección, comprobaciones y confirmación; la búsqueda solo vive dentro de la importación; el bloqueo borra todo texto escrito; la etiqueta, el identificador escrito y el tramo sobreviven a un cambio de pantalla, como antes.
4. **Catálogo de textos** en `ui/src/i18n/`: `es.ts` (por áreas en `es/`), `catalog.ts` (`Messages`, idiomas previstos y registro) e `I18nProvider.tsx` con `useMessages()`. Las frases con datos son funciones; las que llevan negrita, código o salto de línea usan `Rich`, que rellena huecos con nodos sin interpretar nunca los datos. Los plurales pasan por `Intl.PluralRules`. Solo `es` está registrado; una prueba exige que cualquier catálogo registrado tenga las mismas entradas.
5. **Regla contra literales** en `screens/` y `components/`: `react/jsx-no-literals` (`eslint-plugin-react` 7.37.5, admite ESLint 9) más dos selectores de `no-restricted-syntax`, porque esa regla no mira los atributos de texto (`aria-label`, `placeholder`, `title`, `alt`, `label`) ni las cadenas dentro de `a ? "x" : "y"`.
6. **Reglas del núcleo repetidas**, todas en `ui/src/lib/rules.ts` con prueba. Se retiran cuando la proyección envíe el campo correspondiente. Retiradas todas por la [decisión 0019](0019-la-proyeccion-decide.md); el archivo ya no existe.
7. **Contrato de tipos**: `ipc/contract.test.ts` lee `crates/desktop/tests/ipc_golden.rs`, comprueba que cada JSON sigue allí y que un valor tipado con `types.ts` se serializa exactamente igual.
8. **Cobertura** dentro de `npm test` con `@vitest/coverage-v8` 5.1.2: 90 % de líneas y 85 % de ramas en `ui/src`.

## Alternativas

- Estado local en cada pantalla: descartado, pierde lo marcado al cubrir la vista.
- Mantener las pantallas montadas y ocultas mientras la vista está cubierta: descartado, V22 exige retirar el contenido del DOM y soltar la cámara.
- Un mapa de pantallas en lugar de `switch`: descartado, necesita una aserción de tipo para llamar a cada entrada.
- Relajar `complexity` para un único `switch`: descartado, no se añaden excepciones a la decisión 0016.

## Consecuencias

- Los textos de error propios de la interfaz (`state/`) también salen del catálogo.
- `eslint-plugin-react` se carga con `import()` dentro del bloque de la interfaz de `lint/eslint.config.js`, para no tocar la cabecera que editan otros cambios.
- La dorada del núcleo usa `"comparison":"abcd"`, un valor que el núcleo no emite y que `Comparison` no admite. La prueba de contrato lo sustituye de forma explícita y avisa cuando deje de hacer falta. Resuelto por la [decisión 0019](0019-la-proyeccion-decide.md): `comparison` es un enum y la dorada usa un valor real.
- Pendiente: en el ejemplo ficticio el informe de exposición pone un `h3` justo debajo del `h1` (`heading-order` de axe). Corregirlo cambia el aspecto y los estilos; la prueba lo nombra como incumplimiento conocido.
- Textos conservados tal cual aunque no concuerden en singular («1 registros», «1 de 1 posiciones»): cambiarlos es cambiar texto visible.

## Pruebas

`npm run format`, `npm run lint`, `npm run build`, `npm test`.
