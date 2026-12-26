//! Capa de diagnóstico: lo que no puede llegar al registro. Valores libres, campos
//! desconocidos, identificadores, saltos de línea y eventos de otras bibliotecas.

use std::io;

use sealedlines_diagnostics::testing::{SAFE_FIELDS, capture, capture_lines};
use sealedlines_diagnostics::{Config, Format};
use tracing::level_filters::LevelFilter;

const SECRET: &str = "frase de acceso muy secreta";

#[test]
fn unknown_fields_and_free_values_are_redacted() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "delivery.export",
            phrase = SECRET,
            path = "/Users/alguien/Documentos/chat.txt",
            reason = SECRET,
            error_type = ?io::Error::other(SECRET),
            "Entrega"
        );
    });
    let line = events[0].to_string();
    assert!(!line.contains(SECRET), "{line}");
    assert!(!line.contains("alguien"), "{line}");
    assert_eq!(events[0]["phrase"], "[redacted]");
    assert_eq!(events[0]["path"], "[redacted]");
    assert_eq!(
        events[0]["reason"], "[redacted]",
        "un campo permitido solo admite identificadores"
    );
    assert_eq!(events[0]["error_type"], "[redacted]");
}

#[test]
fn allowed_fields_include_no_content_or_identifiers() {
    assert!(!SAFE_FIELDS.iter().any(|f| {
        [
            "phrase",
            "path",
            "text",
            "alias",
            "label",
            "id",
            "receipt_id",
            "query",
        ]
        .contains(f)
    }));
}

#[test]
fn lines_and_terminal_sequences_cannot_be_injected() {
    // Saltos y separadores de línea, secuencias de terminal y cada marca
    // que reordena el texto: incrustaciones, anulaciones y aislantes.
    const REORDERING: [char; 11] = [
        '\u{2028}', '\u{2029}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}',
        '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
    ];
    let hostile = format!(
        "ok\n{{\"level\":\"ERROR\",\"event_name\":\"falso\"}}\r\u{1b}[31m\u{9b}{}fin",
        String::from_iter(REORDERING)
    );
    let hostile = hostile.as_str();
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Json,
        ..Config::default()
    };
    for format in [Format::Json, Format::Text] {
        let config = Config {
            format,
            ..config.clone()
        };
        let ((), lines) = capture_lines(&config, || {
            tracing::warn!(event_name = "x.y", reason = hostile, "{hostile}");
        });
        assert_eq!(lines.lines().count(), 1, "una sola línea: {lines:?}");
        assert_eq!(lines.matches('\n').count(), 1);
        for forbidden in ['\r', '\u{1b}', '\u{9b}'].into_iter().chain(REORDERING) {
            assert!(!lines.contains(forbidden), "{forbidden:?} en {lines:?}");
        }
        // Lo demás del mensaje llega: se sustituye el carácter, no el texto.
        assert!(lines.contains("ok") && lines.contains("fin"), "{lines:?}");
    }
}

/// Cada carácter peligroso del mensaje se cambia por el de sustitución de
/// Unicode, uno por uno: lo que había alrededor conserva su sitio.
#[test]
fn unsafe_character_in_the_message_becomes_the_replacement_character() {
    let ((), events) = capture(|| {
        tracing::warn!(event_name = "x.y", "uno\ndos\u{1b}tres\u{202e}fin");
    });
    assert_eq!(
        events[0]["message"],
        "uno\u{fffd}dos\u{fffd}tres\u{fffd}fin"
    );
}

#[test]
fn long_message_is_cut_at_two_hundred_characters() {
    // El límite cuenta caracteres, no bytes: con letras de dos bytes se ve.
    let long = "ñ".repeat(5000);
    let ((), events) = capture(|| tracing::info!(event_name = "x.y", "{long}"));
    assert_eq!(events[0]["message"].as_str().unwrap().chars().count(), 200);
}

