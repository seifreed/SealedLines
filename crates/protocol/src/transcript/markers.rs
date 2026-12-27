//! Marcadores que WhatsApp escribe en lugar de un contenido no textual. Las
//! listas son finitas a propósito: lo que falte se marca a mano en la revisión.

/// Marcador completo de multimedia omitido o de mensaje eliminado. Se compara
/// con la primera línea del cuerpo en minúsculas, sin espacios ni marcas de
/// dirección en los extremos y sin el punto final. Idiomas: castellano,
/// inglés, catalán, alemán, francés, italiano y portugués.
const WHOLE: &[&str] = &[
    // Android: un único marcador para cualquier adjunto no exportado.
    "<multimedia omitido>",
    "<archivo omitido>",
    "<media omitted>",
    "<fitxers multimèdia omesos>",
    "<mitjans omesos>",
    "<medien ausgeschlossen>",
    "<medien weggelassen>",
    "<médias omis>",
    "<fichier omis>",
    "<media omessi>",
    "<media omesso>",
    "<ficheiro não revelado>",
    "<mídia oculta>",
    "<mídia omitida>",
    // Android: mensaje de voz de reproducción única y nota de vídeo.
    "<se omitió el mensaje de voz de reproducción única>",
    "<view once voice message omitted>",
    "<s'ha omès el missatge de veu d'una reproducció>",
    "<sprachnachricht zum einmaligen anhören vom export ausgeschlossen>",
    "<message vocal à écoute unique omis>",
    "<il messaggio vocale visualizzabile una volta è stato omesso>",
    "<mensagem de voz de reprodução única omitida>",
    "<video note omitted>",
    "<nota de vídeo omesa>",
    // iOS: un marcador por tipo de adjunto.
    "imagen omitida",
    "vídeo omitido",
    "video omitido",
    "audio omitido",
    "sticker omitido",
    "gif omitido",
    "documento omitido",
    "tarjeta de contacto omitida",
    "se omitió la nota de video",
    "image omitted",
    "video omitted",
    "audio omitted",
    "sticker omitted",
    "gif omitted",
    "document omitted",
    "contact card omitted",
    "video note omitted",
    "imatge omesa",
    "vídeo omès",
    "àudio omès",
    "adhesiu omès",
    "gif omès",
    "document omès",
    "targeta de contacte omesa",
    "nota de vídeo omesa",
    "bild weggelassen",
    "video weggelassen",
    "audio weggelassen",
    "sticker weggelassen",
    "gif weggelassen",
    "dokument weggelassen",
    "kontaktkarte ausgelassen",
    "videonotiz weggelassen",
    "image absente",
    "vidéo absente",
    "audio omis",
    "sticker omis",
    "gif retiré",
    "document manquant",
    "fiche contact manquante",
    "note vidéo omise",
    "immagine omessa",
    "video omesso",
    "audio omesso",
    "sticker non incluso",
    "gif esclusa",
    "documento omesso",
    "scheda contatto omessa",
    "nota video omessa",
    "imagem não revelada",
    "vídeo não revelado",
    "ficheiro de áudio não revelado",
    "sticker não revelado",
    "documento não revelado",
    "cartão de contacto omitido",
    "nota de vídeo omitida",
    "imagem ocultada",
    "áudio ocultado",
    "figurinha omitida",
    "cartão do contato omitido",
    "recado de vídeo omitido",
    // Mensajes eliminados.
    "se eliminó este mensaje",
    "eliminaste este mensaje",
    "this message was deleted",
    "you deleted this message",
    "aquest missatge s'ha eliminat",
    "has eliminat aquest missatge",
    "aquest missatge s'ha suprimit",
    "has suprimit aquest missatge",
    "diese nachricht wurde gelöscht",
    "du hast diese nachricht gelöscht",
    "ce message a été supprimé",
    "vous avez supprimé ce message",
    "questo messaggio è stato eliminato",
    "hai eliminato questo messaggio",
    "esta mensagem foi eliminada",
    "eliminou esta mensagem",
    "mensagem apagada",
];

/// Inicio de un adjunto incluido en una exportación de iOS.
const ATTACHED: &[&str] = &[
    "<adjunto:",
    "<attached:",
    "<adjunt:",
    "<anhang:",
    "< pièce jointe",
    "<pièce jointe",
    "<allegato:",
    "<anexo:",
    "<anexado:",
];

/// Final de un adjunto incluido en una exportación de Android.
const ATTACHED_SUFFIX: &[&str] = &[
    "(archivo adjunto)",
    "(file attached)",
    "(fitxer adjunt)",
    "(datei angehängt)",
    "(fichier joint)",
    "(file allegato)",
    "(ficheiro anexado)",
    "(arquivo anexado)",
];

/// Palabra con la que empieza una ubicación compartida, antes del enlace.
const LOCATION: &[&str] = &[
    "ubicación: ",
    "location: ",
    "ubicació: ",
    "standort: ",
    "localisation\u{a0}: ",
    "posizione: ",
    "localização: ",
];
const MAP_LINK: &str = "https://maps.google.com/";

/// Marca que WhatsApp añade al final de un mensaje editado, sin punto final.
const EDITED: &[&str] = &[
    "<se editó este mensaje>",
    "<this message was edited>",
    "<aquest missatge s'ha editat>",
    "<diese nachricht wurde bearbeitet>",
    "<ce message a été modifié>",
    "<questo messaggio è stato modificato>",
    "<esta mensagem foi editada>",
    "<mensagem editada>",
];

fn edge(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{200e}' | '\u{200f}')
}

fn normalize(line: &str) -> String {
    let line = line.trim_matches(edge).to_lowercase();
    // El punto final va fuera o justo antes del cierre `>`.
    if let Some(rest) = line.strip_suffix(".>") {
        format!("{rest}>")
    } else if let Some(rest) = line.strip_suffix('.') {
        rest.trim_end_matches(edge).to_owned()
    } else {
        line
    }
}

/// `true` si el cuerpo es un marcador de adjunto, multimedia o eliminación.
pub(super) fn is_barrier(text: &str) -> bool {
    let first = text.split_once('\n').map_or(text, |(first, _)| first);
    let first = normalize(first);
    WHOLE.contains(&first.as_str())
        || ATTACHED.iter().any(|prefix| first.starts_with(prefix))
        || ATTACHED_SUFFIX.iter().any(|suffix| first.ends_with(suffix))
        || LOCATION.iter().any(|word| {
            first
                .strip_prefix(word)
                .is_some_and(|link| link.starts_with(MAP_LINK))
        })
}

/// `true` si la línea termina con la marca de mensaje editado.
pub(super) fn is_edited(line: &str) -> bool {
    if !line.trim_end_matches(edge).ends_with('>') {
        return false;
    }
    let line = normalize(line);
    EDITED.iter().any(|marker| line.ends_with(marker))
}
