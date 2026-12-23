import { Lines } from "../components/Lines";
import { useMessages } from "../i18n/I18nProvider";
import type { ScreenOf } from "../ipc/types";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/** Interpretación del tramo elegido: se acepta marcando las tres comprobaciones. */
export function RangeScreen({
  screen,
  form,
  send,
}: {
  screen: ScreenOf<"range">;
  form: Form<"range">;
  send: Send;
}) {
  const t = useMessages().range;
  const { checks } = form.value;
  const toggle = (index: number, checked: boolean) =>
    form.set((old) => ({
      checks: old.checks.map((value, i) => (i === index ? checked : value)),
    }));
  return (
    <>
      <h1>{t.title}</h1>
      <Lines lines={screen.lines} />
      {screen.warnings.map((warning) => (
        <p className="warning" key={warning}>
          {warning}
        </p>
      ))}
      <p>{t.note}</p>
      {t.checks.map((text, index) => (
        <label className="check" key={text}>
          <input
            type="checkbox"
            checked={checks[index] ?? false}
            onChange={(e) => toggle(index, e.target.checked)}
          />
          {text}
        </label>
      ))}
      <div className="actions">
        <button
          onClick={() => send({ type: "review_page", page: 0, query: "" })}
        >
          {t.change}
        </button>
        <button
          className="primary"
          disabled={!checks.every(Boolean)}
          onClick={() =>
            send({
              type: "accept_range",
              boundaries: checks[0] ?? false,
              participants: checks[1] ?? false,
              warnings: checks[2] ?? false,
            })
          }
        >
          {t.accept}
        </button>
      </div>
    </>
  );
}
