import SwiftUI

/// Las tres pantallas: inicio, lectura con la cámara y veredicto. Pinta el
/// `ViewState` de `Shell`. Solo existe la pantalla que se ve: al salir del
/// veredicto sus vistas se destruyen, y con ellas el recibo y la referencia
/// escrita.
struct RootView: View {
    let shell: Shell
    let previews: CameraPreviews

    var body: some View {
        Group {
            switch shell.state.screen {
            case .home:
                HomeView(shell: shell)
            case .scan:
                ScanView(shell: shell, previews: previews)
            case .result:
                if let report = shell.state.report {
                    ResultView(shell: shell, report: report)
                }
            }
        }
        .background(Color(uiColor: .systemBackground))
        .environment(\.locale, shell.catalog.locale)
        // El gesto de «atrás» de la accesibilidad vuelve al inicio.
        .accessibilityAction(.escape) {
            shell.back()
        }
        // Con un idioma elegido aquí que no es el del sistema, el lector de
        // pantalla lee los textos con la voz de ese idioma.
        .onChange(of: shell.catalog.voice, initial: true) { _, voice in
            Voice.speak(in: voice)
        }
        .onChange(of: shell.state.screen) {
            AccessibilityNotification.ScreenChanged().post()
        }
    }
}
