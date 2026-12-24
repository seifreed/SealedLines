//! `result.json` de un chat exportado con Telegram Desktop. Solo lee la
//! instantánea en memoria; los campos que no entiende convierten el mensaje en
//! barrera en lugar de adivinarse.
use super::{Record, Rejection, Warning, decode, direction_mark, invisible};
use crate::limits::RECORD_LIMIT;
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::{collections::HashSet, fmt};

/// Anidamiento máximo de objetos y listas admitido antes de analizar.
pub(super) const MAX_DEPTH: usize = 12;
/// Bytes máximos del nombre de un autor.
const MAX_LABEL: usize = 256;
/// Valor de `type` de un mensaje escrito por una persona.
const TEXT_MESSAGE: &str = "message";
/// Longitud de `AAAA-MM-DDTHH:MM:SS`.
const ISO_DATE_LENGTH: usize = 19;

/// Claves que acompañan a un mensaje de solo texto. Cualquier otra indica
/// multimedia, encuesta, ubicación u otro contenido: el mensaje es barrera.
const TEXT_ONLY_KEYS: &[&str] = &[
    "id",
    "type",
    "date",
    "date_unixtime",
    "from",
    "from_id",
    "text",
    "text_entities",
    "edited",
    "edited_unixtime",
    "reply_to_message_id",
    "reply_to_peer_id",
    "forwarded_from",
    "forwarded_from_id",
    "saved_from",
    "author",
    "via_bot",
    "reactions",
];

#[derive(serde::Deserialize)]
struct Chat {
    messages: Option<Messages>,
    chats: Option<IgnoredAny>,
}

struct Messages(Vec<Message>);
impl<'de> Deserialize<'de> for Messages {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Messages;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("lista de mensajes")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Messages, A::Error> {
                let mut messages = Vec::new();
                // Uno más que el límite basta para detectar el exceso.
                while messages.len() <= RECORD_LIMIT {
                    match seq.next_element()? {
                        Some(message) => messages.push(message),
                        None => return Ok(Messages(messages)),
                    }
                }
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Messages(messages))
            }
        }
        deserializer.deserialize_seq(Reader)
    }
}

#[derive(Default)]
struct Message {
    kind: Option<String>,
    date: Option<String>,
    from: Option<String>,
    from_id: Option<String>,
    text: Option<String>,
    edited: bool,
    forwarded: bool,
    other_content: bool,
}
impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Message;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("mensaje")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Message, A::Error> {
                use serde::de::Error;
                let mut message = Message::default();
                let mut seen = HashSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    if seen.contains(&key) {
                        return Err(A::Error::custom("clave repetida"));
                    }
                    match key.as_str() {
                        "type" => message.kind = Some(map.next_value()?),
                        "date" => message.date = Some(map.next_value()?),
                        "from" => message.from = map.next_value()?,
                        // Algunas exportaciones escriben el identificador como número.
                        "from_id" => message.from_id = map.next_value::<Scalar>()?.0,
                        "text" => message.text = Some(map.next_value::<Text>()?.0),
                        "edited" | "edited_unixtime" => {
                            map.next_value::<IgnoredAny>()?;
                            message.edited = true;
                        }
                        "forwarded_from" | "forwarded_from_id" => {
                            map.next_value::<IgnoredAny>()?;
                            message.forwarded = true;
                        }
                        other => {
                            map.next_value::<IgnoredAny>()?;
                            message.other_content |= !TEXT_ONLY_KEYS.contains(&other);
                        }
                    }
                    seen.insert(key);
                }
                Ok(message)
            }
        }
        deserializer.deserialize_map(Reader)
    }
}

/// Cadena, número o nulo, leído como texto.
struct Scalar(Option<String>);
impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Scalar;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("identificador")
            }
            fn visit_str<E>(self, value: &str) -> Result<Scalar, E> {
                Ok(Scalar(Some(value.into())))
            }
            fn visit_i64<E>(self, value: i64) -> Result<Scalar, E> {
                Ok(Scalar(Some(value.to_string())))
            }
            fn visit_u64<E>(self, value: u64) -> Result<Scalar, E> {
                Ok(Scalar(Some(value.to_string())))
            }
            fn visit_unit<E>(self) -> Result<Scalar, E> {
                Ok(Scalar(None))
            }
        }
        deserializer.deserialize_any(Reader)
    }
}

