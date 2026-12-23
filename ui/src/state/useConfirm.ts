import { useCallback, useState } from "react";
import type { Action } from "../ipc/types";

/** Acción que espera una confirmación explícita antes de enviarse. */
export interface Confirmation {
  title: string;
  body: string;
  action: Action;
  /** Variante que muestra la salida como códigos en lugar de un archivo. */
  codes?: Action | undefined;
}

/** Confirmación pendiente: como mucho una, y solo la persona la resuelve. */
export function useConfirm() {
  const [pending, setPending] = useState<Confirmation | null>(null);
  const ask = useCallback((confirmation: Confirmation) => {
    setPending(confirmation);
  }, []);
  const cancel = useCallback(() => {
    setPending(null);
  }, []);
  return { pending, ask, cancel };
}
