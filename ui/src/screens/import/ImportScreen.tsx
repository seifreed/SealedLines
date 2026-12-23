import { Pager } from "../../components/Pager";
import { useMessages } from "../../i18n/I18nProvider";
import type { ScreenOf } from "../../ipc/types";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";
import { DateOrderQuestion } from "./DateOrderQuestion";
import { ImportRow } from "./ImportRow";
import { RangeForm } from "./RangeForm";

/** Revisión del archivo en memoria antes de fijar el tramo. */
export function ImportScreen({
  screen,
  form,
  send,
}: {
  screen: ScreenOf<"import">;
  form: Form<"import">;
  send: Send;
}) {
  const t = useMessages().review;
  const { query } = form.value;
  const order = screen.date_order;
  return (
    <>
      <p className="eyebrow">{t.eyebrow}</p>
      <h1>{t.title}</h1>
      <p>{t.summary(screen.total, t.sources[screen.profile])}</p>
      {screen.date_question && (
        <DateOrderQuestion
          question={screen.date_question}
          order={order}
          send={send}
        />
      )}
      {order && !screen.date_by_person && <p>{t.dateOrder[order]}</p>}
      <form
        className="actions"
        onSubmit={(e) => {
          e.preventDefault();
          send({ type: "review_page", page: 0, query });
        }}
      >
        <label>
          {t.search}
          <input
            value={query}
            onChange={(e) => form.set({ query: e.target.value })}
            spellCheck={false}
          />
        </label>
        <button>{t.searchSubmit}</button>
      </form>
      <ol className="import-records">
        {screen.rows.map((row) => (
          <ImportRow
            key={row.record}
            row={row}
            profile={screen.profile}
            send={send}
          />
        ))}
      </ol>
      <Pager
        page={screen.page}
        count={screen.rows.length}
        previous={t.previous}
        next={t.next}
        onPage={(page) => send({ type: "review_page", page, query })}
      />
      <RangeForm
        total={screen.total}
        enabled={order !== null}
        form={form}
        send={send}
      />
      <button onClick={() => send({ type: "discard" })}>{t.cancel}</button>
    </>
  );
}
