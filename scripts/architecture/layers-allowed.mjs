// Lo que cada capa de la aplicación de iOS puede nombrar del sistema (decisión 0040). Las listas
// de lo prohibido (`layers-forbidden.mjs`) nunca terminan: cada auditoría encontraba otra API que
// guarda, registra o saca el contenido y que nadie había pensado en prohibir. Aquí la regla va al
// revés: una capa solo nombra del sistema lo que está en su lista, y lo que no está, no pasa.
//
// Son nombres del SDK de Apple escritos a mano, y cada uno es un permiso: añadir uno es decidir,
// a la vista de quien revise el cambio, que esa capa puede usarlo. Un permiso que ya no usa
// ninguna fuente se retira (`unusedNames`). Cada lista va en orden alfabético y sin repetir, y
// una prueba lo vigila: así un permiso nuevo se ve en su sitio y no dos veces.

/** @import { SwiftFacts } from "./types.mjs" */

/**
 * Nombres del sistema que una capa puede usar.
 * @typedef {object} Allowed
 * @property {string[]} types Tipos, protocolos, envoltorios de propiedad y funciones de C: todo
 *   lo que empieza por mayúscula, vaya o no tras un punto.
 * @property {string[]} functions Funciones a las que llama sin nada delante: las globales y los
 *   métodos que hereda de un tipo del sistema. Un nombre acabado en `*` vale por todos los que
 *   empiezan así.
 * @property {string[]} members Miembros que usa tras un punto: propiedades, métodos, casos y
 *   modificadores de una vista.
 */

/**
 * Fuente con su capa y lo leído de ella.
 * @typedef {object} Read
 * @property {string} path
 * @property {string} layer
 * @property {SwiftFacts} facts
 */

const words = (/** @type {string} */ text) => text.trim().split(/\s+/);

/**
 * Tipos del lenguaje y de su biblioteca estándar: valores, colecciones y protocolos que no
 * tocan nada fuera de la memoria. Los puede nombrar cualquier capa.
 */
const STANDARD_TYPES = words(`
  Any AnyClass AnyObject Array Bool CaseIterable Character Equatable Error Int Int32 Int64
  MainActor Range Result Scalar Self Sendable Set String Substring Task UInt32 UInt8 Unicode
  Void
`);

/** Miembros de esos tipos: recorrer, buscar y transformar colecciones y textos. */
const STANDARD_MEMBERS = words(`
  allSatisfy append contains count drop dropFirst enumerated filter first firstIndex flatMap
  forEach hasPrefix index indices init isEmpty isNumber keys lowerBound lowercased map prefix range
  rawValue self sorted split success unicodeScalars upperBound utf16 utf8
`);

/**
 * Palabras del lenguaje a las que puede seguir un paréntesis sin que sea una llamada:
 * `private(set)`, `throws(Unreadable)`, `@available(…)`, `#selector(…)`, `for (a, b) in`.
 */
const KEYWORDS = new Set(
  words(`
  any as autoclosure available await case catch convenience defer do else escaping fileprivate
  for func guard if in init inout internal is isolated let nonisolated open private public
  repeat required rethrows return selector some subscript switch throw throws try unowned var
  where while
`),
);

/**
 * Lo que cada capa puede nombrar, además de lo común.
 * @type {Readonly<Record<"Domain" | "Presentation" | "Platform" | "UI" | "App", Allowed>>}
 */
