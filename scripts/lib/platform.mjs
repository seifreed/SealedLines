/**
 * Plataforma y arquitectura de una compilación, como figuran en su evidencia. `rebuild` compara
 * este texto con el que `package` deja en `artifacts/build.json`: ambos lo toman de aquí.
 * @param {string} [platform] Plataforma de Node; por omisión, la actual.
 * @param {string} [arch] Arquitectura de Node; por omisión, la actual.
 * @returns {string} Por ejemplo, `darwin-arm64`.
 */
export const platformTag = (platform = process.platform, arch = process.arch) =>
  `${platform}-${arch}`;
