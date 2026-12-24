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
        case Report.internal: .rejectMobileInternal
        case Report.unreadable: .rejectMobileUnreadable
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
