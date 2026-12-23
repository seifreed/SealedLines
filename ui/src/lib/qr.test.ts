import { QUIET, modulePath } from "./qr";

it("QR: un módulo oscuro aislado se dibuja desplazado por el margen claro", () => {
  // 0x80: solo el primer bit, el módulo de la esquina superior izquierda.
  expect(modulePath(1, btoa("\x80"))).toBe(`M${QUIET} ${QUIET}h1v1h-1z`);
  expect(modulePath(1, btoa("\0"))).toBe("");
});
