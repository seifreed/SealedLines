import { ScreenTitle } from "../components/ScreenTitle";
import { useFormat, useMessages } from "../i18n/I18nProvider";
import type { Limits, ScreenOf } from "../ipc/types";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/** Abre el almacén del modo elegido o lo crea si aún no existe. */
export function UnlockScreen({
  screen,
  limits,
  form,
  send,
}: {
  screen: ScreenOf<"unlock">;
  limits: Limits;
  form: Form<"unlock">;
  send: Send;
}) {
  const t = useMessages().unlock;
  const format = useFormat();
  const { phrase, confirmation } = form.value;
  const kind = screen.exists ? "existing" : "fresh";
  return (
    <section className="narrow">
      <p className="eyebrow">{t.eyebrow}</p>
      <ScreenTitle>{t.title[kind]}</ScreenTitle>
      <p>
        {format.text(t.advice, {
          minChars: limits.phrase_min_chars,
          maxBytes: limits.phrase_max_bytes,
        })}
      </p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          // Las frases se borran del formulario antes de salir hacia el núcleo.
          form.set({ phrase: "", confirmation: "" });
          send({
            type: "unlock",
            phrase,
            confirmation: screen.exists ? null : confirmation,
          });
        }}
      >
        <label>
          {t.phrase}
          <input
            type="password"
            value={phrase}
            onChange={(e) => form.set({ phrase: e.target.value })}
            autoComplete="off"
            spellCheck={false}
            minLength={limits.phrase_min_chars}
            required
          />
        </label>
        {!screen.exists && (
          <label>
            {t.confirmation}
            <input
              type="password"
              value={confirmation}
              onChange={(e) => form.set({ confirmation: e.target.value })}
              autoComplete="off"
              spellCheck={false}
              required
            />
          </label>
        )}
        <button className="primary">{t.submit[kind]}</button>
      </form>
    </section>
  );
}
