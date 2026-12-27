//! Emisión: lo que no comparten dos recibos, lo que no viaja y los borradores inservibles.
use super::*;
use crate::{
    limits::{LABEL_LIMIT, TEXT_LIMIT},
    test_support::TestEntropy,
};

/// Dos emisiones del mismo tramo no comparten recibo, clave ni ninguna sal.
/// Se mira en lo que cada una entrega: su identificador, la clave de su
/// sobre y la sal de cada una de sus tres revelaciones. Son valores del azar
/// del sistema: lo que se puede afirmar es que no coinciden.
#[test]
fn issuances_of_the_same_span_share_no_receipt_key_or_salt() {
    let issued = || {
        let mut source = source(3);
        let initial = issue_initial(&mut source, &[1, 2, 3]);
        let (delivery, _) = signed(&initial);
        let presentation = delivery["presentation"].as_str().unwrap().to_owned();
        let salts: BTreeSet<String> = presentation
            .split('~')
            .skip(1)
            .filter(|disclosure| !disclosure.is_empty())
            .map(|disclosure| {
                let bytes = BASE64_URL_SAFE_NO_PAD.decode(disclosure).unwrap();
                let disclosure: Value = serde_json::from_slice(&bytes).unwrap();
                disclosure[0].as_str().unwrap().to_owned()
            })
            .collect();
        (source.receipt_id().to_owned(), key_of(&initial), salts)
    };
    let (first, second) = (issued(), issued());
    assert_ne!(first.0, second.0);
    assert_ne!(first.1, second.1);
    assert_eq!((first.2.len(), second.2.len()), (3, 3));
    assert!(first.2.is_disjoint(&second.2));
}

/// V23: lo que viaja no lleva el texto privado, el rótulo del destinatario
/// ni la clave privada.
#[test]
fn deliveries_carry_no_private_text_label_or_private_key() {
    let (mut source, mut viewer, initial) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant_two = grant_of(&mut source, &request, APPROVE);
    for bytes in [initial, grant_two] {
        let envelope = read_document(Document::Envelope, &bytes).unwrap();
        let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
        let delivery = read_document(Document::Delivery, &payload).unwrap();
        let sd = SdJwt::parse(delivery["presentation"].as_str().unwrap(), &Sha256Hasher).unwrap();
        let (_, payload) = read_compact(&sd.jws).unwrap();
        let decoded = String::from_utf8(payload).unwrap();
        assert!(!decoded.contains("MARCADOR_SINTETICO_001"));
        assert_eq!(source.recipient_label(), LABEL);
        assert!(!decoded.contains(LABEL));
        assert!(
            sd.disclosures
                .iter()
                .all(|d| d.claim_value["text"] != "MARCADOR_SINTETICO_001")
        );
        assert_eq!(envelope.get("key").and_then(|k| k.get("d")), None);
    }
}

fn line(text: &str) -> FrozenLine {
    FrozenLine {
        alias: "A".into(),
        text: text.into(),
    }
}

/// La emisión se rechaza como borrador inservible, con un único aviso de
/// ese motivo y sin ningún error propio.
fn assert_issuance_refused(lines: Vec<FrozenLine>, label: &str, reason: &str, case: &str) {
    let (result, events) =
        capture(|| SourceCase::new_v2(lines, label.into(), &mut TestEntropy).map(|_| ()));
    assert_eq!(result, Err(Error::Draft), "{case}");
    let rejected = named(&events, "issuance.rejected");
    assert_eq!(rejected.len(), 1, "{case}");
    assert_eq!(rejected[0]["level"], "WARN", "{case}");
    assert_eq!(rejected[0]["reason"], reason, "{case}");
    assert!(named(&events, "issuance.failed").is_empty(), "{case}");
    assert!(
        named(&events, "issuance.self_check_failed").is_empty(),
        "{case}"
    );
}

/// Texto con `controls` caracteres de control sin escape corto, que en una
/// revelación ocupan seis bytes cada uno, y `plain` letras.
fn laden(controls: usize, plain: usize) -> String {
    format!("{}{}", "\u{1}".repeat(controls), "x".repeat(plain))
}

/// El texto que más ocupa en su revelación de los que se emiten: 16 384
/// bytes escrito como cadena JSON, con 2730 caracteres de control.
fn fullest() -> String {
    laden(2730, 4)
}

