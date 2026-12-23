import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";
// El núcleo simulado se registra antes de cargar cualquier módulo de prueba.
import "./harness";

afterEach(cleanup);
// jsdom no implementa el diálogo modal: basta con el atributo `open`.
HTMLDialogElement.prototype.showModal = function () {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function () {
  this.removeAttribute("open");
};
