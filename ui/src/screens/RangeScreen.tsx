import { Lines } from "../components/Lines";
import { ScreenTitle } from "../components/ScreenTitle";
import { useMessages } from "../i18n/I18nProvider";
import type { ScreenOf } from "../ipc/types";
import type { Send } from "../state/useController";
import type { Form, RangeChecks } from "../state/useForms";
import { useCoreText } from "../components/coreText";

/** Orden en que se pintan las comprobaciones. */
const CHECKS = [
  "boundaries",
  "participants",
  "warnings",
] as const satisfies readonly (keyof RangeChecks)[];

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
  const core = useCoreText();
  const { checks } = form.value;
  const toggle = (name: keyof RangeChecks, checked: boolean) =>
    form.set((old) => ({ checks: { ...old.checks, [name]: checked } }));
  return (
    <>
      <ScreenTitle>{t.title}</ScreenTitle>
      <Lines lines={screen.lines} />
      {screen.warnings.map((warning) => (
        <p className="warning" key={warning}>
          {core.warning(warning)}
        </p>
      ))}
      <p>{t.note}</p>
      {CHECKS.map((name) => (
        <label className="check" key={name}>
          <input
            type="checkbox"
            checked={checks[name]}
            onChange={(e) => toggle(name, e.target.checked)}
          />
          {t.checks[name]}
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
          disabled={!CHECKS.every((name) => checks[name])}
          onClick={() => send({ type: "accept_range", ...checks })}
        >
          {t.accept}
        </button>
      </div>
    </>
  );
}
