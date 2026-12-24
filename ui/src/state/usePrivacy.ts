import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { subscribe } from "../ipc/events";
import type { Act, Refresh } from "./useController";

/** Separación mínima entre dos señales de actividad enviadas al núcleo. */
const ACTIVITY_MS = 15000;

interface PrivacyOptions {
  act: Act;
  refresh: Refresh;
  /** El núcleo avisa de que ha bloqueado el almacén. */
  onLock: () => void;
  /** Hay que retirar los diálogos abiertos: la vista se cubre o se bloquea. */
  onHide: () => void;
}

/**
 * Cubierta de privacidad. La vista se cubre al perder el foco o cuando lo pide
 * el núcleo, y solo se descubre después de que el núcleo responda, si desde
 * que se le preguntó no se ha vuelto a cubrir y la ventana conserva el foco.
 * También avisa al núcleo de la actividad real del usuario para el bloqueo
 * por inactividad.
 */
export function usePrivacy({ act, refresh, onLock, onHide }: PrivacyOptions) {
  const [covered, setCovered] = useState(false);
  /** Veces que se ha cubierto la vista. */
  const covers = useRef(0);
  const lastActivity = useRef(0);

  // En el acto: el contenido sale del documento antes de devolver el control,
  // no en el siguiente turno de React.
  const cover = useCallback(() => {
    covers.current++;
    flushSync(() => {
      setCovered(true);
      onHide();
    });
  }, [onHide]);

  // No se adelanta a una acción en curso: espera su respuesta y después
  // pregunta, para descubrir sobre lo que el núcleo diga entonces. La
  // respuesta puede tardar (un diálogo nativo abierto): si entretanto se ha
  // vuelto a cubrir, o la ventana ya no tiene el foco, no descubre nada; lo
  // hará la petición que llegue con el foco siguiente.
  const uncover = useCallback(() => {
    const asked = covers.current;
    void refresh().then((answered) => {
      const current = covers.current === asked && document.hasFocus();
      if (answered && current) setCovered(false);
    });
  }, [refresh]);

  useEffect(() => {
    const lock = () => {
      flushSync(() => {
        onLock();
        onHide();
      });
    };
    const signalActivity = (event: Event) => {
      const idle = Date.now() - lastActivity.current > ACTIVITY_MS;
      if (!event.isTrusted || !document.hasFocus() || !idle) return;
      lastActivity.current = Date.now();
      // Como consulta, por el controlador: si no llega a enviarse o se
      // cruza con una acción, se reintenta con el siguiente gesto en lugar
      // de esperar otro intervalo.
      void act({ type: "interact" }, "probe").then((sent) => {
        if (!sent) lastActivity.current = 0;
      });
    };
    const stopLock = subscribe("privacy-lock", lock);
    const stopCover = subscribe("privacy-cover", cover);
    const stopFocus = subscribe("privacy-focus", uncover);
    window.addEventListener("blur", cover);
    window.addEventListener("focus", uncover);
    window.addEventListener("pointerdown", signalActivity);
    window.addEventListener("keydown", signalActivity);
    return () => {
      stopLock();
      stopCover();
      stopFocus();
      window.removeEventListener("blur", cover);
      window.removeEventListener("focus", uncover);
      window.removeEventListener("pointerdown", signalActivity);
      window.removeEventListener("keydown", signalActivity);
    };
  }, [act, onLock, onHide, cover, uncover]);

  return { covered, uncover };
}
