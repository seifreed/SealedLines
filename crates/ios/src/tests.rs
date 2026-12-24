//! La frontera de C contra los ejemplos públicos: cada función responde lo
//! mismo que la sesión del núcleo, las entradas que no se pueden leer se
//! rechazan sin tocar memoria ajena y la cabecera de C dice lo que se exporta.
use super::{
    guarded, handed, sealedlines_compare, sealedlines_file_limit, sealedlines_open_file,
    sealedlines_pixel_limit, sealedlines_reset, sealedlines_scan_frame, sealedlines_string_free,
    verifier,
};
use sealedlines_app::codes::draw;
use sealedlines_protocol::test_support::render;
use sealedlines_qr::QrCodes;
use std::{
    ffi::{CStr, c_char},
    ptr::{self, NonNull},
    sync::{Mutex, MutexGuard, PoisonError},
};
use verifier::Answers;

const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
const INITIAL_V2: &[u8] = include_bytes!("../../../examples/interop-v2/01-inicial.slines");
/// Todos los archivos de `examples/interop` y `examples/interop-v2`.
const EXAMPLES: [&[u8]; 9] = [
    INITIAL,
    include_bytes!("../../../examples/interop/02-pedir-contexto.slines"),
    include_bytes!("../../../examples/interop/03-ampliacion.slines"),
    include_bytes!("../../../examples/interop/04-pedir-privado.slines"),
    include_bytes!("../../../examples/interop/05-otro-recibo.slines"),
    INITIAL_V2,
    include_bytes!("../../../examples/interop-v2/02-pedir-contexto.slines"),
    include_bytes!("../../../examples/interop-v2/03-ampliacion.slines"),
    include_bytes!("../../../examples/interop-v2/04-pedir-relleno.slines"),
];
/// `receiptId` de `examples/interop/esperado.json`.
const RECEIPT_ID: &str = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";
/// La cabecera que compila la aplicación.
const HEADER: &str = include_str!("../../../mobile/ios/Core/sealedlines.h");
/// El código de esta frontera, sin sus pruebas.
const SOURCE: &str = include_str!("lib.rs");
/// Atributo que exporta una función con su nombre.
const EXPORTED: &str = "#[unsafe(no_mangle)]";

/// Ejemplos del contrato JSON con la interfaz, los mismos que leen las
/// pruebas de Android.
macro_rules! contract {
    ($name:literal) => {
        include_str!(concat!(
            "../../../mobile/android/app/src/test/resources/contract/",
            $name
        ))
        .trim_end()
    };
}

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
type Outcome = Fallible<()>;
/// Imagen de cámara: ancho, alto y luminancia.
type Image = (u32, u32, Vec<u8>);

/// La sesión es una por proceso: las pruebas que la usan van de una en una.
static PROCESS: Mutex<()> = Mutex::new(());

/// Turno sobre la sesión del proceso, que empieza vacía.
fn process() -> MutexGuard<'static, ()> {
    let turn = PROCESS.lock().unwrap_or_else(PoisonError::into_inner);
    sealedlines_reset();
    turn
}

/// Copia una respuesta de la frontera y la libera como haría la aplicación.
fn taken(answer: *mut c_char) -> String {
    assert!(!answer.is_null(), "la frontera nunca responde con NULL");
    // SAFETY: `answer` no es nulo y acaba de salir de la frontera, que entrega
    // cadenas terminadas en NUL; nadie más la tiene.
    let text = unsafe { CStr::from_ptr(answer) }
        .to_str()
        .map(str::to_owned);
    // SAFETY: `answer` es una respuesta de la frontera sin liberar, y no se
    // vuelve a usar: `text` es una copia.
    unsafe { sealedlines_string_free(answer) };
    text.unwrap_or_else(|error| panic!("respuesta que no es UTF-8: {error}"))
}

fn open(bytes: &[u8]) -> String {
    // SAFETY: puntero y longitud son los de un préstamo vivo.
    taken(unsafe { sealedlines_open_file(bytes.as_ptr(), bytes.len()) })
}

fn scan(width: u32, height: u32, luma: &[u8]) -> String {
    // SAFETY: puntero y longitud son los de un préstamo vivo.
    taken(unsafe { sealedlines_scan_frame(width, height, luma.as_ptr(), luma.len()) })
}

fn compare(text: &[u8]) -> String {
    // SAFETY: puntero y longitud son los de un préstamo vivo.
    taken(unsafe { sealedlines_compare(text.as_ptr(), text.len()) })
}

/// Campo `status` de una respuesta.
fn status(answer: &str) -> Fallible<String> {
    let value: serde_json::Value = serde_json::from_str(answer)?;
    Ok(value
        .get("status")
        .and_then(serde_json::Value::as_str)
        .ok_or("respuesta sin status")?
        .to_owned())
}

