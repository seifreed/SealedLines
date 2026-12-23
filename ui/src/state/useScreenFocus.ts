import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { Screen } from "../ipc/types";

interface FocusOptions {
  /** La pantalla que pide el núcleo. */
  screen: Screen["type"];
  /** Hay una acción en curso: los controles de la pantalla están deshabilitados. */
  busy: boolean;
  /** Hay un diálogo abierto o la vista está cubierta: el foco no se mueve. */
  blocked: boolean;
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
 * vista cubierta espera a que se cierren.
 */
export function useScreenFocus({
  screen,
  busy,
  blocked,
}: FocusOptions): RefObject<HTMLElement | null> {
  const main = useRef<HTMLElement>(null);
  const shown = useRef(screen);
  const held = useRef<Element | null>(null);
  // Antes de pintar: el navegador aún no ha retirado el foco del control.
  useLayoutEffect(() => {
    if (busy) held.current = document.activeElement;
  }, [busy]);
  useEffect(() => {
    if (busy || blocked) return;
    const title = main.current?.querySelector("h1") ?? null;
    const previous = held.current;
    held.current = null;
    if (shown.current === screen) {
      giveBack(previous, title);
      return;
    }
    shown.current = screen;
    title?.focus();
  }, [screen, busy, blocked]);
  return main;
}