/// Emite el tramo, entrega todas sus posiciones y devuelve lo que lee quien
/// las recibe junto al tamaño de cada revelación tal como viaja.
fn issued_and_read(lines: Vec<FrozenLine>) -> (Vec<FrozenLine>, Vec<usize>) {
    let count = u16::try_from(lines.len()).unwrap();
    let mut source = SourceCase::new_v2(lines, LABEL.into(), &mut TestEntropy).unwrap();
    let all: Vec<u16> = (1..=count).map(|n| source.position_of(n)).collect();
    let preview = source.preview_initial_now(&all).unwrap();
    let initial = source.decide_now(preview, APPROVE_ALL).unwrap().unwrap();
    let envelope = read_document(Document::Envelope, &initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &payload).unwrap();
    let sizes = delivery["presentation"]
        .as_str()
        .unwrap()
        .trim_end_matches('~')
        .split('~')
        .skip(1)
        .map(str::len)
        .collect();
    let read = ViewerCase::open(verify_initial(&initial).unwrap())
        .visible_lines()
        .into_iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed { alias, text, .. } => Some(FrozenLine { alias, text }),
            VisibleLine::Private { .. } => None,
        })
        .collect();
    (read, sizes)
}

const LABEL: &str = "Destino de prueba";

/// Un tramo o un rótulo que no sirven para emitir tienen su propio rechazo,
/// distinto del de un documento que incumple el perfil.
#[test]
fn issuance_unusable_lines_or_label_have_their_own_rejection() {
    assert_issuance_refused(Vec::new(), LABEL, "line_count", "sin mensajes");
    for (label, case) in [
        (String::new(), "rótulo vacío"),
        ("  ".into(), "rótulo en blanco"),
        ("x".repeat(LABEL_LIMIT + 1), "rótulo largo"),
        // El límite del rótulo cuenta caracteres, no bytes.
        ("ñ".repeat(LABEL_LIMIT + 1), "rótulo largo de dos bytes"),
        ("\na".into(), "rótulo que empieza con un salto"),
        ("a\n".into(), "rótulo con salto"),
        ("a\u{7}b".into(), "rótulo con control"),
    ] {
        assert_issuance_refused(vec![line("Hola")], &label, "label", case);
    }
}

/// Cada condición de un mensaje emitible tiene su rechazo: alias de una
/// sola letra mayúscula y texto visible, dentro del límite, sin NUL ni
/// retorno de carro.
#[test]
fn issuance_line_with_unusable_alias_or_text_is_a_rejected_draft() {
    let aliased = |alias: &str| FrozenLine {
        alias: alias.into(),
        text: "Hola".into(),
    };
    for (unusable, case) in [
        (aliased(""), "sin alias"),
        (aliased("a"), "alias en minúscula"),
        (aliased("AB"), "alias de dos letras"),
        (aliased("1"), "alias que no es letra"),
        (line(""), "texto vacío"),
        (line("  "), "texto en blanco"),
        (line(&"x".repeat(TEXT_LIMIT + 1)), "texto largo"),
        // El límite del texto cuenta bytes: 4097 letras de dos bytes lo pasan
        // aunque sean menos de 8192 caracteres.
        (
            line(&"é".repeat(TEXT_LIMIT / 2 + 1)),
            "texto largo en bytes",
        ),
        (line("a\0"), "texto con NUL"),
        (line("a\r"), "texto con retorno"),
        (line("\0a"), "texto que empieza con NUL"),
        (line("a\0b"), "texto con NUL en medio"),
        (line("a\rb"), "texto con retorno en medio"),
    ] {
        assert_issuance_refused(vec![line("Hola"), unusable], LABEL, "line", case);
    }
}

/// Los límites son inclusivos: el rótulo y el texto más largos que caben se
/// emiten. El del rótulo son caracteres y el del texto, bytes: con letras de
/// dos bytes, 64 caracteres de rótulo y 8192 bytes de texto siguen cabiendo.
#[test]
fn issuance_accepts_label_and_text_exactly_at_their_limits() {
    for (letter, text_letters) in [("x", TEXT_LIMIT), ("é", TEXT_LIMIT / 2)] {
        let label = letter.repeat(LABEL_LIMIT);
        let lines = vec![line(&letter.repeat(text_letters))];
        let issued = SourceCase::new_v2(lines, label.clone(), &mut TestEntropy).unwrap();
        assert_eq!(issued.recipient_label(), label, "{letter}");
    }
}

