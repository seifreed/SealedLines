/// Códigos cerrados de fallos nativos. Nunca llevan valores de la entrega ni del dispositivo.
enum DiagnosticEvent: String, CaseIterable, Sendable {
    case fileReadFailed = "file_read_failed"
    case coreOpenFailed = "core_open_failed"
    case coreScanFailed = "core_scan_failed"
    case coreCompareFailed = "core_compare_failed"
    case cameraUnavailable = "camera_unavailable"
}

protocol DiagnosticSink: Sendable {
    func record(_ event: DiagnosticEvent)
}