/// Imágenes de cámara de cada código de un envío, en orden.
fn frames(bytes: &[u8]) -> Fallible<Vec<Image>> {
    draw(&QrCodes, bytes)?
        .iter()
        .map(|matrix| {
            let (width, height, luma) = render(matrix, 4, 16)?;
            Ok((u32::try_from(width)?, u32::try_from(height)?, luma))
        })
        .collect()
}

#[test]
fn limits_are_the_ones_of_the_core() -> Outcome {
    assert_eq!(
        sealedlines_file_limit(),
        i64::try_from(verifier::FILE_LIMIT)?
    );
    assert_eq!(
        sealedlines_pixel_limit(),
        i64::try_from(verifier::PIXEL_LIMIT)?
    );
    Ok(())
}

#[test]
fn every_example_file_gets_the_verdict_of_the_session() -> Outcome {
    let _turn = process();
    let mut statuses = Vec::new();
    for example in EXAMPLES {
        let answer = open(example);
        assert_eq!(answer, Answers::default().open_file(example));
        statuses.push(status(&answer)?);
    }
    // Inicial, petición, ampliación, petición y otro recibo; y otra vez con
    // el formato 2, que no tiene quinto ejemplo.
    assert_eq!(
        statuses,
        [
            "verified",
            "unsupported",
            "unsupported",
            "unsupported",
            "verified",
            "verified",
            "unsupported",
            "unsupported",
            "unsupported",
        ]
    );
    assert_eq!(open(INITIAL), contract!("verified.json"));
    assert_eq!(open(b"{}"), contract!("rejected.json"));
    Ok(())
}

#[test]
fn scanned_frames_get_the_progress_and_verdict_of_the_session() -> Outcome {
    let _turn = process();
    for example in [INITIAL, INITIAL_V2] {
        let mut session = Answers::default();
        let mut last = String::new();
        for (width, height, luma) in frames(example)? {
            last = scan(width, height, &luma);
            let expected = session.scan_frame(i64::from(width), i64::from(height), &luma);
            assert_eq!(last, expected);
        }
        assert_eq!(status(&last)?, "complete");
    }
    assert_eq!(scan(64, 64, &[235; 64 * 64]), contract!("scan-idle.json"));
    Ok(())
}

#[test]
fn comparison_uses_the_receipt_opened_before() {
    let _turn = process();
    let reference = RECEIPT_ID.as_bytes();
    assert_eq!(compare(reference), contract!("compared-unavailable.json"));
    open(INITIAL);
    assert_eq!(
        compare(b"otra-referencia"),
        contract!("compared-mismatch.json")
    );
    assert_eq!(compare(reference), contract!("compared-matched.json"));
    sealedlines_reset();
    assert_eq!(compare(reference), contract!("compared-unavailable.json"));
}

#[test]
fn null_pointer_with_a_length_is_rejected() {
    let _turn = process();
    // SAFETY: con un puntero nulo la frontera no lee nada, sea cual sea la
    // longitud.
    let answers = unsafe {
        [
            sealedlines_open_file(ptr::null(), 4),
            sealedlines_scan_frame(2, 2, ptr::null(), 4),
            sealedlines_compare(ptr::null(), 4),
        ]
    };
    for answer in answers {
        assert_eq!(taken(answer), verifier::INTERNAL);
    }
}

#[test]
fn null_pointer_without_length_is_an_empty_input() {
    let _turn = process();
    // SAFETY: con un puntero nulo la frontera no lee nada.
    let (opened, scanned, compared) = unsafe {
        (
            sealedlines_open_file(ptr::null(), 0),
            sealedlines_scan_frame(64, 64, ptr::null(), 0),
            sealedlines_compare(ptr::null(), 0),
        )
    };
    let mut session = Answers::default();
    assert_eq!(taken(opened), session.open_file(&[]));
    assert_eq!(taken(scanned), contract!("scan-notice.json"));
    assert_eq!(taken(compared), session.compare(""));
}

#[test]
fn length_no_block_can_have_is_rejected_without_reading() {
    let _turn = process();
    let nowhere = NonNull::<u8>::dangling().as_ptr().cast_const();
    // SAFETY: una longitud mayor que `isize::MAX` se rechaza antes de leer,
    // así que el puntero, que no apunta a nada, no se usa.
    let answers = unsafe {
        [
            sealedlines_open_file(nowhere, usize::MAX),
            sealedlines_scan_frame(2, 2, nowhere, usize::MAX),
            sealedlines_compare(nowhere, usize::MAX),
        ]
    };
    for answer in answers {
        assert_eq!(taken(answer), verifier::INTERNAL);
    }
}

