import { useMessages } from "../i18n/I18nProvider";
import type { ScreenOf } from "../ipc/types";
import { PHRASE_MAX_BYTES, PHRASE_MIN_CHARS } from "../lib/rules";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/** Abre el almacén del modo elegido o lo crea si aún no existe. */
export function UnlockScreen({
  screen,
  form,
  send,
}: {
  screen: ScreenOf<"unlock">;
  form: Form<"unlock">;
  send: Send;
}) {
  const t = useMessages().unlock;
  const { phrase, confirmation } = form.value;
  const kind = screen.exists ? "existing" : "fresh";
  return (
    <section className="narrow">
      <p className="eyebrow">{t.eyebrow}</p>
      <h1>{t.title[kind]}</h1>
      <p>{t.advice(PHRASE_MIN_CHARS, PHRASE_MAX_BYTES)}</p>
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
            minLength={PHRASE_MIN_CHARS}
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