#[test]
fn third_party_library_events_never_reach_the_log() {
    const FOREIGN: &str = "uid=501 /run/user/501/bus Iris";
    let ((), events) = capture(|| {
        // Misma forma que un aviso real de una biblioteca de D-Bus.
        tracing::warn!(target: "zbus::connection", "Failed to remove match rule: {FOREIGN}");
        tracing::error!(target: "tokio::runtime", event_name = "falso", path = FOREIGN, "x");
        let span = tracing::info_span!(target: "hyper::client", "operation", operation = "ajena");
        span.in_scope(|| tracing::info!(target: "zbus", "Acquired name `{FOREIGN}`"));
        drop(span);
        tracing::info!(event_name = "propio", "sí llega");
    });
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "propio");
    // Trozos que solo están en el texto ajeno. No se busca «501» a secas:
    // la marca de tiempo del evento propio puede traerlo en sus milisegundos.
    let written = serde_json::to_string(&events).unwrap();
    for fragment in ["uid=", "/run/user", "bus Iris"] {
        assert!(!written.contains(fragment), "{fragment}");
    }
}

const UUID: &str = "3f2b8c1e-5a4d-4e6f-9a7b-0c1d2e3f4a5b";
const HEX: &str = "3f2b8c1e5a4d4e6f9a7b0c1d2e3f4a5b";
const RECEIPT: &str = "Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cQ";

#[test]
fn identifier_shaped_value_is_redacted_in_an_allowed_field() {
    let (uuid, hex, receipt) = (UUID, HEX, RECEIPT);
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.y",
            kind = uuid,
            reason = hex,
            result = receipt,
            "x"
        );
    });
    for field in ["kind", "reason", "result"] {
        assert_eq!(events[0][field], "[redacted]", "{field}");
    }
}

#[test]
fn identifier_shaped_value_passes_as_correlation() {
    let hex = HEX;
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.z",
            correlation_id = hex,
            kind = "initial",
            "x"
        );
    });
    assert_eq!(events[0]["correlation_id"], hex);
    assert_eq!(events[0]["kind"], "initial");
}

/// Un campo que no está en la lista no sale, traiga lo que traiga: ni un
/// código corto, ni un número, ni un valor lógico.
#[test]
fn unknown_field_is_redacted_whatever_its_value() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.y",
            phrase = "corta",
            path = 7_u64,
            alias = true,
            "x"
        );
    });
    for field in ["phrase", "path", "alias"] {
        assert_eq!(events[0][field], "[redacted]", "{field}");
    }
}

/// Un código pasa mientras no supere los cuarenta caracteres.
#[test]
fn token_of_forty_characters_is_kept_and_one_more_is_redacted() {
    let (kept, long) = ("a".repeat(40), "a".repeat(41));
    let ((), events) = capture(|| {
        tracing::info!(event_name = "x.y", kind = kept, reason = long, "x");
    });
    assert_eq!(events[0]["kind"], "a".repeat(40));
    assert_eq!(events[0]["reason"], "[redacted]");
}

/// Un texto vacío no es un identificador: tampoco pasa en un campo permitido.
#[test]
fn empty_value_is_redacted_in_an_allowed_field() {
    let ((), events) = capture(|| {
        tracing::info!(event_name = "x.y", kind = "", reason = "motivo", "x");
    });
    assert_eq!(events[0]["kind"], "[redacted]");
    assert_eq!(events[0]["reason"], "motivo");
}

/// Solo se retira lo que tiene de verdad forma de identificador: los grupos
/// de un UUID con dígitos hexadecimales, o 32 dígitos hexadecimales. Un
/// código con la misma longitud que no lo es llega como está.
#[test]
fn value_as_long_as_an_identifier_but_not_shaped_like_one_is_kept() {
    // Los grupos de un UUID sin ser hexadecimal, hexadecimal sin sus grupos
    // y 32 caracteres que no son hexadecimales.
    let lettered = "zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz";
    let ungrouped = "3f2b8c1e5-a4d-4e6f-9a7b-0c1d2e3f4a5b";
    let plain = "codigo_de_treinta_y_dos_letras_z";
    assert_eq!((lettered.len(), ungrouped.len(), plain.len()), (36, 36, 32));
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.y",
            kind = lettered,
            reason = ungrouped,
            result = plain,
            "x"
        );
    });
    assert_eq!(events[0]["kind"], lettered);
    assert_eq!(events[0]["reason"], ungrouped);
    assert_eq!(events[0]["result"], plain);
}

/// Un identificador corto no lleva separadores de ruta: un trozo de ruta no
/// pasa en un campo permitido, por corto que sea.
#[test]
fn piece_of_a_path_is_redacted_in_an_allowed_field() {
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "x.y",
            error_type = "tmp/x",
            reason = "tmp\\x",
            kind = "a.b:c-d_e",
            "x"
        );
    });
    assert_eq!(events[0]["error_type"], "[redacted]");
    assert_eq!(events[0]["reason"], "[redacted]");
    // Los únicos signos de un identificador llegan como están.
    assert_eq!(events[0]["kind"], "a.b:c-d_e");
}

