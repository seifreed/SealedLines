// Tipos de la medida de arquitectura; este módulo no contiene código.

/**
 * Resultado de una medida: cada hallazgo es un incumplimiento. Cumple si no hay ninguno.
 * @typedef {object} Measure
 * @property {string} criterion Criterio de la decisión 0018 al que pertenece (`C1`…`C10`).
 * @property {string} name Qué se mide.
 * @property {string[]} findings Incumplimientos, uno por línea del informe.
 */

/**
 * Dependencia que declara un paquete, según `cargo metadata`.
 * @typedef {object} Dependency
 * @property {string} name Nombre real del paquete, aunque el manifiesto lo renombre.
 * @property {string | null} kind `null` (normal), `"dev"` o `"build"`.
 * @property {string[]} features Características que activa.
 * @property {string | null} source Registro u origen; `null` si es una ruta local.
 */

/**
 * Objetivo de compilación de un paquete, según `cargo metadata`.
 * @typedef {object} Target
 * @property {string} name
 * @property {string[]} kinds `lib`, `bin`, `test`, `example`, `custom-build`…
 * @property {boolean} test Si `cargo test` lo compila y ejecuta como pruebas.
 * @property {string} source Archivo raíz, relativo a la raíz del área de trabajo y con `/`.
 */

/**
 * Paquete del área de trabajo, según `cargo metadata --no-deps`.
 * @typedef {object} Package
 * @property {string} name
 * @property {string} directory Carpeta del manifiesto, relativa a la raíz y con `/`.
 * @property {Dependency[]} dependencies
 * @property {string[]} defaults Características que el paquete activa por omisión.
 * @property {Target[]} targets
 */

/**
 * Huellas de los contratos congelados.
 * @typedef {object} Contracts
 * @property {string} manifest Texto del manifiesto versionado.
 * @property {ReadonlyMap<string, string>} actual SHA-256 de cada archivo presente.
 */

/**
 * Fuente Swift de la aplicación de iOS.
 * @typedef {object} SwiftSource
 * @property {string} path Ruta relativa a la raíz del repositorio y con `/`.
 * @property {string} text
 */

/**
 * Lo que una fuente Swift importa, declara y usa, fuera de comentarios y literales de texto.
 * @typedef {object} SwiftFacts
 * @property {string[]} imports Módulos importados.
 * @property {string[]} types Tipos declarados, a cualquier profundidad.
 * @property {string[]} globals Funciones y variables declaradas fuera de todo tipo.
 * @property {string[]} members Miembros declarados directamente en un tipo; no las variables locales.
 * @property {string[]} extended Miembros declarados directamente en una extensión.
 * @property {string[]} names Nombres usados sin un punto delante, o tras el nombre del módulo.
 * @property {string[]} dotted Nombres usados tras un punto.
 * @property {string[]} generics Parámetros genéricos que declara la fuente.
 * @property {string[]} called Nombres sin punto delante a los que sigue un paréntesis: lo que se
 *   llama como una función o se construye.
 * @property {string[]} bound Nombres que la fuente da a algo suyo: lo que declara con `let`, `var`
 *   o `func` en cualquier parte, sus parámetros y los de sus cierres y bucles.
 */

/**
 * Todo lo que las medidas necesitan, ya leído: ninguna toca el disco ni lanza procesos.
 * @typedef {object} Inputs
 * @property {Package[]} packages Paquetes del área de trabajo.
 * @property {string[]} testFiles Archivos `tests/*.rs` de esos paquetes, relativos a la raíz.
 * @property {Contracts} contracts
 * @property {SwiftSource[]} swift Fuentes de la aplicación de iOS.
 */

export {};
