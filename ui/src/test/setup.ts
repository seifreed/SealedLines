import { afterEach, vi } from "vitest";
import { cleanup, configure } from "@testing-library/react";
// El núcleo simulado se registra antes de cargar cualquier módulo de prueba.
import "./harness";

afterEach(cleanup);
// Un reloj ficticio no sobrevive a su prueba, aunque esta falle.
afterEach(() => {
  vi.useRealTimers();
});
// Un runner lento tarda más de un segundo, el valor por omisión, en pintar.
configure({ asyncUtilTimeout: 5000 });
// jsdom no implementa el diálogo modal: basta con el atributo `open`.
HTMLDialogElement.prototype.showModal = function () {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function () {
  this.removeAttribute("open");
};