/// Emite un evento con cada objetivo de la lista. El objetivo de un evento es
/// parte de sus metadatos estáticos: tiene que ser un literal, y por eso la
/// tabla se escribe con una macro y no con un bucle.
macro_rules! emit_with_targets {
    ($($target:literal),+ $(,)?) => {
        $( tracing::warn!(target: $target, event_name = "objetivo", key = $target, "x"); )+
    };
}

/// Lo que de verdad emite el producto: el ejecutable (`sealedlines`), sus
/// crates (`sealedlines_<crate>::módulo`) y los objetivos con nombre propio.
#[test]
fn target_of_the_product_or_of_one_of_its_crates_reaches_the_log() {
    let ((), events) = capture(|| {
        emit_with_targets!(
            "sealedlines",
            "sealedlines::measure",
            "sealedlines_protocol::source",
            "sealedlines_app::app",
            "sealedlines_diagnostics::diagnostics",
        );
    });
    let reached: Vec<_> = events.iter().map(|event| &event["component"]).collect();
    assert_eq!(
        reached,
        ["sealedlines", "measure", "source", "app", "diagnostics"],
        "{events:?}"
    );
}

/// Solo es propio lo que emite un módulo del producto. Un objetivo que empieza
/// parecido, que empieza igual y sigue con otra cosa, o que lleva el nombre
/// más adentro, no llega al registro: el texto de terceros no pasa el filtro.
#[test]
fn target_that_only_resembles_the_product_never_reaches_the_log() {
    let ((), events) = capture(|| {
        emit_with_targets!(
            // Empieza parecido.
            "sealed_other",
            "sealed",
            "sealedline::connection",
            "Sealedlines",
            // Empieza igual, pero el primer componente es otro nombre.
            "sealedlinesx",
            "sealedlinesx::y",
            "sealedlinesx_y",
            "sealedlines-app",
            "sealedlines.app",
            "sealedlines:app",
            "sealedlines ",
            // Lo lleva dentro o al final.
            "otra::sealedlines",
            "otra::sealedlines::app",
            "otra_sealedlines_app",
            "x::sealedlines_app",
        );
        tracing::info!(target: "sealedlines::prueba", event_name = "propio", "sí llega");
    });
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["event_name"], "propio");
}

/// La redacción no depende del formato: en texto, un campo fuera de la lista y
/// un valor libre en un campo permitido salen igual de tachados que en JSON.
#[test]
fn text_format_redacts_like_json() {
    let config = Config {
        level: LevelFilter::TRACE,
        format: Format::Text,
        ..Config::default()
    };
    let ((), line) = capture_lines(&config, || {
        tracing::info!(
            event_name = "delivery.export",
            phrase = SECRET,
            reason = SECRET,
            kind = UUID,
            count = 3_u64,
            "Entrega"
        );
    });
    assert!(!line.contains(SECRET) && !line.contains(UUID), "{line}");
    for field in ["phrase", "reason", "kind"] {
        assert!(line.contains(&format!(" {field}=[redacted]")), "{line}");
    }
    assert!(line.contains(" count=3"), "{line}");
}

/// Los campos de una operación pasan por el mismo filtro que los de un evento,
/// se pongan al abrirla o después: el cierre no enseña lo que un evento no
/// enseñaría.
#[test]
fn operation_fields_are_redacted_in_its_closing_event() {
    let ((), events) = capture(|| {
        let span = tracing::info_span!(
            "operation",
            operation = "export",
            phrase = SECRET,
            reason = tracing::field::Empty,
            path = tracing::field::Empty,
        );
        span.record("reason", SECRET);
        span.record("path", "/Users/alguien/Documentos/chat.txt");
    });
    assert_eq!(events.len(), 1, "{events:?}");
    let done = &events[0];
    assert_eq!(done["event_name"], "operation.completed");
    for field in ["phrase", "reason", "path"] {
        assert_eq!(done[field], "[redacted]", "{field}");
    }
    let line = done.to_string();
    assert!(
        !line.contains(SECRET) && !line.contains("alguien"),
        "{line}"
    );
}