export const ALLOWS = {
  // Lee el JSON del núcleo: nada más.
  Domain: {
    types: words(`
  CFBooleanGetTypeID CFGetTypeID CFNumberIsFloatType Data JSONSerialization NSNumber
`),
    functions: [],
    members: words(`
  int64Value jsonObject value
`),
  },
  // Estado y puertos: datos, direcciones que no abre, un cerrojo y la observación de SwiftUI.
  Presentation: {
    types: words(`
  Data Locale OSAllocatedUnfairLock Observable ObservationIgnored URL
`),
    functions: [],
    members: words(`
  trimmingCharacters whitespacesAndNewlines withLock
`),
  },
  // Los adaptadores: archivos que solo lee, ajustes (la etiqueta del idioma), recursos, avisos,
  // portapapeles y cámara.
  Platform: {
    types: words(`
  AVAuthorizationStatus AVCaptureConnection AVCaptureDevice AVCaptureDeviceInput AVCaptureInput
  AVCaptureOutput AVCaptureSession AVCaptureSessionInterruptionReasonKey AVCaptureVideoDataOutput
  AVCaptureVideoDataOutputSampleBufferDelegate AVCaptureVideoPreviewLayer
  AutoFocusRangeRestriction Bundle CChar CGFloat CMSampleBuffer CMSampleBufferGetImageBuffer
  CVPixelBuffer CVPixelBufferGetBaseAddressOfPlane CVPixelBufferGetBytesPerRowOfPlane
  CVPixelBufferGetHeightOfPlane CVPixelBufferGetWidthOfPlane CVPixelBufferLockBaseAddress
  CVPixelBufferUnlockBaseAddress CocoaError Data DispatchQueue FileHandle FileManager FocusMode
  InterruptionReason KeyPath Locale Logger NSCoder NSFileCoordinator NSKeyValueObservation NSObject
  NSObjectProtocol Name Notification NotificationCenter OSAllocatedUnfairLock OptionsKey Preset
  RotationCoordinator UIPasteboard UIView URL UTType UnsafeMutablePointer UnsafePointer
  UnsafeRawPointer UserDefaults
`),
    functions: words(`
  sealedlines_*
`),
    // `os.Logger` uses `.public` as a privacy level inside interpolation.
    members: words(`
  addInput addObserver addOutput appendingPathComponent assumeIsolated assumingMemoryBound async
  authorizationStatus authorized baseAddress beginConfiguration bindMemory black
  builtInWideAngleCamera bundleIdentifier canAddInput canAddOutput canSetSessionPreset
  commitConfiguration contentsOfDirectory continuousAutoFocus coordinate default
  deletingPathExtension didStartRunningNotification documentDirectory error fileExists fileReadUnknown
  fileReadUnsupportedScheme general get identifier inputs isFileURL
  isMultitaskingCameraAccessEnabled isMultitaskingCameraAccessSupported isRegularFile
  isRegularFileKey lastPathComponent localOnly localizedString near notDetermined observe outputs
  preferredLocalizations public readOnly removeInput removeItem removeObject removeObserver removeOutput
  requestAccess resolvingSymlinksInPath resourceValues runtimeErrorNotification
  sessionPreset set setItems setSampleBufferDelegate standard standardizedFileURL
  startAccessingSecurityScopedResource startRunning stopAccessingSecurityScopedResource
  stopRunning string temporaryDirectory urls userDomainMask userInfo utf8PlainText video
  videoDeviceNotAvailableInBackground videoRotationAngleForHorizonLevelPreview
  videoSettings warning wasInterruptedNotification withLock withUnsafeBytes withoutChanges zero
`),
  },
  // Las vistas: SwiftUI, las tres piezas de UIKit (botón, campo y texto revelado) y la voz del
  // lector de pantalla.
  UI: {
    types: words(`
  AccessibilityNotification AttributedString CGFloat CGSize Color Configuration
  Context Divider Environment EnvironmentKey EnvironmentValues ForEach GeometryReader Group
  HStack Image LabeledContent NSAttributedString NSCoder NSMutableAttributedString
  NSMutableParagraphStyle NSObject NSRange NSString ProgressView ProposedViewSize
  RoundedRectangle ScreenChanged ScrollView Selector State SymbolConfiguration Text
  UIAccessibility UIAction UIApplication UIButton UIColor UIConfigurationTextAttributesTransformer
  UIContentSizeCategory UIFont UIFontMetrics UIImage UIMenu UIMenuElement UITextField
  UITextFieldDelegate UITextRange UITextView UITraitCollection UIView UIViewRepresentable UTType
  VStack View ViewBuilder ZStack
`),
    functions: words(`
  max min select selectAll setContentCompressionResistancePriority
`),
    members: words(`
  accessibilityAction accessibilityAddTraits accessibilityElement accessibilityHidden
  accessibilityLabel accessibilityLanguage accessibilitySpeechLanguage accessibilityValue addAttributes addTarget
  adjustsFontForContentSizeCategory alignment asciiCapable aspectRatio autocapitalizationType
  autocorrectionType background backgroundColor baseBackgroundColor baseForegroundColor
  black bold borderStyle borderedProminent buttonSize callout clear
  clearButtonMode clipShape configuration coordinator dark data defaultLow delegate disabled
  dynamicTypeSize editingChanged environment escape fileImporter firstTextBaseline fit font
  foregroundColor foregroundStyle greatestFiniteMagnitude headline horizontal identifier
  ignoresSafeArea image imagePadding imagePlacement infinity inlinePredictionType interactively intrinsicContentSize
  isAccessibilitySize isEnabled isFinite isHeader
  isImage keyboardType large leading lineFragmentPadding medium menu monospaced
  monospacedSystemFont no off on onChange padding paragraphStyle plain post
  preferredFont preferredSymbolConfigurationForImage primaryActionTriggered red regular required resignFirstResponder returnKeyType
  roundedRect scaledFont scrollDismissesKeyboard secondary semibold
  setContentCompressionResistancePriority setContentHuggingPriority showsMenuAsPrimaryAction size
  small smartDashesType
  smartInsertDeleteType smartQuotesType speechSpellsOutCharacters spellCheckingType
  standardEdit subheadline substring systemBackground tinted title2 title3
  titleTextAttributesTransformer top trailing userInterfaceStyle vertical weight
  whileEditing white writingToolsBehavior zero
`),
  },
  // La raíz de composición: la aplicación, la escena, sus ventanas y las colas.
  App: {
    types: words(`
  ConnectionOptions DispatchQueue ExtensionPointIdentifier NSCoder NSUserActivity
  UIApplication UIApplicationDelegate UIHostingController UIOpenURLContext UIResponder UIScene
  UISceneSession UITraitSceneCaptureState UIViewController UIWindow UIWindowScene
  UIWindowSceneDelegate URL
`),
    functions: [],
    members: words(`
  accessibilityElementsHidden alert async concurrent endEditing isHidden keyboard
  makeKeyAndVisible registerForTraitChanges rootViewController sceneCaptureState
  traitCollection urlContexts windowLevel
`),
  },
};

