# 0016 · Análisis estático de la interfaz y tipos estrictos

2026-12-23. Red de seguridad previa a la refactorización de `ui/src/`.

## Motivo

La interfaz solo tenía formato (Prettier) y el compilador en modo `strict`. Para partirla en capas (IPC, estado, componentes, pantallas) sin cambiar su comportamiento hacen falta reglas que fallen cuando una capa se salta a otra, cuando un archivo o una función crecen demasiado o cuando un tipo deja pasar un `undefined`.

## Decisión

1. **ESLint en configuración plana** con `typescript-eslint` (`strictTypeChecked` y `stylisticTypeChecked`), `eslint-plugin-react-hooks` (recomendado) y `eslint-plugin-jsx-a11y` (estricto). Límites: 250 líneas por archivo (400 en pruebas), 80 por función (120 en archivos `.tsx`, pruebas exentas), complejidad 10, profundidad 3, cuatro parámetros, sin ternarios anidados, una declaración por sentencia. `@tauri-apps/*` solo se importa dentro de `ui/src/ipc/`.
2. **Avisos temporales, no silencios.** Las reglas que el código todavía incumple están en la lista `PENDING` de `lint/eslint.config.js` y avisan en lugar de fallar. Cada paquete de refactorización retira de la lista lo que corrige. No hay `eslint-disable` en el código. En `verify/` y `scripts/` todas las reglas fallan desde que quedaron sin avisos: los mismos límites, con 60 líneas por función y 400 por archivo de pruebas; sus tipos se comprueban con `checkJs` y `strict` (`npm --prefix verify run typecheck`, `npm run typecheck:scripts`).
3. **El analizador vive en `lint/`, con su propio `package.json` y lockfile**, igual que `verify/`. La raíz reexporta la configuración desde `eslint.config.js`. Se prepara con `npm --prefix lint ci` y se ejecuta con `npm run lint`.
4. **`tsconfig.json`** activa `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `noImplicitOverride` y `noFallthroughCasesInSwitch`.
5. Dos opciones se apartan del valor por defecto estricto: `no-confusing-void-expression` admite la flecha abreviada (`onClick={() => send(acción)}`) y `restrict-template-expressions` admite números (posiciones y recuentos).

## Versiones y excepciones registradas

Consultado en el registro de npm el 2026-12-23:

| Paquete | Instalada | Última | Motivo |
| --- | --- | --- | --- |
| `typescript-eslint` | 8.77.0 | 8.77.0 | |
| `eslint-plugin-react-hooks` | 7.1.1 | 7.1.1 | |
| `eslint-plugin-jsx-a11y` | 6.10.2 | 6.10.2 | |
| `globals` | 17.15.1 | 17.15.1 | |
| `eslint`, `@eslint/js` | 9.39.5 | 10.17.0 / 10.0.1 | `eslint-plugin-jsx-a11y` 6.10.2 declara `eslint ^3 … ^9`: no admite ESLint 10. |
| `typescript` (solo en `lint/`) | 6.0.3 | 7.1.2 | `typescript-eslint` 8.77.0 declara `typescript >=4.8.4 <6.1.0`. |

- **TypeScript 7 no sirve al analizador.** El paquete `typescript` 7.1.2 del proyecto es el compilador nativo: su entrada principal (`lib/version.cjs`) solo exporta la versión, sin la API (`createProgram`, etc.) que usa `typescript-eslint`. Instalarlos juntos en la raíz falla con `ERESOLVE` (`peer typescript@">=4.8.4 <6.1.0" from typescript-eslint@8.77.0`), también con `overrides`. La canaria 8.77.1-alpha.0 mantiene el mismo límite.
- **No se degrada el compilador del proyecto.** `npm run build` sigue comprobando los tipos con TypeScript 7.1.2. TypeScript 6.0.3 solo lo carga el analizador desde `lint/node_modules`, leyendo el mismo `tsconfig.json`.
- **ESLint 9 está fuera de soporte** según su aviso de npm (`This version is no longer supported`). Es la última línea que admite `jsx-a11y`. Se revisará en cuanto ese complemento publique compatibilidad con ESLint 10.
- `scripts/dependencies.sh` ejecuta `npm --prefix lint audit` y `node lint/outdated.mjs`. Este último sustituye a `npm outdated` en `lint/`: falla si cualquier otro paquete tiene una versión más nueva o si `eslint`, `@eslint/js` o `typescript` no están en la última revisión de su línea (9.39.x, 6.0.x), y muestra las tres retenciones con su motivo en cada ejecución.

## Alternativas

- Instalar con `--legacy-peer-deps` o `--force` en la raíz: descartado, deja un árbol declarado incorrecto y el analizador falla al cargar TypeScript 7.
- Bajar el proyecto a TypeScript 6: descartado, degrada el compilador.
- Reglas sin información de tipos: descartado, pierde `strictTypeChecked` y `switch-exhaustiveness-check`.
- ESLint 10 sin `jsx-a11y`: descartado, la accesibilidad es un requisito del producto.

## Consecuencias

- Un tercer lockfile npm (`lint/package-lock.json`) y un paso más de instalación en CI.
- El analizador y el compilador pueden discrepar en casos límite entre TypeScript 6 y 7; manda el compilador (`npm run build`).

## Pruebas

`npm run lint`, `npm run build`, `npm test`, `node lint/outdated.mjs`, `npm --prefix lint audit`.
