import { useCallback, useState } from "react";
import type { Screen } from "../ipc/types";
import { useConfirm } from "./useConfirm";

/** Diálogos de protección que se abren desde la cabecera o los expedientes. */
export type Panel = "panic" | "duress";

/**
 * Diálogos abiertos: una confirmación pendiente o un panel de protección.
 * Ninguno sobrevive a un cambio de pantalla ni a un cambio de bloqueo: lo que
 * se preguntaba o se escribía era de la vista anterior. Es el único sitio que
 * los cierra por lo que proyecta el núcleo; quien los pinta no vuelve a mirar.
 */
export function useDialogs(screen: Screen["type"], locked: boolean) {
  const { pending, ask, cancel } = useConfirm();
  const [panel, setPanel] = useState<Panel | null>(null);
  const closePanel = useCallback(() => {
    setPanel(null);
  }, []);
  const close = useCallback(() => {
    cancel();
    setPanel(null);
  }, [cancel]);
  // Se cierran durante el propio render, antes de pintar la pantalla nueva.
  const [shown, setShown] = useState({ screen, locked });
  if (shown.screen !== screen || shown.locked !== locked) {
    setShown({ screen, locked });
    close();
  }
  return {
    confirm: pending,
    ask,
    cancelConfirm: cancel,
    panel,
    /** Hay un diálogo abierto. */
    open: pending !== null || panel !== null,
    openPanel: setPanel,
    closePanel,
    close,
  };
}
export type Dialogs = ReturnType<typeof useDialogs>;
