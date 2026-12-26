import SwiftUI
import UniformTypeIdentifiers

/// Inicio: abrir un archivo, leer códigos y lo que la comprobación demuestra.
struct HomeView: View {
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
        // Cualquier archivo: quien lo envía decide su nombre y su tipo. El
        // selector lo entrega en su sitio, sin copiarlo a la aplicación.
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.data], onCompletion: shell.chosen)
    }

    /// Selector de idioma. Cada idioma se nombra en ese mismo idioma. Con la
    /// letra de accesibilidad el rótulo y el selector no caben en una línea, y
    /// el nombre del idioma se partía letra a letra: van uno debajo del otro.
    @ViewBuilder
    private func languages(_ texts: Catalog) -> some View {
        let label = Text(texts.text(.languageLabel)).font(.body.weight(.semibold))
        if textSize.isAccessibilitySize {
            VStack(alignment: .leading) {
                label
                picker(texts)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            LabeledContent {
                picker(texts)
            } label: {
                label
            }
        }
    }

    private func picker(_ texts: Catalog) -> some View {
        Picker(
            texts.text(.languageLabel),
            selection: Binding(get: { shell.language }, set: { shell.choose($0) })
        ) {
            Text(texts.text(.languageSystem)).tag(Language?.none)
            ForEach(shell.languages, id: \.self) { language in
                Text(verbatim: language.ownName).tag(Language?.some(language))
            }
        }
        .pickerStyle(.menu)
        .tint(Theme.brandText)
        // El selector es el del sistema, con su tamaño; su fila mide un objetivo táctil.
        .frame(minHeight: Theme.targetHeight)
    }
}