/// Un mensaje se emite si su revelación cabe. El que más la llena, con 2730
/// caracteres de control de seis bytes cada uno, ocupa 16 384 bytes escrito
/// como cadena JSON: su revelación mide 21 922 de los 32 768 caracteres que
/// admite quien la lee, y este lee el mismo texto. El límite no cambia la
/// suerte de un texto corriente: 8192 comillas, barras, saltos o tabuladores
/// ocupan lo mismo y se siguen emitiendo.
#[test]
fn issuance_accepts_the_text_that_fills_its_disclosure_most_and_its_reader_reads_it() {
    for (text, size) in [
        (fullest(), 21_922),
        ("\"".repeat(TEXT_LIMIT), 21_922),
        ("\\".repeat(TEXT_LIMIT), 21_922),
        (format!("x{}", "\n".repeat(TEXT_LIMIT - 1)), 21_920),
        (format!("x{}", "\t".repeat(TEXT_LIMIT - 1)), 21_920),
    ] {
        let lines = vec![line(&text)];
        let (read, sizes) = issued_and_read(lines.clone());
        assert!(read == lines);
        assert_eq!(sizes, [size]);
    }
}

/// Con un byte más en su revelación, el mensaje se rechaza como borrador
/// antes de pedir azar y de firmar nada: no llega a ser una emisión que
/// falla en su propia comprobación. Un mensaje entero de caracteres de
/// control, que cabe de sobra en el límite del texto, tampoco.
#[test]
fn issuance_of_a_text_that_overflows_its_disclosure_is_a_rejected_draft() {
    for (text, case) in [
        (laden(2730, 5), "un byte más"),
        (laden(2731, 0), "un carácter de control más"),
        // La revelación se mide en bytes: tres letras de dos bytes son seis.
        (format!("{}ééé", laden(2730, 0)), "letras de dos bytes"),
        (laden(TEXT_LIMIT, 0), "todo caracteres de control"),
    ] {
        assert_issuance_refused(vec![line("Hola"), line(&text)], LABEL, "line", case);
    }
}

/// El tramo que más ocupa de los que se emiten, 256 mensajes que llenan su
/// revelación, cabe en la presentación y en el archivo de la entrega: quien
/// lo recibe lo lee entero.
#[test]
fn issuance_of_the_fullest_span_is_delivered_and_read() {
    let lines = vec![line(&fullest()); 256];
    let (read, sizes) = issued_and_read(lines.clone());
    assert!(read == lines);
    assert_eq!(sizes, [21_922; 256]);
}

/// Ningún carácter hace que un mensaje emitido no se pueda leer: todos los
/// de Unicode menos los dos que la emisión rechaza, repartidos en mensajes
/// que caben, se emiten y quien los recibe lee los mismos.
#[test]
fn issuance_of_every_character_it_admits_is_read_back() {
    let mut texts = vec![String::new()];
    for letter in ('\u{1}'..=char::MAX).filter(|letter| *letter != '\r') {
        // Seis bytes es lo que más ocupa un carácter en su revelación, y
        // cuatro lo que más ocupa en el texto.
        if texts.last().is_some_and(|text| text.len() > 2700) {
            texts.push(String::new());
        }
        if let Some(text) = texts.last_mut() {
            text.push('x');
            text.push(letter);
        }
    }
    for chunk in texts.chunks(256) {
        let lines: Vec<_> = chunk.iter().map(|text| line(text)).collect();
        let (read, _) = issued_and_read(lines.clone());
        assert!(read == lines);
    }
}

/// Una selección vacía, fuera del tramo en todo o en parte, desordenada o
/// repetida también.
#[test]
fn issuance_unusable_selection_has_its_own_rejection() {
    let source = source(3);
    for slots in [&[][..], &[0], &[4], &[1, 4], &[2, 1], &[1, 1]] {
        assert_eq!(
            source.preview_initial_now(slots).err(),
            Some(Error::Draft),
            "{slots:?}"
        );
    }
}
