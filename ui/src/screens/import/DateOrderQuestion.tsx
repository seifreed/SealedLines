import { useId } from "react";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { DateOrder } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** El archivo no permite saber qué número es el día: lo decide la persona. */
export function DateOrderQuestion({
  question,
  order,
  send,
}: {
  question: [number, number];
  order: DateOrder | null;
  send: Send;
}) {
  const t = useMessages().review.dateQuestion;
  const format = useFormat();
  const titleId = useId();
  // Las dos cifras de la fecha, tal como están en el archivo.
  const first = String(question[0]);
  const second = String(question[1]);
  return (
    <section className="date-order" aria-labelledby={titleId}>
      <h2 id={titleId}>{t.title}</h2>
      <p>{format.text(t.body, { first, second })}</p>
      <div className="actions">
        <button
          aria-pressed={order === "day_month"}
          onClick={() => send({ type: "set_date_order", day_first: true })}
        >
          {format.text(t.option, { day: first, month: second })}
        </button>
        <button
          aria-pressed={order === "month_day"}
          onClick={() => send({ type: "set_date_order", day_first: false })}
        >
          {format.text(t.option, { day: second, month: first })}
        </button>
      </div>
      {!order && <p className="warning">{t.pending}</p>}
    </section>
  );
}