#[test]
fn frame_with_a_length_other_than_its_area_is_a_notice() {
    let _turn = process();
    assert_eq!(scan(64, 64, &[0; 10]), contract!("scan-notice.json"));
    assert_eq!(
        scan(u32::MAX, u32::MAX, &[0; 10]),
        Answers::default().scan_frame(i64::from(u32::MAX), i64::from(u32::MAX), &[0; 10])
    );
}

#[test]
fn reference_that_is_not_utf8_is_rejected() {
    let _turn = process();
    open(INITIAL);
    assert_eq!(compare(&[0xff, 0xfe, 0x41]), verifier::INTERNAL);
    // La sesión sigue en pie: el rechazo es de esa petición.
    assert_eq!(
        compare(RECEIPT_ID.as_bytes()),
        contract!("compared-matched.json")
    );
}

/// Un pánico de la frontera no cruza a C. No pasó por el núcleo, así que la
/// sesión sigue en pie; la que deja a medias un fallo del núcleo la olvida él
/// (`sealedlines-verifier`, `failed_operation_forgets_the_session`).
#[test]
fn panic_of_the_boundary_does_not_cross() {
    let _turn = process();
    open(INITIAL);
    let answer = guarded(|| panic!("fallo de prueba"));
    assert_eq!(taken(answer), verifier::INTERNAL);
    assert_eq!(
        compare(RECEIPT_ID.as_bytes()),
        contract!("compared-matched.json")
    );
}

#[test]
fn answer_with_a_nul_byte_is_the_internal_rejection() {
    assert_eq!(taken(handed("a\0b".to_owned())), verifier::INTERNAL);
}

#[test]
fn freeing_null_does_nothing() {
    // SAFETY: el contrato admite el puntero nulo.
    unsafe { sealedlines_string_free(ptr::null_mut()) };
}

/// Tipo de C de un tipo de Rust de la frontera, listo para llevar detrás el
/// nombre del parámetro o de la función.
fn c_type(rust: &str) -> &'static str {
    match rust {
        "i64" => "int64_t ",
        "u32" => "uint32_t ",
        "usize" => "size_t ",
        "*const u8" => "const uint8_t *",
        "*mut c_char" => "char *",
        "" => "void ",
        other => panic!("tipo sin equivalente en la cabecera: {other}"),
    }
}

/// Prototipo de C de una función exportada, a partir de su firma en Rust:
/// el texto entre el atributo que la exporta y su cuerpo.
fn prototype(signature: &str) -> String {
    let signature = signature.split_whitespace().collect::<Vec<_>>().join(" ");
    let declared = signature
        .strip_prefix("pub unsafe extern \"C\" fn ")
        .or_else(|| signature.strip_prefix("pub extern \"C\" fn "))
        .unwrap_or_else(|| panic!("función exportada con otra ABI: {signature}"));
    let (name, rest) = declared.split_once('(').expect("firma sin parámetros");
    let (parameters, returned) = rest.split_once(')').expect("firma sin cerrar");
    let returned = returned.trim().trim_start_matches("->").trim();
    let parameters: Vec<String> = parameters
        .split(',')
        .map(str::trim)
        .filter(|parameter| !parameter.is_empty())
        .map(|parameter| {
            let (name, rust) = parameter.split_once(':').expect("parámetro sin tipo");
            format!("{}{}", c_type(rust.trim()), name.trim())
        })
        .collect();
    let parameters = if parameters.is_empty() {
        "void".to_owned()
    } else {
        parameters.join(", ")
    };
    format!("{}{name}({parameters});", c_type(returned))
}

/// Prototipos de C de todo lo que exporta `lib.rs`, en su orden.
fn exported() -> Vec<String> {
    SOURCE
        .split(EXPORTED)
        .skip(1)
        .map(|after| {
            let (signature, _) = after.split_once('{').expect("función sin cuerpo");
            prototype(signature)
        })
        .collect()
}

/// Prototipos que declara la cabecera, en su orden y sin comentarios.
fn declared() -> Vec<String> {
    let mut code = String::new();
    for (index, piece) in HEADER.split("/*").enumerate() {
        code.push_str(match index {
            0 => piece,
            _ => piece.split_once("*/").expect("comentario sin cerrar").1,
        });
    }
    code.lines()
        .map(str::trim)
        .filter(|line| line.contains('('))
        .map(str::to_owned)
        .collect()
}

/// La cabecera declara exactamente lo que se exporta, con los mismos tipos:
/// una función nueva, retirada o con otra firma hace fallar esta prueba hasta
/// que la cabecera la siga. `scripts/ios.sh` comprueba además con `nm` que la
/// biblioteca compilada lleva esos símbolos y ningún otro `sealedlines_`.
#[test]
fn header_declares_exactly_what_is_exported() {
    let exported = exported();
    assert_eq!(exported.len(), SOURCE.matches("extern \"C\"").count());
    assert_eq!(exported.len(), 7);
    assert_eq!(declared(), exported);
}
