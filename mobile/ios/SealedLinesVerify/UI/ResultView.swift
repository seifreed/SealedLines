import SwiftUI

/// Pantalla del veredicto: pinta un `Report`, la referencia escrita para cotejar
/// y el resultado del cotejo. La referencia y su resultado vienen siempre juntos
/// del estado, así que lo que se lee al lado del campo es de lo que hay escrito
/// en él.
struct ResultView: View {
    let shell: Shell
    let report: Report

    var body: some View {
        let texts = shell.catalog
        let verdict = Verdict(report)
        Page {
            heading(verdict, texts)
            if verdict.showsReceipt {
                reference(texts)
                positions(texts)
            }
            ActionButton(title: texts.text(.again), prominent: !verdict.showsReceipt) {
                shell.home()
            }
            .padding(.top, 16)
        }
    }

    // MARK: - Veredicto

    @ViewBuilder
    private func heading(_ verdict: Verdict, _ texts: Catalog) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            // El icono acompaña al título; el veredicto no depende del color.
            Image(systemName: verdict.symbol)
                .font(.title.bold())
                .foregroundStyle(Self.tint(verdict.status))
                .accessibilityHidden(true)
            Heading(text: texts.text(verdict.title))
        }
        Paragraph(text: texts.text(verdict.explanation))
        if let code = verdict.code {
            Text(texts.text(code))
                .font(.callout.monospaced())
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private static func tint(_ status: Report.Status) -> Color {
        switch status {
        case .verified: Theme.brandText
        case .unsupported: .secondary
        case .rejected: .red
        }
    }

    // MARK: - Referencia y cotejo

    @ViewBuilder
    private func reference(_ texts: Catalog) -> some View {
        Heading(text: texts.text(.referenceTitle), section: true)
        Text(verbatim: report.receiptId)
            .font(.body.monospaced())
            .frame(maxWidth: .infinity, alignment: .leading)
            // La referencia se coteja letra a letra: así la dice el lector de pantalla.
            .speechSpellsOutCharacters()
        Paragraph(text: texts.text(.referenceHelp))
        Text(texts.text(.referenceLabel))
            .font(.subheadline.weight(.semibold))
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityHidden(true)
        ReferenceField(
            text: shell.state.reference,
            label: texts.text(.referenceLabel),
            typed: shell.typed,
            done: shell.compare
        )
        .frame(minHeight: 44)
        // Sin nada escrito no hay qué cotejar: la acción se ve apagada.
        ActionButton(title: texts.text(.compare), prominent: true, enabled: shell.state.canCompare) {
            shell.compare()
        }
        StatusText(
            text: Texts.comparison(shell.state.comparison).map(texts.text), turn: shell.state.comparisons,
            voice: texts.voice)
    }

    // MARK: - Posiciones

    @ViewBuilder
    private func positions(_ texts: Catalog) -> some View {
        Heading(text: texts.text(.linesTitle), section: true)
        Paragraph(text: texts.summary(report))
        ForEach(report.positions, id: \.position) { line in
            LineView(line: line, texts: texts, copy: shell.copy)
            Divider()
        }
    }
}

/// Una posición: rótulo y, si está revelada, el texto que se firmó, con cada
/// carácter señalado por el núcleo escrito por su código.
private struct LineView: View {
    let line: Report.Line
    let texts: Catalog
    let copy: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let content = line.content {
                let label = texts.label(revealed: line.position, alias: content.alias)
                Text(label.attributed())
                    .font(.subheadline.weight(.semibold))
                    .accessibilityLabel(label.spoken)
                SensitiveText(shown: Shown.of(content.text, named: texts.marked), copy: copy)
            } else {
                Text(texts.label(private: line.position))
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 6)
    }
}
