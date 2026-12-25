//! La cabecera de un mensaje ocupa su línea entera. El lector parte el archivo
//! por líneas antes de buscarla, así que aquí se comprueba directamente: si
//! algún día recibiera un texto de varias líneas, no tomaría la primera por
//! cabecera dejando caer el resto.
use super::*;

#[test]
fn header_is_only_recognised_when_it_takes_the_whole_text() {
    for line in [
        "21/12/26, 9:15 - Iris: Uno",
        "[21/12/26, 9:15:00] Iris: Uno",
    ] {
        let rest = header_of(line).ok().flatten().map(|header| header.rest);
        assert_eq!(rest, Some("Iris: Uno"), "{line}");
        let two_lines = format!("{line}\nDos");
        assert!(matches!(header_of(&two_lines), Ok(None)), "{line}");
    }
}