const upper = (/** @type {string} */ name) => /^\p{Lu}/u.test(name);

/**
 * @param {string[]} list Nombres admitidos; uno acabado en `*` vale por los que empiezan así.
 * @param {string} name
 */
const admits = (list, name) =>
  list.some((entry) =>
    entry.endsWith("*") ? name.startsWith(entry.slice(0, -1)) : entry === name,
  );

/**
 * @param {Read[]} sources
 * @returns {Set<string>} Todo lo que declara la aplicación, en cualquier capa.
 */
const declaredBy = (sources) =>
  new Set(
    sources.flatMap(({ facts }) => [
      ...facts.types,
      ...facts.globals,
      ...facts.members,
      ...facts.extended,
    ]),
  );

/**
 * Lo que una fuente nombra del sistema: lo que no declara ninguna fuente de la aplicación, ni es
 * un parámetro genérico suyo, ni un módulo que importa (o el suyo), ni un nombre que ella misma
 * da a algo.
 * @param {SwiftFacts} facts
 * @param {Set<string>} declared Lo que declara la aplicación, en cualquier capa.
 * @param {string} module Nombre del módulo de la aplicación.
 * @returns {Allowed}
 */
function systemUses(facts, declared, module) {
  const own = new Set([...facts.generics, ...facts.imports, module]);
  const bound = new Set(facts.bound);
  const foreign = (/** @type {string} */ name) => !declared.has(name);
  const called = (/** @type {string} */ name) =>
    !upper(name) && foreign(name) && !bound.has(name) && !KEYWORDS.has(name);
  return {
    types: [...facts.names, ...facts.dotted].filter(
      (name) => upper(name) && foreign(name) && !own.has(name),
    ),
    functions: facts.called.filter(called),
    members: facts.dotted.filter((name) => !upper(name) && foreign(name)),
  };
}

/**
 * @param {Read[]} sources Fuentes de la aplicación, cada una con su capa.
 * @param {ReadonlyMap<string, { allows?: Allowed }>} layers
 * @param {string} module Nombre del módulo de la aplicación.
 * @returns {string[]} Nombres del sistema que cada fuente usa y no están en la lista de su capa.
 */
export function unlistedNames(sources, layers, module) {
  const declared = declaredBy(sources);
  return sources.flatMap(({ path, layer, facts }) => {
    const allowed = layers.get(layer)?.allows;
    if (!allowed) return [];
    const used = systemUses(facts, declared, module);
    /** @type {[string, string[], string[]][]} */
    const kinds = [
      ["tipo", used.types, [...STANDARD_TYPES, ...allowed.types]],
      ["función", used.functions, allowed.functions],
      ["miembro", used.members, [...STANDARD_MEMBERS, ...allowed.members]],
    ];
    return kinds.flatMap(([kind, names, list]) =>
      [...new Set(names)]
        .filter((name) => !admits(list, name))
        .sort()
        .map((name) => `${path}: ${kind} ${name} (${layer})`),
    );
  });
}

/**
 * @param {string} owner Capa de la lista, o `común`.
 * @param {Allowed} list
 * @param {Allowed} used
 * @returns {string[]} Los nombres de la lista que no se usan.
 */
function idle(owner, list, used) {
  /** @type {[string, string[], string[]][]} */
  const kinds = [
    ["tipo", list.types, used.types],
    ["función", list.functions, used.functions],
    ["miembro", list.members, used.members],
  ];
  return kinds.flatMap(([kind, entries, names]) =>
    entries
      .filter((entry) => !names.some((name) => admits([entry], name)))
      .map((entry) => `${owner}: ${kind} ${entry}`),
  );
}

/**
 * Permisos que ya no usa nadie: una lista que los conserva admite mañana lo que hoy no hace falta.
 * @param {Read[]} sources Fuentes de la aplicación, cada una con su capa.
 * @param {ReadonlyMap<string, { allows?: Allowed }>} layers
 * @param {string} module Nombre del módulo de la aplicación.
 * @returns {string[]} Nombres de la lista de cada capa, y de la común, que ninguna fuente usa.
 */
export function unusedNames(sources, layers, module) {
  const declared = declaredBy(sources);
  const usedBy = (/** @type {(layer: string) => boolean} */ wanted) => {
    const uses = sources
      .filter(({ layer }) => wanted(layer))
      .map(({ facts }) => systemUses(facts, declared, module));
    return {
      types: uses.flatMap((use) => use.types),
      functions: uses.flatMap((use) => use.functions),
      members: uses.flatMap((use) => use.members),
    };
  };
  const common = {
    types: STANDARD_TYPES,
    functions: [],
    members: STANDARD_MEMBERS,
  };
  return [
    ...idle(
      "común",
      common,
      usedBy(() => true),
    ),
    ...[...layers].flatMap(([name, { allows }]) =>
      allows
        ? idle(
            name,
            allows,
            usedBy((layer) => layer === name),
          )
        : [],
    ),
  ];
}
