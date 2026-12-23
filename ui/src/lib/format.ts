/** Posición de un mensaje con dos cifras: 3 se pinta como «03». */
export const pos = (position: number): string =>
  String(position).padStart(2, "0");

const INVISIBLE = /[\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g;

/** Sustituye cada carácter invisible por su código, como «[U+200B]». */
export function revealInvisible(text: string): string {
  return text.replace(INVISIBLE, (character) => {
    const code = character.codePointAt(0) ?? 0;
    return `[U+${code.toString(16).toUpperCase().padStart(4, "0")}]`;
  });
}
