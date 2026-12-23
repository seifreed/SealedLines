import { useCallback, useEffect, useState } from "react";
import { CodesScreen, ScanScreen } from "./Codes";
import { AppFooter } from "./components/AppFooter";
import { AppHeader } from "./components/AppHeader";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { CoveredView } from "./components/CoveredView";
import { ExposureReport } from "./components/ExposureReport";
import { Lines } from "./components/Lines";
import { Pager } from "./components/Pager";
import { pos, revealInvisible } from "./lib/format";
import { DuressDialog, PanicDialog } from "./Protection";
import { useConfirm } from "./state/useConfirm";
import { useController } from "./state/useController";
import { usePrivacy } from "./state/usePrivacy";
import { useZoom } from "./state/useZoom";
import { ImportHelp, SOURCES, hasImportHelp } from "./ImportHelp";
import type { Action, CaseView, Preview } from "./ipc/types";

export function App() {
  const controller = useController();
  const { view, busy, act, send, showError, showLocked } = controller;
  const zoom = useZoom(showError);
  const { pending: confirm, ask, cancel: cancelConfirm } = useConfirm();
  const [panel, setPanel] = useState<"panic" | "duress" | null>(null);
  const closeDialogs = useCallback(() => {
    cancelConfirm();
    setPanel(null);
  }, [cancelConfirm]);
  const { covered, uncover } = usePrivacy({
    act,
    onLock: showLocked,
    onHide: closeDialogs,
  });
  const [phrase, setPhrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [label, setLabel] = useState("");
  const [slots, setSlots] = useState<number[]>([]);
  const [start, setStart] = useState(1);
  const [end, setEnd] = useState(1);
  const [query, setQuery] = useState("");
  const [comparison, setComparison] = useState("");
  const [checks, setChecks] = useState([false, false, false]);
  const [all, setAll] = useState(false);
  const screen = view.screen;
  // Al cambiar de pantalla se descarta la selección durante el propio render:
  // en un efecto, el reinicio podía llegar después de una pulsación ya hecha.
  const [shown, setShown] = useState(screen.type);
  if (shown !== screen.type) {
    setShown(screen.type);
    setSlots([]);
    setChecks([false, false, false]);
    setAll(false);
    closeDialogs();
  }
  useEffect(() => {
    if (screen.type !== "import") setQuery("");
  }, [screen.type]);
  useEffect(() => {
    if (view.locked) {
      setPhrase("");
      setConfirmation("");
      setComparison("");
      setLabel("");
      setQuery("");
    }
  }, [view.locked, view.mode]);
  const codes = confirm?.codes;
  const confirmWith = (action: Action) => {
    cancelConfirm();
    send(action);
  };
  const askRequest = (title: string, body: string, position: number) =>
    ask({
      title,
      body: `${body} «Confirmar» guarda un archivo; también puedes mostrarla como códigos a la cámara de la fuente.`,
      action: { type: "request", position },
      codes: { type: "request", position, codes: true },
    });
  function caseScreen(c: CaseView) {
    const source = view.mode === "source";
    return (
      <>
        <div className="section-title">
          <div>
            <p className="eyebrow">
              {source
                ? "Solo tú · expediente de fuente"
                : "Lectura vinculada al recibo"}
            </p>
            <h2>{c.label ?? "Entrega conservada"}</h2>
          </div>
          <div className="actions">
            <button
              disabled={!source && c.comparison === "discrepancia"}
              onClick={() => send({ type: "choose_exchange" })}
            >
              {source ? "Abrir petición" : "Abrir ampliación"}
            </button>
            <button
              disabled={!source && c.comparison === "discrepancia"}
              onClick={() => send({ type: "scan_start" })}
            >
              Leer con la cámara
            </button>
          </div>
        </div>
        <details>
          <summary>Qué se ha comprobado</summary>
          <p>
            La firma vincula las posiciones visibles al tramo firmado por esta
            clave local. No acredita origen, autoría, fechas reales, veracidad
            ni autenticidad de WhatsApp.
          </p>
          <label>
            Identificador completo
            <textarea readOnly value={c.receipt_id} />
          </label>
          <p>
            Cotéjalo por otro canal de confianza. No se consulta ningún
            servicio.
          </p>
          <button
            onClick={() =>
              void navigator.clipboard
                .writeText(c.receipt_id)
                .catch(() =>
                  showError(
                    "Selecciona el identificador y cópialo con el teclado.",
                  ),
                )
            }
          >
            Copiar identificador
          </button>
        </details>
        {!source && (
          <section aria-label="Estado del cotejo">
            <p
              role={c.comparison === "discrepancia" ? "alert" : "status"}
              className="warning"
            >
              {c.comparison === "cotejado"
                ? "El identificador coincide con el que has introducido."
                : c.comparison === "discrepancia"
                  ? "Los identificadores no coinciden. Se han pausado las peticiones y ampliaciones."
                  : "El mensaje coincide con el recibo. Falta cotejar el identificador con la fuente."}
            </p>
            <p>
              Esto no acredita quién escribió el mensaje ni si el chat original
              estaba completo.
            </p>
            <p>
              Compara el identificador completo por otro canal de confianza. Su
              igualdad no identifica por sí sola a una persona.
            </p>
          </section>
        )}
        {!source && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const id = comparison;
              setComparison("");
              send({ type: "compare", id });
            }}
          >
            <p>
              Estado del cotejo: <strong>{c.comparison}</strong>
            </p>
            <label>
              Identificador recibido por otro canal
              <input
                value={comparison}
                onChange={(e) => setComparison(e.target.value)}
                autoComplete="off"
                spellCheck={false}
              />
            </label>
            <button disabled={!comparison}>Cotejar</button>
          </form>
        )}
        <div className={source ? "columns" : "reading"}>
          <section>
            <h3>
              {source ? "Solo tú: tramo completo" : "Posiciones del tramo"}
            </h3>
            <Lines
              lines={c.lines}
              newPositions={c.new_positions}
              authorizedPositions={c.authorized}
              source={source}
            />
            {!source && (
              <div className="requests">
                {c.lines
                  .filter((l) => l.kind === "private")
                  .map((l) => (
                    <div key={l.position}>
                      <span>Mensaje {pos(l.position)}</span>
                      <button
                        disabled={c.comparison === "discrepancia"}
                        onClick={() =>
                          askRequest(
                            `Pedir el mensaje ${pos(l.position)}`,
                            "Se creará una petición sin texto, alias ni datos de contacto. Trasládala por tu cuenta a la fuente.",
                            l.position,
                          )
                        }
                      >
                        Pedir este mensaje
                      </button>
                    </div>
                  ))}
                {c.lines
                  .filter((l) => l.kind === "revealed")
                  .map((l) => {
                    const previous = c.lines.find(
                      (p) => p.position === l.position - 1,
                    );
                    return (
                      <div key={l.position}>
                        <span>Contexto de {pos(l.position)}</span>
                        <button
                          disabled={
                            !previous ||
                            previous.kind !== "private" ||
                            c.comparison === "discrepancia"
                          }
                          onClick={() =>
                            askRequest(
                              `Pedir el anterior a ${pos(l.position)}`,
                              "Se solicitará únicamente la posición contigua anterior.",
                              l.position - 1,
                            )
                          }
                        >
                          Pedir el anterior
                        </button>
                        {!previous ? (
                          <small>Es el inicio del tramo.</small>
                        ) : previous.kind !== "private" ? (
                          <small>El anterior ya es visible.</small>
                        ) : null}
                      </div>
                    );
                  })}
              </div>
            )}
          </section>
          {source && (
            <section className="preview-panel">
              <h3>Ya autorizado o reservado para exportar</h3>
              <p>
                {c.authorized.length} de {c.lines.length} posiciones. La
                escritura local no confirma recepción.
              </p>
              <Lines
                label="Acumulado autorizado"
                lines={c.lines.map((l) =>
                  c.authorized.includes(l.position)
                    ? l
                    : { kind: "private", position: l.position },
                )}
              />
              <button onClick={() => send({ type: "share_again" })}>
                Compartir con otra persona
              </button>
              <p>Creará otro expediente, clave y recibo.</p>
            </section>
          )}
        </div>
        {c.requests.length > 0 && (
          <section>
            <h3>Peticiones locales</h3>
            {c.requests.map(([position, state]) => (
              <div className="operation" key={position}>
                <span>
                  Mensaje {pos(position)} · {state}
                </span>
                {state === "pendiente" && (
                  <button
                    onClick={() =>
                      ask({
                        title: "Cancelar petición",
                        body: "Una respuesta no se incorporará hasta reactivar esta misma petición.",
                        action: { type: "cancel_request", position },
                      })
                    }
                  >
                    Cancelar petición
                  </button>
                )}
                {state === "cancelada" && (
                  <button
                    onClick={() =>
                      ask({
                        title: "Reactivar petición",
                        body: "Se conserva el identificador original. Podrás volver a importar su respuesta.",
                        action: { type: "reactivate_request", position },
                      })
                    }
                  >
                    Reactivar petición
                  </button>
                )}
              </div>
            ))}
          </section>
        )}
        <section>
          <h3>Salidas de este dispositivo</h3>
          {c.operations.length === 0 ? (
            <p>No hay archivos propios que recuperar.</p>
          ) : (
            c.operations.map(([operation, written]) => (
              <div className="operation" key={operation}>
                <span>
                  {operation === "initial"
                    ? "Entrega inicial"
                    : `Operación ${operation}`}{" "}
                  · {written ? "Escrita localmente" : "Pendiente de reintento"}
                </span>
                <button onClick={() => send({ type: "retry", operation })}>
                  Revisar y repetir exportación
                </button>
              </div>
            ))
          )}
        </section>
        <button
          className="danger"
          onClick={() =>
            ask({
              title: "Eliminar expediente local",
              body: "No se pueden retirar copias ya compartidas. Si eliminas el expediente de fuente, no podrás ampliarlo.",
              action: { type: "delete", confirmed: true },
            })
          }
        >
          Eliminar expediente local
        </button>
      </>
    );
  }
  function previewScreen(p: Preview) {
    return (
      <>
        <p className="eyebrow">
          {p.purpose === "delivery"
            ? "Resumen verificado · sin contenido hasta guardar"
            : "Revisión antes de compartir"}
        </p>
        <h2>
          {p.purpose === "grant"
            ? `Compartir solo el ${p.positions.map(pos).join(", ")}`
            : p.purpose === "delivery"
              ? "Conservar esta entrega"
              : "Lo que podrá leer"}
        </h2>
        <p>
          {p.label && (
            <>
              Destinatario previsto según tu etiqueta:{" "}
              <strong>{p.label}</strong>.{" "}
            </>
          )}
          Posiciones: {p.positions.map(pos).join(", ")}.
        </p>
        {p.purpose === "grant" && (
          <p className="warning">
            Esta petición no prueba identidad. Comprueba quién te la ha enviado.
          </p>
        )}
        {p.exposure && <ExposureReport report={p.exposure} />}
        {p.previously_denied && (
          <p className="warning">
            Ya habías denegado esta posición. La decisión anterior no la
            autoriza.
          </p>
        )}
        <div className="columns">
          {p.lines.length > 0 && (
            <section>
              <h3>Solo esta salida</h3>
              <Lines lines={p.lines} newPositions={p.positions} />
            </section>
          )}
          {p.cumulative.length > 0 && (
            <section>
              <h3>Acumulado tras autorizar</h3>
              <Lines
                lines={p.cumulative}
                newPositions={p.positions}
                source
                authorizedPositions={p.cumulative
                  .filter((l) => l.kind === "revealed")
                  .map((l) => l.position)}
              />
            </section>
          )}
        </div>
        {p.purpose !== "delivery" && (
          <p className="warning">
            Los nombres y teléfonos escritos dentro del cuerpo se mantienen.
            Quien tenga el archivo podrá leerlo y reenviarlo. Envíalo por un
            canal privado y comprueba el destino.
          </p>
        )}
        {p.all_visible && (
          <label className="check warning">
            <input
              type="checkbox"
              checked={all}
              onChange={(e) => setAll(e.target.checked)}
            />
            Confirmo que todo el tramo quedará visible.
          </label>
        )}
        <div className="actions">
          <button onClick={() => send({ type: "discard" })}>
            Cancelar y volver
          </button>
          {p.purpose === "grant" && (
            <button
              onClick={() =>
                send({
                  type: "decide",
                  preview_id: p.id,
                  approve: false,
                  confirm_all: false,
                })
              }
            >
              Denegar sin respuesta
            </button>
          )}
          <button
            className="primary"
            disabled={p.all_visible && !all}
            onClick={() =>
              send(
                p.purpose === "delivery"
                  ? { type: "accept_delivery", preview_id: p.id }
                  : p.purpose === "grant"
                    ? {
                        type: "decide",
                        preview_id: p.id,
                        approve: true,
                        confirm_all: all,
                      }
                    : { type: "commit", preview_id: p.id, confirm_all: all },
              )
            }
          >
            {p.purpose === "delivery"
              ? "Guardar y mostrar mensajes"
              : "Confirmar y elegir dónde guardar"}
          </button>
          {p.purpose !== "delivery" && (
            <button
              disabled={p.all_visible && !all}
              onClick={() =>
                send(
                  p.purpose === "grant"
                    ? {
                        type: "decide",
                        preview_id: p.id,
                        approve: true,
                        confirm_all: all,
                        codes: true,
                      }
                    : {
                        type: "commit",
                        preview_id: p.id,
                        confirm_all: all,
                        codes: true,
                      },
                )
              }
            >
              Mostrar como códigos
            </button>
          )}
        </div>
      </>
    );
  }
  return (
    <>
      <AppHeader
        mode={view.mode}
        locked={view.locked}
        largeText={zoom.largeText}
        onZoom={zoom.toggle}
        onHome={() => send({ type: "home" })}
        onLock={() => send({ type: "lock" })}
        onPanic={() => setPanel("panic")}
      />
      {covered ? (
        <CoveredView onUncover={uncover} />
      ) : (
        <main aria-busy={busy}>
          <div role="status" aria-live="polite" className="notice">
            {view.message}
          </div>
          {controller.error && (
            <p role="alert" className="error">
              {controller.error}
            </p>
          )}
          {view.error_code && hasImportHelp(view.error_code) && (
            <ImportHelp code={view.error_code} />
          )}
          <fieldset className="workspace" disabled={busy}>
            {screen.type === "home" && (
              <section className="hero">
                <p className="eyebrow">Privacidad, posición a posición</p>
                <h1>
                  Da el contexto.
                  <br />
                  Conserva tu intimidad.
                </h1>
                <p>
                  Comparte un tramo revisado y revela únicamente los mensajes
                  que autorices. Todo sucede en este dispositivo.
                </p>
                <div className="mode-grid">
                  <button
                    aria-label="Preparar una entrega"
                    onClick={() =>
                      send({ type: "select_mode", mode: "source" })
                    }
                  >
                    <strong>Preparar una entrega</strong>
                    <span>Importa, revisa y decide qué compartir.</span>
                  </button>
                  <button
                    aria-label="Comprobar una entrega"
                    onClick={() =>
                      send({ type: "select_mode", mode: "viewer" })
                    }
                  >
                    <strong>Comprobar una entrega</strong>
                    <span>Conserva el recibo y pide contexto.</span>
                  </button>
                </div>
                <button
                  className="primary"
                  onClick={() => send({ type: "demo" })}
                >
                  Probar con una conversación ficticia
                </button>
                <p className="muted">
                  Sin cuentas, sincronización ni envío automático.
                </p>
              </section>
            )}
            {screen.type === "unlock" && (
              <section className="narrow">
                <p className="eyebrow">Almacén independiente de este modo</p>
                <h1>
                  {screen.exists
                    ? "Desbloquear almacén"
                    : "Crear almacén cifrado"}
                </h1>
                <p>
                  Usa una frase larga y única: al menos 15 caracteres y como
                  máximo 512 bytes. No hay recuperación remota. Las copias
                  enviadas son legibles para quien las recibe.
                </p>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const action: Action = {
                      type: "unlock",
                      phrase,
                      confirmation: screen.exists ? null : confirmation,
                    };
                    setPhrase("");
                    setConfirmation("");
                    send(action);
                  }}
                >
                  <label>
                    Frase del almacén
                    <input
                      type="password"
                      value={phrase}
                      onChange={(e) => setPhrase(e.target.value)}
                      autoComplete="off"
                      spellCheck={false}
                      minLength={15}
                      required
                    />
                  </label>
                  {!screen.exists && (
                    <label>
                      Repite la frase
                      <input
                        type="password"
                        value={confirmation}
                        onChange={(e) => setConfirmation(e.target.value)}
                        autoComplete="off"
                        spellCheck={false}
                        required
                      />
                    </label>
                  )}
                  <button className="primary">
                    {screen.exists ? "Desbloquear" : "Crear almacén"}
                  </button>
                </form>
              </section>
            )}
            {screen.type === "cases" && (
              <>
                <div className="section-title">
                  <h1>Tus expedientes</h1>
                  <div className="actions">
                    {view.mode === "source" && (
                      <button
                        className="primary"
                        onClick={() => send({ type: "import" })}
                      >
                        Importar conversación
                      </button>
                    )}
                    <button onClick={() => send({ type: "choose_exchange" })}>
                      {view.mode === "source"
                        ? "Abrir petición"
                        : "Abrir entrega o ampliación"}
                    </button>
                    <button onClick={() => send({ type: "scan_start" })}>
                      Leer con la cámara
                    </button>
                    <button onClick={() => setPanel("duress")}>
                      Frase de coacción
                    </button>
                  </div>
                </div>
                {screen.cases.length === 0 ? (
                  <p>No hay expedientes en esta página.</p>
                ) : (
                  <ul className="cases">
                    {screen.cases.map((c) => (
                      <li key={c.id}>
                        <button
                          onClick={() => send({ type: "open_case", id: c.id })}
                        >
                          <strong>{c.label}</strong>
                          <small>{c.id}</small>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                <Pager
                  page={screen.page}
                  count={screen.cases.length}
                  previous="Página anterior"
                  next="Página siguiente"
                  showNumber
                  onPage={(page) => send({ type: "list", page })}
                />
              </>
            )}
            {screen.type === "import" && (
              <>
                <p className="eyebrow">
                  Solo tú · revisión del archivo en memoria
                </p>
                <h1>Revisa antes de fijar el tramo</h1>
                <p>
                  {screen.total} registros · origen: {SOURCES[screen.profile]}.
                  Los eventos y adjuntos son barreras. No se pueden saltar.
                </p>
                {screen.date_question && (
                  <section
                    className="date-order"
                    aria-labelledby="date-order-title"
                  >
                    <h2 id="date-order-title">
                      ¿Cómo están escritas las fechas de este archivo?
                    </h2>
                    <p>
                      En el archivo aparece la fecha «{screen.date_question[0]}/
                      {screen.date_question[1]}» y nada en él permite saber qué
                      número es el día. No lo adivinamos: elígelo tú.
                    </p>
                    <div className="actions">
                      <button
                        aria-pressed={screen.date_order === "day_month"}
                        onClick={() =>
                          send({ type: "set_date_order", day_first: true })
                        }
                      >
                        Día {screen.date_question[0]} del mes{" "}
                        {screen.date_question[1]}
                      </button>
                      <button
                        aria-pressed={screen.date_order === "month_day"}
                        onClick={() =>
                          send({ type: "set_date_order", day_first: false })
                        }
                      >
                        Día {screen.date_question[1]} del mes{" "}
                        {screen.date_question[0]}
                      </button>
                    </div>
                    {!screen.date_order && (
                      <p className="warning">
                        Hasta que elijas no se puede revisar ningún tramo.
                      </p>
                    )}
                  </section>
                )}
                {screen.date_order && !screen.date_by_person && (
                  <p>
                    {screen.date_order === "day_month" &&
                      "Las fechas se leen como día/mes/año: el propio archivo lo demuestra."}
                    {screen.date_order === "month_day" &&
                      "Las fechas se leen como mes/día/año: el propio archivo lo demuestra."}
                    {screen.date_order === "year_first" &&
                      "Las fechas se leen como año, mes y día."}
                  </p>
                )}
                <form
                  className="actions"
                  onSubmit={(e) => {
                    e.preventDefault();
                    send({ type: "review_page", page: 0, query });
                  }}
                >
                  <label>
                    Buscar en este archivo
                    <input
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      spellCheck={false}
                    />
                  </label>
                  <button>Buscar</button>
                </form>
                <ol className="import-records">
                  {screen.rows.map((r) => (
                    <li key={r.record}>
                      <strong>
                        Registro {r.record}
                        {screen.profile !== "telegram" &&
                          ` · líneas ${r.first_line}–${r.last_line}`}
                        {r.barrier ? " · Barrera" : ""}
                      </strong>
                      <small>
                        {r.header} {r.label}
                      </small>
                      <p className="body" dir="auto">
                        {r.text}
                      </p>
                      {r.truncated && (
                        <p className="warning">
                          Vista limitada por longitud. Este registro es una
                          barrera; no se ha recortado el archivo.
                        </p>
                      )}
                      {r.warnings.some((w) => w.includes("invisibles")) && (
                        <details>
                          <summary>
                            Ver caracteres invisibles como códigos
                          </summary>
                          <p className="body">{revealInvisible(r.text)}</p>
                        </details>
                      )}
                      {r.warnings.map((w) => (
                        <p className="warning" key={w}>
                          {w}
                        </p>
                      ))}
                      {!r.barrier && (
                        <button
                          onClick={() =>
                            send({ type: "mark_barrier", record: r.record })
                          }
                        >
                          Marcar como evento o adjunto
                        </button>
                      )}
                    </li>
                  ))}
                </ol>
                <Pager
                  page={screen.page}
                  count={screen.rows.length}
                  previous="Anterior"
                  next="Siguiente"
                  onPage={(page) => send({ type: "review_page", page, query })}
                />
                <form
                  className="range-form"
                  onSubmit={(e) => {
                    e.preventDefault();
                    send({ type: "prepare_range", start, end });
                  }}
                >
                  <label>
                    Primer registro
                    <input
                      type="number"
                      min="1"
                      max={screen.total}
                      value={start}
                      onChange={(e) => setStart(Number(e.target.value))}
                    />
                  </label>
                  <label>
                    Último registro (incluido)
                    <input
                      type="number"
                      min={start}
                      max={screen.total}
                      value={end}
                      onChange={(e) => setEnd(Number(e.target.value))}
                    />
                  </label>
                  <button className="primary" disabled={!screen.date_order}>
                    Revisar tramo continuo
                  </button>
                </form>
                <button onClick={() => send({ type: "discard" })}>
                  Cancelar importación
                </button>
              </>
            )}
            {screen.type === "range" && (
              <>
                <h1>Confirma la interpretación</h1>
                <Lines lines={screen.lines} />
                {screen.warnings.map((w) => (
                  <p className="warning" key={w}>
                    {w}
                  </p>
                ))}
                <p>
                  Los nombres, teléfonos u otros datos escritos dentro de los
                  mensajes seguirán visibles si los compartes. Si la separación
                  entre autor y cuerpo es incorrecta, cancela o elige otro
                  tramo.
                </p>
                {[
                  "He comprobado dónde comienza y termina cada mensaje.",
                  "He comprobado participantes y alias. No hay etiquetas indistinguibles.",
                  "He revisado las advertencias y comprendo los límites del archivo.",
                ].map((text, i) => (
                  <label className="check" key={text}>
                    <input
                      type="checkbox"
                      checked={checks[i]}
                      onChange={(e) =>
                        setChecks((old) =>
                          old.map((v, j) => (i === j ? e.target.checked : v)),
                        )
                      }
                    />
                    {text}
                  </label>
                ))}
                <div className="actions">
                  <button
                    onClick={() =>
                      send({ type: "review_page", page: 0, query: "" })
                    }
                  >
                    Cambiar tramo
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
                    Aceptar interpretación y descartar el archivo
                  </button>
                </div>
              </>
            )}
            {screen.type === "draft" && (
              <>
                <p className="eyebrow">Solo tú · borrador sin guardar</p>
                <h1>Elige lo que vas a compartir</h1>
                <label>
                  Etiqueta privada del destinatario
                  <input
                    value={label}
                    maxLength={64}
                    onChange={(e) => setLabel(e.target.value)}
                    placeholder="Por ejemplo, Redacción A"
                    autoComplete="off"
                  />
                </label>
                <p>
                  Usa una etiqueta breve sin nombres reales. Nunca viaja en el
                  archivo.
                </p>
                <Lines lines={screen.lines} />
                <div className="selection">
                  {screen.lines.map((l) => (
                    <label className="check" key={l.position}>
                      <input
                        type="checkbox"
                        checked={slots.includes(l.position)}
                        onChange={(e) =>
                          setSlots((old) =>
                            e.target.checked
                              ? [...old, l.position].sort((a, b) => a - b)
                              : old.filter((n) => n !== l.position),
                          )
                        }
                      />
                      Compartir mensaje {pos(l.position)}
                    </label>
                  ))}
                </div>
                <p>
                  Vas a compartir {slots.length} de {screen.lines.length}{" "}
                  mensajes.
                </p>
                <div className="actions">
                  <button onClick={() => send({ type: "discard" })}>
                    Descartar borrador
                  </button>
                  <button
                    className="primary"
                    disabled={!label.trim() || slots.length === 0}
                    onClick={() =>
                      send({ type: "preview_initial", label, slots })
                    }
                  >
                    Ver como destinatario
                  </button>
                </div>
              </>
            )}
            {screen.type === "case" && caseScreen(screen.case)}
            {screen.type === "preview" && previewScreen(screen.preview)}
            {screen.type === "codes" && (
              <CodesScreen
                kind={screen.kind}
                bytes={screen.bytes}
                frames={screen.frames}
                onDone={() => send({ type: "codes_done" })}
              />
            )}
            {screen.type === "scan" && (
              <ScanScreen
                received={screen.received}
                total={screen.total}
                fileLabel={
                  view.mode === "source"
                    ? "Abrir un archivo de petición"
                    : "Abrir un archivo de entrega o ampliación"
                }
                act={act}
              />
            )}
            {screen.type === "demo" && (
              <section className="narrow">
                <p className="eyebrow">Ejemplo ficticio · solo en memoria</p>
                <h1>
                  {screen.stage === 1
                    ? "La fuente decide sobre el contexto"
                    : "Comprueba y pide contexto"}
                </h1>
                <p>
                  {screen.stage === 1
                    ? "El 03 ya está autorizado. Se propone añadir solo el 02; el 01 permanece privado."
                    : screen.stage === 2
                      ? "El mensaje 02 coincide con el recibo inicial. La posición 01 sigue privada."
                      : "Solo se ha compartido 03. ¿A qué se refiere «eso»?"}
                </p>
                <section
                  id="demo-reading"
                  tabIndex={-1}
                  aria-label="Lectura del ejemplo"
                >
                  <Lines
                    lines={screen.lines}
                    source={screen.stage === 1}
                    authorizedPositions={screen.stage === 1 ? [3] : []}
                    newPositions={screen.stage > 0 ? [2] : []}
                  />
                </section>
                <ExposureReport report={screen.exposure} />
                <p>
                  Identificador del recibo: <code>{screen.receipt_id}</code>
                </p>
                {screen.stage !== 1 && (
                  <>
                    <button onClick={() => send({ type: "demo_recipient" })}>
                      Ver exactamente qué información conoce el destinatario
                    </button>
                    {screen.files && (
                      <section aria-label="Archivos conocidos por el destinatario">
                        <p>
                          Estos son los archivos completos del ejemplo que
                          conoce el destinatario, incluida su petición local.
                          Los huecos revelan el tamaño y las posiciones del
                          tramo. No incluyen nombres ni fechas de cabecera. Los
                          cuerpos visibles pueden identificar a personas.
                        </p>
                        {screen.files.map((file, i) => (
                          <label key={i}>
                            Archivo ficticio {i + 1}
                            <textarea readOnly value={file} />
                          </label>
                        ))}
                      </section>
                    )}
                  </>
                )}
                <div className="actions">
                  {screen.stage === 0 && (
                    <button
                      className="primary"
                      onClick={() => send({ type: "demo_step", approve: true })}
                    >
                      Pedir el anterior: 02
                    </button>
                  )}
                  {screen.stage === 1 && (
                    <>
                      <button
                        onClick={() =>
                          send({ type: "demo_step", approve: false })
                        }
                      >
                        Denegar sin respuesta
                      </button>
                      <button
                        className="primary"
                        onClick={() =>
                          send({ type: "demo_step", approve: true })
                        }
                      >
                        Compartir solo el 02
                      </button>
                    </>
                  )}
                  {screen.stage === 2 && (
                    <>
                      <button
                        onClick={() =>
                          send({ type: "demo_check", different_receipt: false })
                        }
                      >
                        Comprobar una copia modificada
                      </button>
                      <button
                        onClick={() =>
                          send({ type: "demo_check", different_receipt: true })
                        }
                      >
                        Intentar continuar con otro recibo
                      </button>
                      <button
                        onClick={() =>
                          document.getElementById("demo-reading")?.focus()
                        }
                      >
                        Volver a la lectura válida
                      </button>
                      <button onClick={() => send({ type: "demo" })}>
                        Reiniciar ejemplo
                      </button>
                    </>
                  )}
                  <button onClick={() => send({ type: "home" })}>
                    Salir del ejemplo
                  </button>
                </div>
              </section>
            )}
          </fieldset>
        </main>
      )}
      <AppFooter />
      {confirm && !covered && (
        <ConfirmDialog
          title={confirm.title}
          onCancel={cancelConfirm}
          onConfirm={() => confirmWith(confirm.action)}
          onCodes={codes && (() => confirmWith(codes))}
        >
          <p>{confirm.body}</p>
        </ConfirmDialog>
      )}
      {panel === "panic" && !covered && (
        <PanicDialog
          mode={view.mode}
          onCancel={() => setPanel(null)}
          onAction={(action) => {
            setPanel(null);
            send(action);
          }}
        />
      )}
      {panel === "duress" && !covered && !view.locked && (
        <DuressDialog
          onCancel={() => setPanel(null)}
          onAction={(action) => {
            setPanel(null);
            send(action);
          }}
        />
      )}
    </>
  );
}
