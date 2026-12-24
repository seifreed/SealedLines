import SwiftUI

/// Lectura con la cámara: la imagen, el progreso que cuenta el núcleo y cómo
/// cancelar. Con la pantalla apaisada la imagen va a un lado y el texto al otro.
struct ScanView: View {
    let shell: Shell

    var body: some View {
        GeometryReader { space in
            let wide = space.size.width > space.size.height
            if wide {
                HStack(spacing: 0) {
                    preview(wide: true).padding(12)
                    Page { texts(wide: true) }.frame(width: min(space.size.width * 0.45, Theme.readableWidth))
                }
            } else {
                Page {
                    texts(wide: false)
                    preview(wide: false).frame(maxHeight: space.size.height * 0.55)
                    cancel
                }
            }
        }
    }

    /// Apaisada, «Cancelar» va con el texto; de pie, debajo de la imagen.
    @ViewBuilder
    private func texts(wide: Bool) -> some View {
        let catalog = shell.catalog
        Heading(text: catalog.text(.scanTitle))
        Paragraph(text: catalog.text(.scanHint))
        Status(text: status)
        if wide {
            cancel
        }
    }

    private var cancel: some View {
        ActionButton(title: shell.catalog.text(.scanCancel)) {
            shell.home()
        }
    }

    private var status: String {
        let catalog = shell.catalog
        let progress = shell.state.progress
        switch progress.status {
        case .partial:
            return catalog.text(.scanProgress, String(progress.received), String(progress.total))
        case .notice:
            return catalog.text(Texts.notice(progress.code))
        case .idle, .complete:
            return catalog.text(.scanWaiting)
        }
    }

    @ViewBuilder
    private func preview(wide: Bool) -> some View {
        Group {
            if let camera = shell.camera {
                CameraPreview(camera: camera)
            } else {
                Color.black
            }
        }
        // La imagen de la cámara es 16:9; de pie se ve girada.
        .aspectRatio(wide ? 16.0 / 9.0 : 9.0 / 16.0, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: 12))
        .frame(maxWidth: .infinity)
        .accessibilityElement()
        .accessibilityLabel(shell.catalog.text(.cameraPreview))
        .accessibilityAddTraits(.isImage)
    }
}

/// La vista de la cámara dentro de SwiftUI.
private struct CameraPreview: UIViewRepresentable {
    let camera: Camera

    func makeUIView(context: Context) -> UIView {
        let view = camera.makePreview() ?? UIView()
        view.backgroundColor = .black
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {}
}
