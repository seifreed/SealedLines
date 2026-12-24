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
        Page {
            verdict(texts)
            if report.status == .verified {
                reference(texts)
                lines(texts)
            }
            ActionButton(title: texts.text(.again), prominent: report.status != .verified) {
                shell.home()
            }
            .padding(.top, 16)
        }
    }

    // MARK: - Veredicto

    @ViewBuilder
    private func verdict(_ texts: Catalog) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            // El icono acompaña al título; el veredicto no depende del color.
            Image(systemName: symbol)
                .font(.title.bold())
                .foregroundStyle(tint)
                .accessibilityHidden(true)
            Heading(text: texts.text(title))
        }
        Paragraph(text: texts.text(explanation))
        if report.status == .rejected {
            Text(texts.text(.errorCode, report.code))
                .font(.callout.monospaced())
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var title: TextKey {
        switch report.status {
        case .verified: .verifiedTitle
        case .unsupported: .unsupportedTitle
        case .rejected: .rejectedTitle
        }
    }

    private var explanation: TextKey {
        switch report.status {
        case .verified: .verifiedBody
        case .unsupported: Texts.unsupported(report.kind)
        case .rejected: Texts.rejection(report.code)
        }
    }

    private var symbol: String {
        switch report.status {
        case .verified: "checkmark.seal.fill"
        case .unsupported: "questionmark.folder.fill"
        case .rejected: "xmark.octagon.fill"
        }
    }

    private var tint: Color {
        switch report.status {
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
        ActionButton(title: texts.text(.compare), prominent: true) {
            shell.compare()
        }
        Status(text: Texts.comparison(shell.state.comparison).map(texts.text))
    }

    // MARK: - Posiciones

    @ViewBuilder
    private func lines(_ texts: Catalog) -> some View {
        Heading(text: texts.text(.linesTitle), section: true)
        Paragraph(
            text: texts.text(
                .linesSummary,
                texts.plural(.linesSummaryRevealed, report.revealed),
                texts.plural(.linesSummaryPrivate, report.hidden)))
        ForEach(report.lines, id: \.position) { line in
            LineView(line: line, texts: texts)
            Divider()
        }
    }
}

/// Una posición: rótulo y, si está revelada, el texto que se firmó, con cada
/// carácter señalado por el núcleo escrito por su código.
private struct LineView: View {
    /// Hueco del alias al componer el rótulo; ningún texto de la aplicación lo trae.
    private static let hole = "\u{0}"

    let line: Report.Line
    let texts: Catalog

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let content = line.content {
                let label = label(content.alias)
                Text(label.attributed())
                    .font(.subheadline.weight(.semibold))
                    .accessibilityLabel(label.spoken)
                SensitiveText(shown: Shown.of(content.text, named: texts.marked))
            } else {
                Text(texts.text(.linePrivate, String(line.position)))
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 6)
    }

    /// El rótulo se compone alrededor de un hueco, para saber dónde cae el alias
    /// sin buscarlo en un texto que puede repetirlo.
    private func label(_ alias: [Segment]) -> Shown {
        let frame = texts.text(.lineRevealed, String(line.position), Self.hole)
        let shown = Shown.of(alias, named: texts.marked)
        guard let gap = frame.range(of: Self.hole) else {
            return shown.within(before: frame + " ", after: "")
        }
        return shown.within(before: String(frame[..<gap.lowerBound]), after: String(frame[gap.upperBound...]))
    }
}
