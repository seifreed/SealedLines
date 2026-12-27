/**
 * Primer grupo capturado por un patrón; falla con un mensaje claro si no hay coincidencia.
 * @param {RegExp} pattern Patrón con al menos un grupo.
 * @param {string} text Texto donde se busca.
 * @param {string} what Qué se esperaba encontrar, para el mensaje de error.
 * @returns {string} Contenido del primer grupo.
 */
export function firstGroup(pattern, text, what) {
  const value = pattern.exec(text)?.[1];
  if (value === undefined) throw new Error(`No se encontró ${what}`);
  return value;
}

/**
 * Destino de compilación que declara `rustc -vV`.
 * @param {string} verbose Salida de `rustc -vV`.
 * @returns {string} Tripleta del destino.
 */
export const hostOf = (verbose) =>
  firstGroup(/^host: (.+)$/m, verbose, "el destino en rustc -vV");

/**
 * Versión que declara `rustc -vV`.
 * @param {string} verbose Salida de `rustc -vV`.
 * @returns {string} Versión del compilador.
 */
export const releaseOf = (verbose) =>
  firstGroup(/^release: (.+)$/m, verbose, "la versión en rustc -vV");

/**
 * Cuenta y repositorio de una URL de GitHub.
 * @param {string} repository URL del repositorio.
 * @returns {string} `cuenta/repositorio`, sin `.git`.
 */
export const repositorySlug = (repository) =>
  firstGroup(
    /github\.com\/([^/]+\/[^/]+?)(?:\.git)?$/,
    repository,
    "el repositorio de GitHub del proyecto",
  );

/**
 * Huellas publicadas por crates.io: Cargo.lock guarda el SHA-256 de cada `.crate`.
 * @param {string} lock Contenido de `Cargo.lock`.
 * @returns {Map<string, string | undefined>} SHA-256 por `nombre@versión`; sin valor en los
 *   paquetes locales.
 */
export const parseCrateChecksums = (lock) =>
  new Map(
    lock
      .split("[[package]]")
      .slice(1)
      .map((block) => {
        const name = firstGroup(
          /^name = "(.+)"$/m,
          block,
          "name en Cargo.lock",
        );
        const version = firstGroup(
          /^version = "(.+)"$/m,
          block,
          `version de ${name} en Cargo.lock`,
        );
        return [
          `${name}@${version}`,
          /^checksum = "([0-9a-f]{64})"$/m.exec(block)?.[1],
        ];
      }),
  );

/**
 * Huellas de una integridad SRI de `package-lock.json`.
 * @param {string | undefined} integrity Una o varias entradas `algoritmo-base64`.
 * @returns {{ alg: string, content: string }[]} Huellas CycloneDX en hexadecimal.
 */
export const sri = (integrity) =>
  (integrity ?? "").split(" ").flatMap((entry) => {
    const algorithm = /^sha(?:1|256|384|512)(?=-.+$)/.exec(entry)?.[0];
    if (!algorithm) return [];
    return {
      alg: `SHA-${algorithm.slice(3)}`,
      content: Buffer.from(
        entry.slice(algorithm.length + 1),
        "base64",
      ).toString("hex"),
    };
  });

/**
 * Expresiones antiguas de Cargo («MIT/Apache-2.0») en sintaxis SPDX.
 * @param {string} expression Expresión de licencia declarada.
 * @returns {string} Expresión SPDX.
 */
export const spdx = (expression) => expression.replace(/\s*\/\s*/g, " OR ");
