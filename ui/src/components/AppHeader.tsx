import { useFormat, useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { Mode } from "../ipc/types";
import { LanguageSelect } from "./LanguageSelect";

/** Cabecera fija: identidad, modo, idioma, tamaño del texto, bloqueo y pánico. */
export function AppHeader({
  mode,
  locked,
  largeText,
  zoomPercent,
  onZoom,
  onHome,
  onLock,
  onPanic,
}: {
  mode: Mode | null;
  locked: boolean;
  largeText: boolean;
  /** Tamaño al que pasaría el texto, en porcentaje. */
  zoomPercent: number;
  onZoom: () => void;
  onHome: () => void;
  onLock: () => void;
  onPanic: () => void;
}) {
  const t = useMessages().app;
  const format = useFormat();
  return (
    <header>
      <button className="brand" onClick={onHome} aria-label={t.homeLabel}>
        <Rich
          text={t.brand}
          slots={{ accent: (text) => <span>{text}</span> }}
        />
      </button>
      <span>{mode ? t.taglines[mode] : t.motto}</span>
      <div className="header-actions">
        <LanguageSelect />
        <button onClick={onZoom}>
          {format.text(largeText ? t.zoomOut : t.zoomIn, {
            percent: format.integer(zoomPercent),
          })}
        </button>
        <span>{locked ? t.locked : t.unlocked}</span>
        {!locked && <button onClick={onLock}>{t.lock}</button>}
        <button onClick={onHome}>{t.leaveMode}</button>
        <button className="danger" onClick={onPanic}>
          {t.panic}
        </button>
      </div>
    </header>
  );
}
