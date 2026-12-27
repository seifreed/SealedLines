import { afterEach, vi } from "vitest";
import { cleanup, configure, getConfig } from "@testing-library/react";
// El núcleo simulado se registra antes de cargar cualquier módulo de prueba.
import { idle } from "./harness";

afterEach(cleanup);
// Un reloj ficticio no sobrevive a su prueba, aunque esta falle.
afterEach(() => {
  vi.useRealTimers();
});
// Una lista sin `key` es un defecto que no se ve: React mezclaría el estado
// de dos filas al cambiar la lista y solo lo dice en la consola. Aquí hace
// fallar a la prueba que la pinta.
const unkeyed: string[] = [];
const consoleError = console.error.bind(console);
console.error = (...said: unknown[]) => {
  const [first] = said;
  if (typeof first === "string" && first.includes('unique "key" prop'))
    unkeyed.push(first);
  consoleError(...said);
};
afterEach(() => {
  expect(unkeyed.splice(0)).toEqual([]);
});
// Un runner lento tarda más de un segundo, el valor por omisión, en pintar.
configure({ asyncUtilTimeout: 5000 });
// Un gesto del teclado ficticio no termina hasta que la pantalla vuelve a
// admitir gestos. Sin esto termina con un `setTimeout(0)` mientras React pinta
// con `setImmediate`: cuál llega antes depende de la carga de la máquina, y el
// gesto siguiente podía encontrar los controles aún deshabilitados por la
// acción anterior y perderse.
const library = getConfig();
configure({
  asyncWrapper: async (callback: () => unknown): Promise<unknown> => {
    const result: unknown = await library.asyncWrapper(callback);
    await idle();
    return result;
  },
});
// jsdom no implementa el diálogo modal. Aquí hace lo que se ve desde fuera:
// se abre y el foco entra en él, en su primer control o, si no tiene ninguno,
// fuera de quien lo abrió. Cerrarlo no devuelve el foco a nadie: eso es cosa
// de `Modal`, y sus pruebas lo comprobarían en falso si lo hiciera el doble.
const FOCUSABLE = "button, input, select, textarea, [tabindex]";
HTMLDialogElement.prototype.showModal = function () {
  this.setAttribute("open", "");
  const first = this.querySelector<HTMLElement>(FOCUSABLE);
  const opener = document.activeElement;
  if (first) first.focus();
  else if (opener instanceof HTMLElement) opener.blur();
};
HTMLDialogElement.prototype.close = function () {
  this.removeAttribute("open");
};
// jsdom tampoco implementa el lienzo y lo dice en la salida cada vez que se
// le pide un contexto (lo hacen el lector de códigos y la comprobación de
// accesibilidad). Aquí no hay contexto, como en un motor sin aceleración: las
// pruebas del lector ponen el suyo.
HTMLCanvasElement.prototype.getContext = () => null;
