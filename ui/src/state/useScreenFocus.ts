import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { Screen } from "../ipc/types";

interface FocusOptions {
  /** La pantalla que pide el núcleo. */
  screen: Screen["type"];
  /** Hay una acción en curso: los controles de la pantalla están deshabilitados. */
  busy: boolean;
  /** La vista está cubierta: la pantalla no está en el documento. */
  covered: boolean;
  /** Hay un diálogo abierto: el foco es suyo. */
  dialog: boolean;
}

const lostFocus = () =>
  document.activeElement === null || document.activeElement === document.body;

/** Devuelve el foco al control que lo tenía; si ya no puede, al título. */
function giveBack(held: Element | null, title: HTMLElement | null) {
  if (!held || !lostFocus()) return;
  if (held instanceof HTMLElement && held.isConnected) held.focus();
  if (lostFocus()) title?.focus();
}

/**
 * Gestión del foco de la pantalla. Al cambiar de pantalla lo lleva a su título
 * (`h1`), que un lector de pantalla anuncia. En una actualización de la misma
 * pantalla no lo mueve: solo lo devuelve al control que lo tenía si el navegador
 * se lo quitó al deshabilitarlo durante la acción. Con un diálogo abierto o la
 * vista cubierta espera a que se cierren. La cubierta retira la pantalla del
 * documento y con ella el control que tuviera el foco: al descubrir, la
 * pantalla se vuelve a pintar entera y el foco va a su título, como al llegar.
 */
export function useScreenFocus({
  screen,
  busy,
  covered,
  dialog,
}: FocusOptions): RefObject<HTMLElement | null> {
  const main = useRef<HTMLElement>(null);
  const shown = useRef(screen);
  const held = useRef<Element | null>(null);
  /** La pantalla se ha retirado del documento desde la última vez que tuvo el foco. */
  const removed = useRef(false);
  // Antes de pintar: el navegador aún no ha retirado el foco del control.
  useLayoutEffect(() => {
    if (busy) held.current = document.activeElement;
  }, [busy]);
  useEffect(() => {
    if (covered) removed.current = true;
    if (busy || covered || dialog) return;
    const title = main.current?.querySelector("h1") ?? null;
    const previous = held.current;
    held.current = null;
    if (shown.current === screen && !removed.current) {
      giveBack(previous, title);
      return;
    }
    shown.current = screen;
    removed.current = false;
    title?.focus();
  }, [screen, busy, covered, dialog]);
  return main;
}
