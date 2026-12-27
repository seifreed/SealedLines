import { PhraseField } from "../components/PhraseField";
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
          minChars: format.integer(limits.phrase_min_chars),
          maxBytes: format.integer(limits.phrase_max_bytes),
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
        <PhraseField
          label={t.phrase}
          value={phrase}
          onChange={(value) => form.set({ phrase: value })}
          minLength={limits.phrase_min_chars}
        />
        {!screen.exists && (
          <PhraseField
            label={t.confirmation}
            value={confirmation}
            onChange={(value) => form.set({ confirmation: value })}
          />
        )}
        <button className="primary">{t.submit[kind]}</button>
      </form>
    </section>
  );
}
