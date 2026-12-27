import SwiftUI
import UniformTypeIdentifiers

/// Inicio: abrir un archivo, leer códigos y lo que la comprobación demuestra.
struct HomeView: View {
    /// Lo que el selector de documentos deja elegir: cualquier archivo. Quien
    /// envía una entrega decide su nombre y su tipo.
    static let pickable: [UTType] = [.data]

    let shell: Shell
    @State private var choosing = false
    /// El tamaño de letra que la persona ha elegido en el sistema.
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let texts = shell.catalog
        Page {
            Heading(text: texts.text(.homeTitle))
            Paragraph(text: texts.text(.homeIntro))
            if shell.state.notice == .working {
                ProgressView().accessibilityHidden(true)
            }
            StatusText(text: Texts.home(shell.state.notice).map(texts.text), voice: texts.voice)
            ActionButton(title: texts.text(.openFile), prominent: true) {
                choosing = true
            }
            ActionButton(title: texts.text(.scanCodes)) {
                shell.scan()
            }
            Heading(text: texts.text(.disclaimerTitle), section: true)
            Paragraph(text: texts.text(.disclaimer))
            Paragraph(text: texts.text(.scope))
            if !shell.languages.isEmpty {
                languages(texts).padding(.top, 16)
            }
        }
        // El selector entrega el archivo en su sitio, sin copiarlo a la aplicación.
        .fileImporter(isPresented: $choosing, allowedContentTypes: Self.pickable, onCompletion: shell.chosen)
    }

    /// Selector de idioma. Cada idioma se nombra en ese mismo idioma. Con la
    /// letra de accesibilidad el rótulo y el selector no caben en una línea, y
    /// el nombre del idioma se partía letra a letra: van uno debajo del otro.
    @ViewBuilder
    private func languages(_ texts: Catalog) -> some View {
        // El rótulo se ve; al lector de pantalla se lo dice el propio selector.
        let label = Text(texts.text(.languageLabel)).font(.body.weight(.semibold)).accessibilityHidden(true)
        if textSize.isAccessibilitySize {
            VStack(alignment: .leading) {
                label
                selector(texts)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            LabeledContent {
                selector(texts)
            } label: {
                label
            }
        }
    }

    private func selector(_ texts: Catalog) -> some View {
        LanguageMenu(
            label: texts.text(.languageLabel),
            options: [LanguageMenu.Option(title: texts.text(.languageSystem), language: nil)]
                + shell.languages.map { LanguageMenu.Option(title: $0.ownName, language: $0) },
            chosen: shell.language,
            choose: shell.choose)
    }
}
