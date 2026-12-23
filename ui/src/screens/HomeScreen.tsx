import { useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { Mode } from "../ipc/types";
import type { Send } from "../state/useController";

const MODES: readonly Mode[] = ["source", "viewer"];

/** Entrada: elegir modo o probar el ejemplo ficticio. */
export function HomeScreen({ send }: { send: Send }) {
  const t = useMessages().home;
  return (
    <section className="hero">
      <p className="eyebrow">{t.eyebrow}</p>
      <h1>
        <Rich text={t.title} slots={{ break: <br /> }} />
      </h1>
      <p>{t.intro}</p>
      <div className="mode-grid">
        {MODES.map((mode) => (
          <button
            key={mode}
            aria-label={t[mode].title}
            onClick={() => send({ type: "select_mode", mode })}
          >
            <strong>{t[mode].title}</strong>
            <span>{t[mode].detail}</span>
          </button>
        ))}
      </div>
      <button className="primary" onClick={() => send({ type: "demo" })}>
        {t.demo}
      </button>
      <p className="muted">{t.promise}</p>
    </section>
  );
}
