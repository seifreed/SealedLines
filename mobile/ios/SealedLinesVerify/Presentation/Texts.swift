/// Texto de cada código que envía el núcleo. El núcleo no redacta: manda una
/// clave estable y los archivos de idioma la escriben en el idioma de la
/// persona. Un código desconocido tiene un texto genérico, nunca uno vacío.
enum Texts {
    /// Clave del rechazo del verificador con ese código.
    static func rejection(_ code: String) -> TextKey {
        switch code {
        case "PROTO_FORMAT": .rejectProtoFormat
        case "PROTO_VERSION": .rejectProtoVersion
        case "PROTO_LIMIT": .rejectProtoLimit
        case "PROTO_PROFILE": .rejectProtoProfile
        case "PROTO_DRAFT": .rejectProtoDraft
        case "PROTO_INTERNAL": .rejectProtoInternal
        case "PROTO_SIGNATURE": .rejectProtoSignature
        case "PROTO_UNKNOWN_RECEIPT": .rejectProtoUnknownReceipt
        case "PROTO_RECEIPT_CONFLICT": .rejectProtoReceiptConflict
        case "PROTO_COMPARE_MISMATCH": .rejectProtoCompareMismatch
        case "PROTO_REQUEST_MISMATCH": .rejectProtoRequestMismatch
        case "PROTO_ALREADY_EXPOSED": .rejectProtoAlreadyExposed
        case "PROTO_STALE_PREVIEW": .rejectProtoStalePreview
        case "PROTO_CONSENT_REQUIRED": .rejectProtoConsentRequired
        case "PROTO_FILLER": .rejectProtoFiller
        case BoundaryCode.internal: .rejectMobileInternal
        case BoundaryCode.unreadable: .rejectMobileUnreadable
        default: .rejectUnknown
        }
    }

    /// Clave del aviso del lector de códigos con ese código.
    static func notice(_ code: String) -> TextKey {
        switch code {
        case "QR_EMPTY": .noticeQrEmpty
        case "QR_TOO_LARGE": .noticeQrTooLarge
        case "QR_FRAME": .noticeQrFrame
        case "QR_VERSION": .noticeQrVersion
        case "QR_FOREIGN": .noticeQrForeign
        case "QR_DIGEST": .noticeQrDigest
        case "QR_IMAGE": .noticeQrImage
        default: .noticeUnknown
        }
    }

    /// Clave que explica un archivo que no es una entrega inicial.
    static func unsupported(_ kind: String) -> TextKey {
        switch kind {
        case "grant": .unsupportedGrant
        case "request": .unsupportedRequest
        default: .unsupportedOther
        }
    }

    /// Clave del resultado de un cotejo; `nil` si todavía no se ha cotejado.
    static func comparison(_ comparison: Comparison) -> TextKey? {
        switch comparison.status {
        case .matched: .compareMatched
        case .mismatch, .failed: rejection(comparison.code)
        case .unavailable: .compareUnavailable
        case .none: nil
        }
    }

    /// Clave del aviso de la pantalla de inicio; `nil` si no hay aviso.
    static func home(_ notice: ViewState.Notice) -> TextKey? {
        switch notice {
        case .working: .working
        case .fileUnreadable: .fileUnreadable
        case .cameraDenied: .cameraDenied
        case .cameraUnavailable: .cameraUnavailable
        case .none: nil
        }
    }
}

/// Un texto de la aplicación con los valores de sus huecos, todavía sin idioma.
struct Phrase: Equatable, Sendable {
    let key: TextKey
    let values: [String]

    init(_ key: TextKey, _ values: String...) {
        self.key = key
        self.values = values
    }
}

extension Texts {
    /// Lo que la pantalla de lectura dice del último progreso.
    static func scan(_ progress: ScanEvent) -> Phrase {
        switch progress.status {
        case .partial: Phrase(.scanProgress, String(progress.received), String(progress.total))
        case .notice: Phrase(notice(progress.code))
        case .idle, .complete: Phrase(.scanWaiting)
        }
    }
}

/// Lo que la pantalla del veredicto dice de un informe del núcleo: qué título,
/// qué explicación y qué más se enseña. La pantalla lo pinta sin decidir nada.
struct Verdict: Equatable, Sendable {
    let status: Report.Status
    let title: TextKey
    let explanation: TextKey
    /// El código del rechazo, que se enseña tal cual; `nil` si no es un rechazo.
    let code: Phrase?

    init(_ report: Report) {
        status = report.status
        switch report.status {
        case .verified:
            title = .verifiedTitle
            explanation = .verifiedBody
            code = nil
        case .unsupported:
            title = .unsupportedTitle
            explanation = Texts.unsupported(report.kind)
            code = nil
        case .rejected:
            title = .rejectedTitle
            explanation = Texts.rejection(report.code)
            code = Phrase(.errorCode, report.code)
        }
    }

    /// La referencia, el cotejo y las posiciones son solo de una entrega comprobada.
    var showsReceipt: Bool {
        status == .verified
    }

    /// Símbolo del sistema que acompaña al título; el veredicto no depende del color.
    var symbol: String {
        switch status {
        case .verified: "checkmark.seal.fill"
        case .unsupported: "questionmark.folder.fill"
        case .rejected: "xmark.octagon.fill"
        }
    }
}
