/**
 * Rechaza los argumentos que una orden no conoce: una opción mal escrita no debe ejecutarse
 * como si no estuviera. Escribe el motivo y el uso en la salida de error.
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @param {string[]} options Opciones que la orden admite.
 * @param {string} usage Cómo se usa la orden, para el mensaje.
 * @returns {boolean} Si hay algún argumento desconocido; la orden debe terminar con 2.
 */
export function rejects(args, options, usage) {
  const unknown = args.filter((arg) => !options.includes(arg));
  if (unknown.length === 0) return false;
  console.error(`Opción desconocida: ${unknown.join(" ")}. Uso: ${usage}`);
  return true;
}
