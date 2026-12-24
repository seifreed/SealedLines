/// Tamaños de imagen que se le pueden pedir a la cámara, de mayor a menor.
enum CaptureSize: CaseIterable, Sendable {
    case hd1920x1080
    case hd1280x720
    case vga640x480
    case cif352x288

    var width: Int {
        switch self {
        case .hd1920x1080: 1920
        case .hd1280x720: 1280
        case .vga640x480: 640
        case .cif352x288: 352
        }
    }

    var height: Int {
        switch self {
        case .hd1920x1080: 1080
        case .hd1280x720: 720
        case .vga640x480: 480
        case .cif352x288: 288
        }
    }

    var pixels: Int {
        width * height
    }

    /// El mayor tamaño que el núcleo admite y la cámara ofrece: más detalle
    /// para los códigos. `nil` si no hay ninguno.
    static func pick(pixelLimit: Int, offered: (CaptureSize) -> Bool) -> CaptureSize? {
        allCases
            .filter { $0.pixels <= pixelLimit && offered($0) }
            .max { $0.pixels < $1.pixels }
    }

    /// Una imagen de ese tamaño se puede entregar al núcleo.
    static func fits(width: Int, height: Int, pixelLimit: Int) -> Bool {
        width > 0 && height > 0 && width <= pixelLimit / height
    }
}
