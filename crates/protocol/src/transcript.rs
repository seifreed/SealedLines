//! Instantánea temporal del TXT: no lee rutas, no escribe archivos ni registra contenido.
use crate::FrozenLine;
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;

pub const INPUT_LIMIT: usize = 10 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Size,
    Encoding,
    Header,
    Count,
    Range,
    Barrier,
    Participants,
    Review,
}
impl ImportError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Size => "IMP_SIZE",
            Self::Encoding => "IMP_ENCODING",
            Self::Header => "IMP_HEADER",
            Self::Count => "IMP_COUNT",
            Self::Range => "IMP_RANGE",
            Self::Barrier => "IMP_BARRIER",
            Self::Participants => "IMP_PARTICIPANTS",
            Self::Review => "IMP_REVIEW",
        }
    }
}
impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}
impl std::error::Error for ImportError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Android,
    Ios,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    Continuation,
    AmbiguousDate,
    ClockBackwards,
    MultipleDelimiters,
    Invisible,
    SimilarLabels,
}

pub struct Record {
    pub first_line: usize,
    pub last_line: usize,
    pub header: String,
    pub label: Option<String>,
    pub text: String,
    pub warnings: Vec<Warning>,
    manual_barrier: bool,
}
impl Record {
    pub fn is_barrier(&self) -> bool {
        self.manual_barrier
            || self.label.is_none()
            || self.text.trim().is_empty()
            || self.text.len() > 8192
            || marker(&self.text)
    }
}
pub struct ImportSession {
    id: uuid::Uuid,
    revision: u64,
    profile: Profile,
    records: Vec<Record>,
    last_range: Option<(usize, usize)>,
}
pub struct RangeReview {
    session: uuid::Uuid,
    revision: u64,
    rows: Vec<FrozenLine>,
    warnings: Vec<Warning>,
}
impl RangeReview {
    pub fn rows(&self) -> &[FrozenLine] {
        &self.rows
    }
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

static ANDROID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^\x{200e}?([0-9]{1,2})/([0-9]{1,2})/([0-9]{2}|[0-9]{4}), ([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))? - (.*)$"
).expect("Gramática Android válida")
});
static IOS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^\x{200e}?\[([0-9]{1,2})/([0-9]{1,2})/([0-9]{2}|[0-9]{4}), ([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?\] (.*)$"
).expect("Gramática iOS válida")
});
static SUSPICIOUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\x{200e}?\[?[0-9]{1,4}[/.-][0-9]{1,4}[/.-][0-9]{1,4}[, ][ ]*[0-9]{1,4}:")
        .expect("Detector de cabeceras dudosas válido")
});

