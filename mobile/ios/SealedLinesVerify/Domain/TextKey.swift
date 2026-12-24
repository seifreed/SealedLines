/// Claves de texto de la aplicación: los mismos nombres que en
/// `mobile/android/app/src/main/res/values/strings.xml`. Los textos los traen
/// los archivos de idioma de `Resources/Localization/`.
enum TextKey: String, CaseIterable, Sendable {
    // Inicio
    case homeTitle = "home_title"
    case homeIntro = "home_intro"
    case openFile = "open_file"
    case scanCodes = "scan_codes"
    case disclaimerTitle = "disclaimer_title"
    case disclaimer
    case scope
    case working
    case fileUnreadable = "file_unreadable"

    // Selector de idioma
    case languageLabel = "language_label"
    case languageSystem = "language_system"

    // Lectura con la cámara
    case scanTitle = "scan_title"
    case scanHint = "scan_hint"
    case scanWaiting = "scan_waiting"
    case scanProgress = "scan_progress"
    case scanCancel = "scan_cancel"
    case cameraPreview = "camera_preview"
    case cameraDenied = "camera_denied"
    case cameraUnavailable = "camera_unavailable"

    // Veredicto
    case verifiedTitle = "verified_title"
    case verifiedBody = "verified_body"
    case rejectedTitle = "rejected_title"
    case unsupportedTitle = "unsupported_title"
    case errorCode = "error_code"
    case referenceTitle = "reference_title"
    case referenceHelp = "reference_help"
    case referenceLabel = "reference_label"
    case compare
    case compareMatched = "compare_matched"
    case compareUnavailable = "compare_unavailable"
    case linesTitle = "lines_title"
    case linesSummaryRevealed = "lines_summary_revealed"
    case linesSummaryPrivate = "lines_summary_private"
    case linesSummary = "lines_summary"
    case lineRevealed = "line_revealed"
    case linePrivate = "line_private"
    case markedCharacter = "marked_character"
    case again

    // Archivos que no son una entrega inicial
    case unsupportedGrant = "unsupported_grant"
    case unsupportedRequest = "unsupported_request"
    case unsupportedOther = "unsupported_other"

    // Rechazos del verificador
    case rejectProtoFormat = "reject_proto_format"
    case rejectProtoVersion = "reject_proto_version"
    case rejectProtoLimit = "reject_proto_limit"
    case rejectProtoProfile = "reject_proto_profile"
    case rejectProtoDraft = "reject_proto_draft"
    case rejectProtoInternal = "reject_proto_internal"
    case rejectProtoSignature = "reject_proto_signature"
    case rejectProtoUnknownReceipt = "reject_proto_unknown_receipt"
    case rejectProtoReceiptConflict = "reject_proto_receipt_conflict"
    case rejectProtoCompareMismatch = "reject_proto_compare_mismatch"
    case rejectProtoRequestMismatch = "reject_proto_request_mismatch"
    case rejectProtoAlreadyExposed = "reject_proto_already_exposed"
    case rejectProtoStalePreview = "reject_proto_stale_preview"
    case rejectProtoConsentRequired = "reject_proto_consent_required"
    case rejectProtoFiller = "reject_proto_filler"
    case rejectMobileInternal = "reject_mobile_internal"
    case rejectMobileUnreadable = "reject_mobile_unreadable"
    case rejectUnknown = "reject_unknown"

    // Avisos del lector de códigos
    case noticeQrEmpty = "notice_qr_empty"
    case noticeQrTooLarge = "notice_qr_too_large"
    case noticeQrFrame = "notice_qr_frame"
    case noticeQrVersion = "notice_qr_version"
    case noticeQrForeign = "notice_qr_foreign"
    case noticeQrDigest = "notice_qr_digest"
    case noticeQrImage = "notice_qr_image"
    case noticeUnknown = "notice_unknown"

    /// Claves que se resuelven por cantidad (plurales), con un número.
    static let plurals: Set<TextKey> = [.linesSummaryRevealed, .linesSummaryPrivate]
}
