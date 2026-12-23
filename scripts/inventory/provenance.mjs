// Proveedor declarado por el propio paquete: su primer autor o, si no declara
// ninguno, la cuenta que aloja su repositorio. Nunca se inventa.

/**
 * Nombre de una persona sin correo ni página.
 * @param {string | { name?: string } | undefined} text Autor como texto u objeto de npm.
 * @returns {string} Nombre, o cadena vacía si no consta.
 */
export const person = (text) =>
  (typeof text === "string" ? text : (text?.name ?? ""))
    .replace(/<[^>]*>|\([^)]*\)/g, "")
    .trim();

/**
 * Cuenta que aloja un repositorio.
 * @param {string | null | undefined} url URL del repositorio.
 * @returns {string | undefined} Primer segmento de la ruta, si la URL lo tiene.
 */
export const hostOwner = (url) =>
  /^(?:git\+)?(?:https?|git|ssh):\/\/(?:git@)?(?:www\.)?[^/]+\/([^/]+)\//.exec(
    `${url ?? ""}/`,
  )?.[1];

/**
 * Dirección web de un repositorio declarado con esquemas de Git.
 * @param {string | null | undefined} url URL del repositorio.
 * @returns {string} URL navegable, o cadena vacía.
 */
export const web = (url) =>
  (url ?? "")
    .replace(/^git\+/, "")
    .replace(/^git:\/\//, "https://")
    .replace(/^ssh:\/\/git@/, "https://")
    .replace(/\.git$/, "");

/**
 * Proveedor y autores de un componente según lo que declara su paquete.
 * @param {(string | { name?: string })[]} authors Autores declarados.
 * @param {string | null | undefined} repositoryUrl Repositorio declarado.
 * @returns {{ supplier?: { name: string, url?: string[] }, authors?: { name: string }[] }}
 *   Campos CycloneDX; se omiten los que no constan.
 */
export function provenance(authors, repositoryUrl) {
  const names = authors.map(person).filter(Boolean);
  const name = names[0] ?? hostOwner(repositoryUrl);
  const url = /^https?:\/\//.test(web(repositoryUrl))
    ? web(repositoryUrl)
    : null;
  return {
    ...(name ? { supplier: { name, ...(url ? { url: [url] } : {}) } } : {}),
    ...(names.length ? { authors: names.map((n) => ({ name: n })) } : {}),
  };
}

/**
 * Proveedor y autores del propio proyecto, con el correo de contacto que declara el
 * primer autor en Cargo.toml.
 * @param {{ authors: string[], repository: string }} root Paquete raíz de `cargo metadata`.
 * @returns {ReturnType<typeof provenance>} Campos CycloneDX del proyecto.
 */
export function projectIdentity(root) {
  const project = provenance(root.authors, root.repository);
  const contact = /<([^>]+@[^>]+)>/.exec(root.authors[0] ?? "")?.[1];
  if (!contact) return project;
  const [first, ...others] = project.authors;
  return {
    supplier: {
      ...project.supplier,
      contact: [{ name: project.supplier.name, email: contact }],
    },
    authors: [{ ...first, email: contact }, ...others],
  };
}