impl ImportSession {
    pub fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        if bytes.len() > INPUT_LIMIT {
            return Err(ImportError::Size);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| ImportError::Encoding)?;
        if text.contains('\0') {
            return Err(ImportError::Encoding);
        }
        let text = text
            .strip_prefix('\u{feff}')
            .unwrap_or(text)
            .replace("\r\n", "\n");
        if text.contains('\r') {
            return Err(ImportError::Encoding);
        }
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let mut profile = None;
        let mut records: Vec<Record> = Vec::new();
        let mut last_time = None;
        for (index, line) in text.split('\n').enumerate() {
            let header = ANDROID
                .captures(line)
                .map(|c| (Profile::Android, c))
                .or_else(|| IOS.captures(line).map(|c| (Profile::Ios, c)));
            if let Some((current, captures)) = header {
                if profile.is_some_and(|p| p != current) {
                    return Err(ImportError::Header);
                }
                profile = Some(current);
                if records.len() == 50_000 {
                    return Err(ImportError::Count);
                }
                let part = |n: usize| {
                    captures
                        .get(n)
                        .map_or("0", |c| c.as_str())
                        .parse::<u16>()
                        .map_err(|_| ImportError::Header)
                };
                let (day, month, raw_year, hour, minute, second) =
                    (part(1)?, part(2)?, part(3)?, part(4)?, part(5)?, part(6)?);
                let year = if captures[3].len() == 2 {
                    2000 + raw_year
                } else {
                    raw_year
                };
                if !valid_date(day, month, year) || hour > 23 || minute > 59 || second > 59 {
                    return Err(ImportError::Header);
                }
                let timestamp = (year, month, day, hour, minute, second);
                let mut warnings = Vec::new();
                if day <= 12 {
                    warnings.push(Warning::AmbiguousDate);
                }
                if last_time.is_some_and(|t| timestamp < t) {
                    warnings.push(Warning::ClockBackwards);
                }
                last_time = Some(timestamp);
                let rest = &captures[7];
                if rest.matches(": ").count() > 1 {
                    warnings.push(Warning::MultipleDelimiters);
                }
                if invisible(rest) {
                    warnings.push(Warning::Invisible);
                }
                let (label, body) = match rest.split_once(": ") {
                    Some((label, body)) if !label.trim().is_empty() => (Some(label.into()), body),
                    _ => (None, rest),
                };
                records.push(Record {
                    first_line: index + 1,
                    last_line: index + 1,
                    header: line[..line.len() - rest.len()].into(),
                    label,
                    text: body.into(),
                    warnings,
                    manual_barrier: false,
                });
            } else {
                if SUSPICIOUS.is_match(line) {
                    return Err(ImportError::Header);
                }
                if let Some(record) = records.last_mut() {
                    record.text.push('\n');
                    record.text.push_str(line);
                    record.last_line = index + 1;
                    if !record.warnings.contains(&Warning::Continuation) {
                        record.warnings.push(Warning::Continuation);
                    }
                    if invisible(line) && !record.warnings.contains(&Warning::Invisible) {
                        record.warnings.push(Warning::Invisible);
                    }
                } else if !line.is_empty() {
                    return Err(ImportError::Header);
                }
            }
        }
        Ok(Self {
            id: uuid::Uuid::new_v4(),
            revision: 0,
            profile: profile.ok_or(ImportError::Header)?,
            records,
            last_range: None,
        })
    }
    pub fn profile(&self) -> Profile {
        self.profile
    }
    pub fn records(&self) -> &[Record] {
        &self.records
    }
    pub fn mark_barrier(&mut self, record: usize) -> Result<(), ImportError> {
        self.records
            .get_mut(record.checked_sub(1).ok_or(ImportError::Range)?)
            .ok_or(ImportError::Range)?
            .manual_barrier = true;
        self.revision += 1;
        Ok(())
    }
    pub fn review_range(&mut self, start: usize, end: usize) -> Result<RangeReview, ImportError> {
        if start == 0 || end < start || end - start >= 256 || end > self.records.len() {
            return Err(ImportError::Range);
        }
        if self.last_range != Some((start, end)) {
            self.revision += 1;
            self.last_range = Some((start, end));
        }
        let mut aliases = BTreeMap::new();
        let mut rows = Vec::new();
        let mut warnings = Vec::new();
        for record in &self.records[start - 1..end] {
            if record.is_barrier() {
                return Err(ImportError::Barrier);
            }
            let label = record.label.as_deref().ok_or(ImportError::Barrier)?;
            let next = aliases.len();
            let alias = *aliases.entry(label).or_insert(next);
            if alias >= 26 {
                return Err(ImportError::Participants);
            }
            rows.push(FrozenLine {
                alias: ((b'A' + alias as u8) as char).to_string(),
                text: record.text.clone(),
            });
            for warning in &record.warnings {
                if !warnings.contains(warning) {
                    warnings.push(*warning);
                }
            }
        }
        let labels: Vec<_> = aliases.keys().collect();
        for (index, label) in labels.iter().enumerate() {
            if labels[index + 1..].iter().any(|other| {
                label
                    .trim()
                    .to_lowercase()
                    .nfc()
                    .eq(other.trim().to_lowercase().nfc())
            }) {
                warnings.push(Warning::SimilarLabels);
                break;
            }
        }
        Ok(RangeReview {
            session: self.id,
            revision: self.revision,
            rows,
            warnings,
        })
    }
    /// Consume la instantánea: el resultado carece de nombres, cabeceras y líneas originales.
    pub fn accept(
        self,
        review: RangeReview,
        boundaries: bool,
        participants: bool,
        warnings: bool,
    ) -> Result<Vec<FrozenLine>, ImportError> {
        if review.session != self.id
            || review.revision != self.revision
            || !boundaries
            || !participants
            || !warnings
        {
            return Err(ImportError::Review);
        }
        Ok(review.rows)
    }
}
fn valid_date(day: u16, month: u16, year: u16) -> bool {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days
}
fn invisible(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
}
fn marker(text: &str) -> bool {
    let first = text
        .split('\n')
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{200e}')
        .to_lowercase();
    matches!(
        first.as_str(),
        "<multimedia omitido>"
            | "<media omitted>"
            | "imagen omitida"
            | "vídeo omitido"
            | "audio omitido"
            | "sticker omitido"
            | "documento omitido"
            | "se eliminó este mensaje."
            | "eliminaste este mensaje."
    ) || first.starts_with("<adjunto:")
        || first.starts_with("<attached:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SourceCase, ViewerCase, VisibleLine, verify_initial};
    const ANDROID: &[u8] = include_bytes!("../../../examples/whatsapp/android.txt");
    const IOS: &[u8] = include_bytes!("../../../examples/whatsapp/ios.txt");
    fn parse(text: &str) -> ImportSession {
        ImportSession::parse(text.as_bytes()).unwrap()
    }
    fn lines(n: usize) -> String {
        "21/12/26, 9:15 - Iris: Texto ficticio\n".repeat(n)
    }
    #[test]
    fn imp01_imp02_profiles_and_single_last_message() {
        for bytes in [ANDROID, IOS] {
            let mut session = ImportSession::parse(bytes).unwrap();
            let review = session.review_range(2, 4).unwrap();
            assert_eq!(review.rows()[0].alias, "A");
            assert_eq!(review.rows()[1].text, "Voy a denunciar el vertido.");
            assert_eq!(review.rows()[2].alias, "B");
            assert_eq!(session.review_range(4, 4).unwrap().rows()[0].alias, "A");
            let review = session.review_range(2, 4).unwrap();
            let rows = session.accept(review, true, true, true).unwrap();
            assert_eq!(rows.len(), 3);
        }
        let text = std::str::from_utf8(ANDROID).unwrap().trim_end_matches('\n');
        for text in [
            text.to_owned(),
            format!("\u{feff}{text}\n"),
            text.replace('\n', "\r\n"),
        ] {
            assert_eq!(parse(&text).records.len(), 4);
        }
    }
    #[test]
    fn imp03_imp04_multiline_and_physical_order() {
        let mut session =
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/multilinea.txt"))
                .unwrap();
        let rows = session.review_range(1, 2).unwrap();
        assert_eq!(rows.rows()[0].text, "Parte: uno\n\n  fin ");
        assert!(rows.warnings().contains(&Warning::Continuation));
        let session = parse(
            "21/12/26, 9:15 - Iris: Igual\n21/12/26, 9:15 - Iris: Igual\n21/12/26, 8:00 - Álex: Antes\n",
        );
        assert_eq!(session.records.len(), 3);
        assert!(
            session.records[2]
                .warnings
                .contains(&Warning::ClockBackwards)
        );
    }
    #[test]
    fn imp05_imp06_dates_encoding_and_nul() {
        assert!(
            parse("3/4/26, 9:15 - Iris: Texto").records[0]
                .warnings
                .contains(&Warning::AmbiguousDate)
        );
        assert!(matches!(
            ImportSession::parse(b"29/2/25, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
        for bytes in [b"\xff".as_slice(), b"\0", b"Texto\r"] {
            assert!(matches!(
                ImportSession::parse(bytes),
                Err(ImportError::Encoding)
            ));
        }
        assert_eq!(parse("29/2/2000, 0:00 - Iris: Texto").records.len(), 1);
        assert!(matches!(
            ImportSession::parse(b"29/2/1900, 9:15 - Iris: Texto"),
            Err(ImportError::Header)
        ));
    }
    #[test]
    fn imp07_imp08_input_limits() {
        let mut text = lines(1).into_bytes();
        text.resize(INPUT_LIMIT, b'a');
        assert!(ImportSession::parse(&text).is_ok());
        text.push(b'a');
        assert!(matches!(
            ImportSession::parse(&text),
            Err(ImportError::Size)
        ));
        assert_eq!(parse(&lines(50_000)).records.len(), 50_000);
        assert!(matches!(
            ImportSession::parse(lines(50_001).as_bytes()),
            Err(ImportError::Count)
        ));
    }
    #[test]
    fn imp09_imp10_ranges_and_utf8_bytes() {
        let mut session = parse(&lines(257));
        assert!(session.review_range(1, 1).is_ok());
        assert!(session.review_range(1, 256).is_ok());
        for (start, end) in [(0, 0), (2, 1), (1, 257), (258, 258)] {
            assert!(matches!(
                session.review_range(start, end),
                Err(ImportError::Range)
            ));
        }
        assert!(
            parse(&format!("21/12/26, 9:15 - Iris: {}", "é".repeat(4096)))
                .review_range(1, 1)
                .is_ok()
        );
        assert!(matches!(
            parse(&format!("21/12/26, 9:15 - Iris: {}a", "é".repeat(4096))).review_range(1, 1),
            Err(ImportError::Barrier)
        ));
    }
    #[test]
    fn imp11_imp12_barriers_and_participant_limits() {
        let mut session =
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/barrera.txt")).unwrap();
        assert!(matches!(
            session.review_range(1, 3),
            Err(ImportError::Barrier)
        ));
        assert!(session.review_range(1, 1).is_ok());
        assert!(session.review_range(3, 3).is_ok());
        let text: String = (0..27)
            .map(|n| format!("21/12/26, 9:15 - Persona {n}: Texto\n"))
            .collect();
        let mut session = parse(&text);
        assert_eq!(session.review_range(1, 26).unwrap().rows()[25].alias, "Z");
        assert!(matches!(
            session.review_range(1, 27),
            Err(ImportError::Participants)
        ));
    }
    #[test]
    fn imp13_dubious_headers_fail_closed() {
        assert!(matches!(
            ImportSession::parse(include_bytes!("../../../examples/whatsapp/mezcla.txt")),
            Err(ImportError::Header)
        ));
        for line in [
            "29/2/25, 9:15 - Iris: Texto",
            "21-12-26 9:15 texto",
            "21/12/26, 25:00 - Iris: Texto",
            "[21/12/2026, 09:15:00] Iris: Otro",
        ] {
            assert!(matches!(
                ImportSession::parse(format!("{}{}", lines(1), line).as_bytes()),
                Err(ImportError::Header)
            ));
        }
    }
    #[test]
    fn imp14_imp17_revision_confirmation_and_cancel() {
        let mut session = parse(&lines(3));
        let review = session.review_range(1, 1).unwrap();
        session.mark_barrier(3).unwrap();
        assert!(matches!(
            session.accept(review, true, true, true),
            Err(ImportError::Review)
        ));
        let mut session = parse(&lines(1));
        let review = session.review_range(1, 1).unwrap();
        assert!(matches!(
            session.accept(review, true, false, true),
            Err(ImportError::Review)
        ));
        let mut bytes = lines(3).into_bytes();
        let mut session = ImportSession::parse(&bytes).unwrap();
        bytes.fill(b'X');
        let review = session.review_range(1, 1).unwrap();
        assert_eq!(review.rows()[0].text, "Texto ficticio");
        session.review_range(2, 2).unwrap();
        assert!(matches!(
            session.accept(review, true, true, true),
            Err(ImportError::Review)
        ));
        drop(parse(&lines(1)));
    }

    #[test]
    fn imp_fixed_expected_contract_and_review_warnings() {
        let expected: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../examples/whatsapp/esperado.json"))
                .unwrap();
        for (name, bytes) in [
            ("android.txt", ANDROID),
            ("ios.txt", IOS),
            (
                "multilinea.txt",
                include_bytes!("../../../examples/whatsapp/multilinea.txt").as_slice(),
            ),
            (
                "barrera.txt",
                include_bytes!("../../../examples/whatsapp/barrera.txt").as_slice(),
            ),
            (
                "mezcla.txt",
                include_bytes!("../../../examples/whatsapp/mezcla.txt").as_slice(),
            ),
        ] {
            let contract = &expected[name];
            let actual = ImportSession::parse(bytes).and_then(|mut session| {
                session.review_range(
                    contract["range"][0].as_u64().unwrap_or(1) as usize,
                    contract["range"][1].as_u64().unwrap_or(1) as usize,
                )
            });
            match actual {
                Err(error) => assert_eq!(error.code(), contract["error"].as_str().unwrap()),
                Ok(review) => {
                    let rows: Vec<_> = review
                        .rows()
                        .iter()
                        .map(|r| serde_json::json!({"alias":r.alias,"text":r.text}))
                        .collect();
                    assert_eq!(serde_json::json!(rows), contract["rows"]);
                }
            }
        }
        let mut session = parse(
            "\u{200e}3/4/26, 9:15 - Álex: Parte: uno\n\u{200e}continuación\n3/4/26, 9:15 - A\u{301}lex: Otro",
        );
        let review = session.review_range(1, 2).unwrap();
        assert_eq!(review.rows()[0].alias, "A");
        assert_eq!(review.rows()[1].alias, "B");
        for warning in [
            Warning::Continuation,
            Warning::AmbiguousDate,
            Warning::MultipleDelimiters,
            Warning::Invisible,
            Warning::SimilarLabels,
        ] {
            assert!(review.warnings().contains(&warning));
        }
        assert!(review.rows()[0].text.contains('\u{200e}'));
    }
    #[test]
    fn imp15_imp16_imp18_import_to_two_deliveries() {
        let text = "21/12/26, 9:15 - ETIQUETA_FICTICIA: CUERPO_PRIVADO\n21/12/26, 9:16 - ETIQUETA_FICTICIA: <b>Literal</b> https://invalid.test 555000\n21/12/26, 9:16 - OTRA_ETIQUETA: Público\n";
        let mut session = parse(text);
        let review = session.review_range(1, 3).unwrap();
        let mut source = SourceCase::new(
            session.accept(review, true, true, true).unwrap(),
            "DESTINO_LOCAL".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let request = viewer.make_request(2).unwrap();
        let grant = source
            .decide(source.preview_request(&request).unwrap(), true, false)
            .unwrap()
            .unwrap();
        viewer.incorporate(&grant).unwrap();
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,alias,text} if alias=="A" && text=="<b>Literal</b> https://invalid.test 555000")
        );
    }
}