/// `text` es una cadena o una lista de cadenas y fragmentos `{type, text}`.
/// Se concatena el texto literal de cada fragmento, sin formato.
struct Text(String);
impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Text;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("texto o lista de fragmentos")
            }
            fn visit_str<E>(self, value: &str) -> Result<Text, E> {
                Ok(Text(value.into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Text, A::Error> {
                let mut text = String::new();
                while let Some(Fragment(part)) = seq.next_element()? {
                    text.push_str(&part);
                }
                Ok(Text(text))
            }
        }
        deserializer.deserialize_any(Reader)
    }
}
struct Fragment(String);
impl<'de> Deserialize<'de> for Fragment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Fragment;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("fragmento de texto")
            }
            fn visit_str<E>(self, value: &str) -> Result<Fragment, E> {
                Ok(Fragment(value.into()))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fragment, A::Error> {
                use serde::de::Error;
                let mut text = None;
                while let Some(key) = map.next_key::<String>()? {
                    if key == "text" {
                        if text.is_some() {
                            return Err(A::Error::custom("clave repetida"));
                        }
                        text = Some(map.next_value::<String>()?);
                    } else {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                text.map(Fragment)
                    .ok_or_else(|| A::Error::custom("fragmento sin texto"))
            }
        }
        deserializer.deserialize_any(Reader)
    }
}

/// Comprueba el anidamiento sin construir ningún valor.
fn within_depth(text: &str) -> bool {
    let (mut depth, mut string, mut escaped) = (0usize, false, false);
    for byte in text.bytes() {
        if string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return false;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    true
}

/// `AAAA-MM-DDTHH:MM:SS`, la forma que escribe Telegram Desktop.
fn iso_date(date: &str) -> bool {
    date.len() == ISO_DATE_LENGTH
        && date.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 | 16 => byte == b':',
            _ => byte.is_ascii_digit(),
        })
}

pub(super) fn parse(bytes: &[u8]) -> Result<Vec<Record>, Rejection> {
    // Mismos controles de tamaño, UTF-8, NUL, BOM y saltos que el TXT. Un
    // salto literal dentro de una cadena no es JSON válido, así que unificar
    // CRLF solo afecta al espacio entre valores.
    let messages = read_messages(&decode(bytes)?)?;
    let mut records = Vec::with_capacity(messages.len());
    let mut last = None;
    for (index, message) in messages.into_iter().enumerate() {
        records.push(record(index + 1, message, &mut last)?);
    }
    Ok(records)
}

/// Mensajes de la exportación de un único chat, dentro de los límites.
fn read_messages(text: &str) -> Result<Vec<Message>, Rejection> {
    if !within_depth(text) {
        return Err(Rejection::Depth);
    }
    let chat: Chat = serde_json::from_str(text).map_err(|_| Rejection::Json)?;
    if chat.chats.is_some() {
        return Err(Rejection::AccountExport);
    }
    let Messages(messages) = chat.messages.ok_or(Rejection::NotChat)?;
    if messages.len() > RECORD_LIMIT {
        return Err(Rejection::Count);
    }
    if messages.is_empty() {
        return Err(Rejection::NoMessages);
    }
    Ok(messages)
}

/// Autor interpretable: sin marcas de dirección, ni vacío, ni desmedido, ni
/// con caracteres de control.
fn label(from: Option<String>) -> Option<String> {
    from.map(|from| from.trim_matches(direction_mark).to_owned())
        .filter(|from| {
            !from.trim().is_empty()
                && from.len() <= MAX_LABEL
                && !from.chars().any(char::is_control)
        })
}

/// Registro del mensaje que ocupa la posición `number`. `last` guarda la
/// fecha del mensaje fechado anterior para avisar de los retrocesos.
fn record(number: usize, message: Message, last: &mut Option<String>) -> Result<Record, Rejection> {
    let body = message.text.unwrap_or_default().replace("\r\n", "\n");
    if body.contains(['\0', '\r']) {
        return Err(Rejection::Control);
    }
    let date = message.date.filter(|date| iso_date(date));
    let mut warnings = Vec::new();
    if invisible(&body) {
        warnings.push(Warning::Invisible);
    }
    if message.edited {
        warnings.push(Warning::Edited);
    }
    if message.forwarded {
        warnings.push(Warning::Forwarded);
    }
    if let Some(date) = &date {
        if last.as_ref().is_some_and(|previous| date < previous) {
            warnings.push(Warning::ClockBackwards);
        }
        *last = Some(date.clone());
    }
    let textual = message.kind.as_deref() == Some(TEXT_MESSAGE) && !message.other_content;
    Ok(Record {
        first_line: number,
        last_line: number,
        header: date.unwrap_or_default(),
        // Sin autor interpretable el registro es una barrera.
        label: label(message.from),
        text: body,
        warnings,
        // Servicio, multimedia o claves que no se entienden: no es un
        // mensaje de solo texto y no entra en ningún tramo.
        barred: !textual,
        identity: message.from_id,
        stamp: None,
    })
}
