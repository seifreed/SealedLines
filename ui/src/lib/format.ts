/** Posición de un mensaje con dos cifras: 3 se pinta como «03». */
export const pos = (position: number): string =>
  String(position).padStart(2, "0");
