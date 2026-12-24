import { useId } from "react";
import { ScreenTitle } from "../components/ScreenTitle";
import { useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { Mode } from "../ipc/types";
import type { Send } from "../state/useController";
import { openDemo } from "./demoAction";

const MODES: readonly Mode[] = ["source", "viewer"];

/** Entrada: elegir modo o probar el ejemplo ficticio. */
export function HomeScreen({ send }: { send: Send }) {
  const messages = useMessages();
  const t = messages.home;
  const id = useId();
  return (
    <section className="hero">
      <p className="eyebrow">{t.eyebrow}</p>
      <ScreenTitle>
        <Rich text={t.title} slots={{ break: <br /> }} />
      </ScreenTitle>
      <p>{t.intro}</p>
      <div className="mode-grid">
        {MODES.map((mode) => (
          <button
            key={mode}
            aria-labelledby={`${id}-${mode}-title`}
            aria-describedby={`${id}-${mode}-detail`}
            onClick={() => send({ type: "select_mode", mode })}
          >
            <strong id={`${id}-${mode}-title`}>{t[mode].title}</strong>
            <span id={`${id}-${mode}-detail`}>{t[mode].detail}</span>
          </button>
        ))}
      </div>
      <button
        className="primary"
        onClick={() => send(openDemo(messages.demo.conversation))}
      >
        {t.demo}
      </button>
      <p className="muted">{t.promise}</p>
    </section>
  );
}
