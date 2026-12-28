import os

/// Único destino nativo. Su entrada es un enum cerrado sin datos del usuario.
struct SystemDiagnostics: DiagnosticSink {
    private let logger = Logger(subsystem: "org.sealedlines.verify", category: "diagnostics")

    func record(_ event: DiagnosticEvent) {
        if event == .cameraUnavailable {
            logger.warning("verify.failure \(event.rawValue, privacy: .public)")
        } else {
            logger.error("verify.failure \(event.rawValue, privacy: .public)")
        }
    }
}
