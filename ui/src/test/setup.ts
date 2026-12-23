import { afterEach, vi } from "vitest";
import { cleanup, configure, getConfig } from "@testing-library/react";
// El núcleo simulado se registra antes de cargar cualquier módulo de prueba.
import { idle } from "./harness";

afterEach(cleanup);
// Un reloj ficticio no sobrevive a su prueba, aunque esta falle.
afterEach(() => {
  vi.useRealTimers();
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
// jsdom no implementa el diálogo modal: basta con el atributo `open`.
HTMLDialogElement.prototype.showModal = function () {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function () {
  this.removeAttribute("open");
};
// jsdom tampoco implementa el lienzo y lo dice en la salida cada vez que se
// le pide un contexto (lo hacen el lector de códigos y la comprobación de
// accesibilidad). Aquí no hay contexto, como en un motor sin aceleración: las
// pruebas del lector ponen el suyo.
HTMLCanvasElement.prototype.getContext = () => null;
