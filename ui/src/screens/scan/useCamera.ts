import { useCallback, useEffect, useRef, useState } from "react";

/** Por qué no se puede usar la cámara, sin el texto del fallo. */
export type CameraFailure = "denied" | "missing" | "busy" | "unavailable";

const FAILURES: Record<string, CameraFailure> = {
  NotAllowedError: "denied",
  SecurityError: "denied",
  NotFoundError: "missing",
  OverconstrainedError: "missing",
  NotReadableError: "busy",
  AbortError: "busy",
};

/** Clasifica un fallo solo por su nombre: su texto no se muestra ni se registra. */
export function cameraFailure(error: unknown): CameraFailure {
  const name =
    typeof error === "object" && error !== null && "name" in error
      ? String(error.name)
      : "";
  return FAILURES[name] ?? "unavailable";
}

const CONSTRAINTS: MediaStreamConstraints = {
  audio: false,
  video: {
    facingMode: "environment",
    width: { ideal: 1280 },
    height: { ideal: 720 },
  },
};

function stop(stream: MediaStream | null): void {
  stream?.getTracks().forEach((track) => {
    track.stop();
  });
}

function canOpenCamera(): boolean {
  const devices = navigator.mediaDevices as MediaDevices | undefined;
  return typeof devices?.getUserMedia === "function";
}

/**
 * Cámara trasera conectada al vídeo `video` mientras la pantalla está montada. Se
 * suelta al desmontar, también si el permiso llega después, y si la cámara
 * deja de dar imagen por su cuenta. `fail` la da por perdida desde fuera,
 * cuando ya no se puede leer su imagen.
 */
export function useCamera() {
  const video = useRef<HTMLVideoElement>(null);
  const [failure, setFailure] = useState<CameraFailure | null>(null);
  const [ready, setReady] = useState(false);
  /** Cómo dar por perdida la cámara abierta; nada si no hay ninguna. */
  const lost = useRef<() => void>(() => undefined);
  useEffect(() => {
    let closed = false;
    // Se consulta tras cada espera: la pantalla puede haberse cerrado entretanto.
    const isClosed = () => closed;
    let stream: MediaStream | null = null;
    const release = () => {
      closed = true;
      stop(stream);
      stream = null;
      if (video.current) video.current.srcObject = null;
    };
    const lose = () => {
      release();
      setReady(false);
      setFailure("unavailable");
    };
    lost.current = lose;
    const open = async () => {
      if (!canOpenCamera()) {
        setFailure(cameraFailure(null));
        return;
      }
      try {
        const opened = await navigator.mediaDevices.getUserMedia(CONSTRAINTS);
        if (isClosed()) {
          // La pantalla se cerró mientras el sistema pedía permiso.
          stop(opened);
          return;
        }
        stream = opened;
        // La pista termina sola si la cámara se desenchufa o el sistema la
        // retira: detenerla aquí no lo provoca.
        for (const track of opened.getTracks())
          track.addEventListener("ended", lose, { once: true });
        if (video.current) {
          video.current.srcObject = opened;
          await video.current.play();
        }
        if (!isClosed()) setReady(true);
      } catch (error) {
        release();
        setFailure(cameraFailure(error));
      }
    };
    void open();
    return release;
  }, []);
  const fail = useCallback(() => {
    lost.current();
  }, []);
  return { video, failure, ready, fail };
}
