import { useCallback, useEffect, useRef, useState } from "react";
import { subscribe } from "../ipc/events";
import type { Act } from "./useController";

/** Separación mínima entre dos señales de actividad enviadas al núcleo. */
const ACTIVITY_MS = 15000;

interface PrivacyOptions {
  act: Act;
  /** El núcleo avisa de que ha bloqueado el almacén. */
  onLock: () => void;
  /** Hay que retirar los diálogos abiertos: bloqueo o pérdida de foco. */
  onHide: () => void;
}

/**
 * Cubierta de privacidad. La vista se cubre al perder el foco o cuando lo pide
 * el núcleo, y solo se descubre después de que el núcleo responda. También
 * avisa al núcleo de la actividad real del usuario para el bloqueo por
 * inactividad.
 */
export function usePrivacy({ act, onLock, onHide }: PrivacyOptions) {
  const [covered, setCovered] = useState(false);
  const lastActivity = useRef(0);

  const uncover = useCallback(() => {
    void act({ type: "status" }).then((ok) => {
      if (ok) setCovered(false);
    });
  }, [act]);

  useEffect(() => {
    const cover = () => {
      setCovered(true);
    };
    const blur = () => {
      cover();
      onHide();
    };
    const signalActivity = (event: Event) => {
      const idle = Date.now() - lastActivity.current > ACTIVITY_MS;
      if (!event.isTrusted || !document.hasFocus() || !idle) return;
      lastActivity.current = Date.now();
      // De fondo, por el controlador: si no llega a enviarse, se reintenta
      // con el siguiente gesto en lugar de esperar otro intervalo.
      void act({ type: "interact" }, true).then((sent) => {
        if (!sent) lastActivity.current = 0;
      });
    };
    const stopLock = subscribe("privacy-lock", () => {
      onLock();
      onHide();
    });
    const stopCover = subscribe("privacy-cover", cover);
    const stopFocus = subscribe("privacy-focus", uncover);
    window.addEventListener("blur", blur);
    window.addEventListener("focus", uncover);
    window.addEventListener("pointerdown", signalActivity);
    window.addEventListener("keydown", signalActivity);
    return () => {
      stopLock();
      stopCover();
      stopFocus();
      window.removeEventListener("blur", blur);
      window.removeEventListener("focus", uncover);
      window.removeEventListener("pointerdown", signalActivity);
      window.removeEventListener("keydown", signalActivity);
    };
  }, [act, onLock, onHide, uncover]);

  return { covered, uncover };
}
