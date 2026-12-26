import SwiftUI
import UIKit

/// Lectura con la cámara: la imagen, el progreso que cuenta el núcleo y cómo
/// cancelar. Con la pantalla apaisada la imagen va a un lado y el texto al otro.
/// Con la letra de accesibilidad las instrucciones llenan la pantalla y la
/// imagen, que es con lo que se apunta a los códigos, quedaba debajo: de pie
/// va entonces arriba y fija, y el texto se desplaza debajo de ella.
struct ScanView: View {
    let shell: Shell
    let previews: CameraPreviews
    /// El tamaño de letra que la persona ha elegido en el sistema.
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        GeometryReader { space in
            if space.size.width > space.size.height {
                HStack(spacing: 0) {
                    preview(wide: true).padding(12)
                    Page { texts(wide: true) }.frame(width: min(space.size.width * 0.45, Theme.readableWidth))
                }
            } else if textSize.isAccessibilitySize {
                VStack {
                    preview(wide: false).frame(height: space.size.height * 0.45)
                    Page {
                        texts(wide: false)
                        cancel
                    }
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
        StatusText(text: catalog.text(Texts.scan(shell.state.progress)), voice: catalog.voice)
        if wide {
            cancel
        }
    }

    private var cancel: some View {
        ActionButton(title: shell.catalog.text(.scanCancel)) {
            shell.home()
        }
    }

    @ViewBuilder
    private func preview(wide: Bool) -> some View {
        Group {
            if let camera = shell.camera {
                CameraPreview(camera: camera, previews: previews)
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

/// Hace la vista con la imagen de una cámara; `nil` si esa cámara no tiene
/// imagen que enseñar. La cámara es del dispositivo y la vista es de aquí: los
/// une la raíz de composición.
typealias CameraPreviews = @MainActor (Camera) -> UIView?

/// La vista de la cámara dentro de SwiftUI.
private struct CameraPreview: UIViewRepresentable {
    let camera: Camera
    let previews: CameraPreviews

    func makeUIView(context: Context) -> UIView {
        let view = previews(camera) ?? UIView()
        view.backgroundColor = .black
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {}
}
