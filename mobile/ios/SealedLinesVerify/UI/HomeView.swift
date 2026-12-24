import SwiftUI
import UniformTypeIdentifiers

/// Inicio: abrir un archivo, leer códigos y lo que la comprobación demuestra.
struct HomeView: View {
    let shell: Shell
    @State private var choosing = false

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
                languages(texts)
            }
        }
        // Cualquier archivo: quien lo envía decide su nombre y su tipo. El
        // selector lo entrega en su sitio, sin copiarlo a la aplicación.
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.data]) { chosen in
            switch chosen {
            case .success(let url): shell.open(url)
            // El selector no pudo entregarlo: se dice, en vez de no hacer nada.
            case .failure: shell.unreadable()
            }
        }
    }

    /// Selector de idioma. Cada idioma se nombra en ese mismo idioma.
    private func languages(_ texts: Catalog) -> some View {
        LabeledContent {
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
            .frame(minHeight: 44)
        } label: {
            Text(texts.text(.languageLabel)).font(.body.weight(.semibold))
        }
        .padding(.top, 16)
    }
}
