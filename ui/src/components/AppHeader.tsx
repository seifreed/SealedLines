import type { Mode } from "../ipc/types";

const TAGLINES: Record<Mode, string> = {
  source: "Preparar una entrega",
  viewer: "Comprobar una entrega",
};

/** Cabecera fija: identidad, modo, tamaño del texto, bloqueo y pánico. */
export function AppHeader({
  mode,
  locked,
  largeText,
  onZoom,
  onHome,
  onLock,
  onPanic,
}: {
  mode: Mode | null;
  locked: boolean;
  largeText: boolean;
  onZoom: () => void;
  onHome: () => void;
  onLock: () => void;
  onPanic: () => void;
}) {
  return (
    <header>
      <button
        className="brand"
        onClick={onHome}
        aria-label="SealedLines · ir al inicio"
      >
        Sealed<span>Lines</span>
      </button>
      <span>
        {mode
          ? TAGLINES[mode]
          : "Comparte un mensaje. Conserva el resto en privado."}
      </span>
      <div className="header-actions">
        <button onClick={onZoom}>
          {largeText ? "Volver al 100 %" : "Ampliar al 200 %"}
        </button>
        <span>{locked ? "Bloqueado" : "Almacén abierto"}</span>
        {!locked && <button onClick={onLock}>Bloquear</button>}
        <button onClick={onHome}>Salir del modo</button>
        <button className="danger" onClick={onPanic}>
          Borrado de pánico
        </button>
      </div>
    </header>
  );
}
