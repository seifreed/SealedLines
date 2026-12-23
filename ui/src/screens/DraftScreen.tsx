import { Lines } from "../components/Lines";
import { useMessages } from "../i18n/I18nProvider";
import type { ScreenOf } from "../ipc/types";
import { pos } from "../lib/format";
import { LABEL_MAX_CHARS, canPreviewDraft } from "../lib/rules";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/** Borrador: ninguna posición llega marcada; se elige qué compartir. */
export function DraftScreen({
  screen,
  form,
  send,
}: {
  screen: ScreenOf<"draft">;
  form: Form<"draft">;
  send: Send;
}) {
  const t = useMessages().draft;
  const { label, slots } = form.value;
  const toggle = (position: number, checked: boolean) =>
    form.set((old) => ({
      slots: checked
        ? [...old.slots, position].sort((a, b) => a - b)
        : old.slots.filter((slot) => slot !== position),
    }));
  return (
    <>
      <p className="eyebrow">{t.eyebrow}</p>
      <h1>{t.title}</h1>
      <label>
        {t.label}
        <input
          value={label}
          maxLength={LABEL_MAX_CHARS}
          onChange={(e) => form.set({ label: e.target.value })}
          placeholder={t.placeholder}
          autoComplete="off"
        />
      </label>
      <p>{t.labelNote}</p>
      <Lines lines={screen.lines} />
      <div className="selection">
        {screen.lines.map((line) => (
          <label className="check" key={line.position}>
            <input
              type="checkbox"
              checked={slots.includes(line.position)}
              onChange={(e) => toggle(line.position, e.target.checked)}
            />
            {t.share(pos(line.position))}
          </label>
        ))}
      </div>
      <p>{t.count(slots.length, screen.lines.length)}</p>
      <div className="actions">
        <button onClick={() => send({ type: "discard" })}>{t.discard}</button>
        <button
          className="primary"
          disabled={!canPreviewDraft(label, slots)}
          onClick={() =>
            send({ type: "preview_initial", label, slots: [...slots] })
          }
        >
          {t.preview}
        </button>
      </div>
    </>
  );
}
