import { ScreenTitle } from "../components/ScreenTitle";
import { Lines } from "../components/Lines";
import { useFormat, useMessages } from "../i18n/I18nProvider";
import type { Limits, ScreenOf } from "../ipc/types";
import { clip, pos } from "../lib/format";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/**
 * Borrador: ninguna posición llega marcada; se elige qué compartir. Si falta
 * el rótulo o la selección, lo dice el núcleo al revisar.
 */
export function DraftScreen({
  screen,
  limits,
  recipient,
  selection,
  send,
}: {
  screen: ScreenOf<"draft">;
  limits: Limits;
  /** La etiqueta: se conserva mientras se revisa la entrega de este borrador. */
  recipient: Form<"recipient">;
  /** Lo marcado para compartir: se descarta al salir del borrador. */
  selection: Form<"draft">;
  send: Send;
}) {
  const t = useMessages().draft;
  const format = useFormat();
  const { label } = recipient.value;
  const { slots } = selection.value;
  const toggle = (position: number, checked: boolean) =>
    selection.set((old) => ({
      slots: checked
        ? [...old.slots, position].sort((a, b) => a - b)
        : old.slots.filter((slot) => slot !== position),
    }));
  return (
    <>
      <p className="eyebrow">{t.eyebrow}</p>
      <ScreenTitle>{t.title}</ScreenTitle>
      <label>
        {t.label}
        <input
          value={label}
          onChange={(e) =>
            recipient.set({
              label: clip(e.target.value, limits.label_max_chars),
            })
          }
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
            {format.text(t.share, { position: pos(line.position) })}
          </label>
        ))}
      </div>
      <p>
        {format.plural(t.count, screen.lines.length, {
          chosen: format.integer(slots.length),
        })}
      </p>
      <div className="actions">
        <button onClick={() => send({ type: "discard" })}>{t.discard}</button>
        <button
          className="primary"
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
