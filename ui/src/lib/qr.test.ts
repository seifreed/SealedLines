import { QUIET, modulePath } from "./qr";

it("QR: un módulo oscuro aislado se dibuja desplazado por el margen claro", () => {
  // 0x80: solo el primer bit, el módulo de la esquina superior izquierda.
  expect(modulePath(1, btoa("\x80"))).toBe(`M${QUIET} ${QUIET}h1v1h-1z`);
  expect(modulePath(1, btoa("\0"))).toBe("");
});

it("QR: un tramo horizontal es un solo rectángulo y no pasa del final de su fila", () => {
  // Fila 0 entera: tres módulos seguidos (bits 0 a 2).
  expect(modulePath(3, btoa("\xe0\0"))).toBe(`M${QUIET} ${QUIET}h3v1h-3z`);
  // El último módulo de una fila y el primero de la siguiente (bits 1 y 2 de
  // una matriz de lado 2) no se tocan: son dos rectángulos, no uno de dos.
  expect(modulePath(2, btoa("\x60"))).toBe(
    `M${QUIET + 1} ${QUIET}h1v1h-1zM${QUIET} ${QUIET + 1}h1v1h-1z`,
  );
  // Dos tramos en la misma fila, separados por un módulo claro (bits 0 y 2).
  expect(modulePath(3, btoa("\xa0\0"))).toBe(
    `M${QUIET} ${QUIET}h1v1h-1zM${QUIET + 2} ${QUIET}h1v1h-1z`,
  );
});

it("QR: cada módulo es su bit y lo que sobra del último byte no se dibuja", () => {
  // Bit 7 del primer byte: el módulo (1, 2) de una matriz de lado 3, y solo él.
  expect(modulePath(3, btoa("\x01\0"))).toBe(
    `M${QUIET + 1} ${QUIET + 2}h1v1h-1z`,
  );
  // Un byte entero a uno para una matriz de un módulo: los otros siete bits
  // son relleno, no una fila más.
  expect(modulePath(1, btoa("\xff"))).toBe(`M${QUIET} ${QUIET}h1v1h-1z`);
  expect(modulePath(2, btoa("\xff"))).toBe(
    `M${QUIET} ${QUIET}h2v1h-2zM${QUIET} ${QUIET + 1}h2v1h-2z`,
  );
});
