//! Tramos: extremos, barreras, participantes, revisión y confirmación.
use super::*;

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
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/barrera.txt"
    ))
    .unwrap();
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
fn imp14_imp17_revision_confirmation_and_cancel() {
    let mut session = parse(&lines(3));
    let review = session.review_range(1, 1).unwrap();
    session.mark_barrier(3).unwrap();
    assert!(matches!(
        session.accept(&review, Confirmations::ALL),
        Err(ImportError::Review)
    ));
    let mut session = parse(&lines(1));
    let review = session.review_range(1, 1).unwrap();
    assert!(matches!(
        session.accept(&review, WITHOUT_PARTICIPANTS,),
        Err(ImportError::Review)
    ));
    let mut bytes = lines(3).into_bytes();
    let mut session = ImportSession::parse(&bytes).unwrap();
    bytes.fill(b'X');
    let review = session.review_range(1, 1).unwrap();
    assert_eq!(review.rows()[0].text, "Texto ficticio");
    session.review_range(2, 2).unwrap();
    assert!(matches!(
        session.accept(&review, Confirmations::ALL),
        Err(ImportError::Review)
    ));
    drop(parse(&lines(1)));
}

#[test]
fn imp_fixed_expected_contract_and_review_warnings() {
    let expected: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../examples/whatsapp/esperado.json"
    ))
    .unwrap();
    for (name, bytes) in [
        ("android.txt", ANDROID),
        ("ios.txt", IOS),
        (
            "multilinea.txt",
            include_bytes!("../../../../../examples/whatsapp/multilinea.txt").as_slice(),
        ),
        (
            "barrera.txt",
            include_bytes!("../../../../../examples/whatsapp/barrera.txt").as_slice(),
        ),
        (
            "mezcla.txt",
            include_bytes!("../../../../../examples/whatsapp/mezcla.txt").as_slice(),
        ),
    ] {
        let contract = &expected[name];
        let actual = ImportSession::parse(bytes).and_then(|mut session| {
            session.review_range(
                usize::try_from(contract["range"][0].as_u64().unwrap_or(1)).unwrap(),
                usize::try_from(contract["range"][1].as_u64().unwrap_or(1)).unwrap(),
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
    session.set_date_order(DateOrder::DayMonth).unwrap();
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

/// El aviso del importador y el texto señalado salen de la misma definición
/// de «carácter invisible»: en cada extremo de cada rango, y en sus vecinos
/// de fuera, o están los dos o no está ninguno.
#[test]
fn invisible_warning_and_marked_fragments_share_one_definition() {
    let edges = [
        '\u{200a}', '\u{200b}', '\u{200f}', '\u{2010}', '\u{2029}', '\u{202a}', '\u{202e}',
        '\u{202f}', '\u{205f}', '\u{2060}', '\u{2069}', '\u{206a}', '\u{fefe}', '\u{feff}',
        '\u{ff00}', 'a', ' ',
    ];
    for character in edges {
        let body = format!("antes{character}después");
        let session = parse(&format!("21/12/26, 9:15 - Iris: {body}\n"));
        let record = &session.records()[0];
        let warned = record.warnings.contains(&Warning::Invisible);
        let marked = fragments(&record.text);
        let pointed = marked.contains(&Fragment::Invisible(character));
        assert_eq!(warned, pointed, "U+{:04X}", u32::from(character));
        assert_eq!(warned, marked.len() == 3, "U+{:04X}", u32::from(character));
        // Unidos de nuevo, los trozos son el texto original.
        let joined: String = marked
            .into_iter()
            .map(|fragment| match fragment {
                Fragment::Visible(text) => text,
                Fragment::Invisible(invisible) => invisible.to_string(),
            })
            .collect();
        assert_eq!(joined, record.text);
    }
    assert!(fragments("").is_empty());
    assert_eq!(
        fragments("\u{200e}\u{200f}"),
        [
            Fragment::Invisible('\u{200e}'),
            Fragment::Invisible('\u{200f}')
        ]
    );
}

/// Los extremos que anuncia la conversación son los que acepta la revisión.
#[test]
fn range_bounds_are_the_ones_review_accepts() {
    let mut session = parse(&lines(5));
    let (first, last) = session.range_bounds().unwrap();
    assert_eq!((first, last), (1, 5));
    assert!(session.review_range(first, first).is_ok());
    assert!(session.review_range(last, last).is_ok());
    assert!(session.review_range(first, last).is_ok());
    assert_eq!(
        session.review_range(first - 1, first).err(),
        Some(ImportError::Range)
    );
    assert_eq!(
        session.review_range(last, last + 1).err(),
        Some(ImportError::Range)
    );
}

/// Los extremos son registros que pueden entrar en un tramo: una barrera al
/// principio o al final queda fuera, y sin ningún registro apto no hay extremos.
#[test]
fn range_bounds_skip_leading_and_trailing_barriers() {
    let mut session = parse(&lines(5));
    session.mark_barrier(1).unwrap();
    session.mark_barrier(5).unwrap();
    assert_eq!(session.range_bounds(), Some((2, 4)));
    let (first, last) = session.range_bounds().unwrap();
    assert!(session.review_range(first, last).is_ok());
    // Rebasar un extremo es cruzar una barrera: la revisión lo rechaza.
    assert_eq!(
        session.review_range(first - 1, first).err(),
        Some(ImportError::Barrier)
    );
    assert_eq!(
        session.review_range(last, last + 1).err(),
        Some(ImportError::Barrier)
    );
    for record in 2..=4 {
        session.mark_barrier(record).unwrap();
    }
    assert_eq!(session.range_bounds(), None);
}
