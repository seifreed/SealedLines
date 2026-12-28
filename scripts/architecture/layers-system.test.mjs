// Las API del sistema que cada capa de la aplicación de iOS no puede usar: la red, el estado
// guardado, el registro, la escritura de archivos y las salidas del contenido en ninguna; el
// dispositivo solo en los adaptadores.
import assert from "node:assert/strict";
import { test } from "node:test";
import { adding, failures } from "./fixture.mjs";
import { IOS_SOURCES, LAYERS } from "./layers.mjs";

const IMPORTS = "iOS: módulos importados fuera de la lista de su capa";
const SYSTEM = "iOS: API del sistema que no son de la capa que las usa";
const LISTED = "iOS: nombres del sistema que no están en la lista de su capa";

/**
 * Exige que incumpla la medida nombrada. Lo prohibido por su nombre tampoco está en la lista de
 * lo que su capa puede nombrar, así que esa otra medida incumple a la vez; ninguna más.
 * @param {import("./types.mjs").Inputs} given
 * @param {string} name
 * @returns {string[]} Sus hallazgos.
 */
function onlyFailure(given, name) {
  const failed = failures(given);
  assert.deepEqual(
    Object.keys(failed).filter((other) => other !== LISTED),
    [name],
  );
  return failed[name] ?? [];
}

/**
 * @param {import("./types.mjs").Inputs} given
 * @returns {Record<string, string[]>} Lo que incumple, sin la medida de la lista de permitidos.
 */
function failuresByName(given) {
  return Object.fromEntries(
    Object.entries(failures(given)).filter(([name]) => name !== LISTED),
  );
}

test("las capas que no son adaptadores no tocan el dispositivo", () => {
  /** @type {[string, string][]} */
  const uses = [
    ["let a = FileManager.default", "FileManager"],
    ["let a = try? FileHandle(forReadingFrom: url)", "FileHandle"],
    ["let a = NSFileCoordinator()", "NSFileCoordinator"],
    ["let a = UserDefaults.standard", "UserDefaults"],
    ["let a = Foundation.UserDefaults.standard", "UserDefaults"],
    ["let a = Bundle.main", "Bundle"],
    ["let a = NotificationCenter.default", "NotificationCenter"],
    ["let a = ProcessInfo.processInfo", "ProcessInfo"],
    ["let a = try? Data(contentsOf: url)", "contentsOf"],
    ["let a = try? String(contentsOfFile: path)", "contentsOfFile"],
  ];
  for (const layer of ["Domain", "Presentation", "UI", "App"])
    for (const [code, named] of uses)
      assert.deepEqual(
        onlyFailure(
          adding(
            `${layer}/Bad.swift`,
            `import Foundation\nfunc bad(_ url: URL, _ path: String) { ${code} }`,
          ),
          SYSTEM,
        ),
        [`${IOS_SOURCES}/${layer}/Bad.swift: ${named} (${layer})`],
        `${layer}: ${code}`,
      );
  // El portapapeles y la cámara vienen de módulos que no todas las capas importan: donde
  // sí se pueden importar, los impide esta medida.
  for (const layer of ["UI", "App"])
    assert.deepEqual(
      onlyFailure(
        adding(
          `${layer}/Bad.swift`,
          "import UIKit\nfunc bad() { UIPasteboard.general.string = nil }",
        ),
        SYSTEM,
      ),
      [`${IOS_SOURCES}/${layer}/Bad.swift: UIPasteboard (${layer})`],
    );
  for (const layer of ["Domain", "Presentation", "UI", "App"]) {
    const failed = failuresByName(
      adding(
        `${layer}/Bad.swift`,
        "import AVFoundation\nfunc bad() { _ = AVCaptureSession(); _ = AVCaptureDevice.default(for: .video) }",
      ),
    );
    assert.deepEqual(failed[SYSTEM], [
      `${IOS_SOURCES}/${layer}/Bad.swift: AVCaptureDevice (${layer})`,
      `${IOS_SOURCES}/${layer}/Bad.swift: AVCaptureSession (${layer})`,
    ]);
    assert.deepEqual(Object.keys(failed).sort(), [IMPORTS, SYSTEM].sort());
  }
});

test("un adaptador sí toca el dispositivo", () => {
  assert.deepEqual(
    failures(
      adding(
        "Platform/Good.swift",
        "import AVFoundation\nimport UIKit\nfunc good(_ url: URL) { _ = FileManager.default; _ = UserDefaults.standard; _ = Bundle.self; _ = NotificationCenter.default; _ = try? FileHandle(forReadingFrom: url); _ = UIPasteboard.general; _ = AVCaptureSession() }",
      ),
    ),
    {},
  );
});

test("ninguna capa lee una dirección que puede ser remota, tampoco un adaptador", () => {
  forbidden(LAYERS.keys(), [
    ["let a = try? Data(contentsOf: url)", "contentsOf"],
    ["let a = try? String(contentsOfFile: path)", "contentsOfFile"],
  ]);
});

test("ninguna capa usa la red ni guarda el estado de la pantalla", () => {
  /** @type {[string, string, string][]} */
  const uses = [
    ["Foundation", "let a = URLSession.shared", "URLSession"],
    [
      "Foundation",
      "let a = URLSessionConfiguration.ephemeral",
      "URLSessionConfiguration",
    ],
    ["Foundation", "let a = URLRequest(url: url)", "URLRequest"],
    [
      "Foundation",
      "let a = NSUbiquitousKeyValueStore.default",
      "NSUbiquitousKeyValueStore",
    ],
    [
      "Foundation",
      "let a = NSKeyedArchiver(requiringSecureCoding: true)",
      "NSKeyedArchiver",
    ],
    ["Foundation", "let a = NSKeyedUnarchiver.self", "NSKeyedUnarchiver"],
    ["Foundation", "let a = SecItemAdd(query, nil)", "SecItemAdd"],
    ["Foundation", "let a = SecItemUpdate(query, query)", "SecItemUpdate"],
    [
      "Foundation",
      "CFPreferencesSetAppValue(key, value, app)",
      "CFPreferencesSetAppValue",
    ],
  ];
  for (const layer of LAYERS.keys())
    for (const [module, code, named] of uses)
      assert.deepEqual(
        onlyFailure(
          adding(
            `${layer}/Bad.swift`,
            `import ${module}\nfunc bad(_ url: URL) { ${code} }`,
          ),
          SYSTEM,
        ),
        [`${IOS_SOURCES}/${layer}/Bad.swift: ${named} (${layer})`],
        `${layer}: ${code}`,
      );
  for (const layer of ["UI", "App"])
    for (const wrapper of ["AppStorage", "SceneStorage"])
      assert.deepEqual(
        onlyFailure(
          adding(
            `${layer}/Bad.swift`,
            `import SwiftUI\nstruct Bad: View { @${wrapper}("referencia") var kept = ""\n var body: some View { Text(kept) } }`,
          ),
          SYSTEM,
        ),
        [`${IOS_SOURCES}/${layer}/Bad.swift: ${wrapper} (${layer})`],
      );
});

/**
 * Exige que cada uso incumpla en cada capa, y solo esa medida. La medida lee el texto y no
 * compila: no hace falta el `import` del módulo que trae cada nombre.
 * @param {Iterable<string>} layers
 * @param {[string, string][]} uses Código y el nombre que debe delatarlo.
 */
function forbidden(layers, uses) {
  for (const layer of layers)
    for (const [code, named] of uses)
      assert.deepEqual(
        onlyFailure(
          adding(
            `${layer}/Bad.swift`,
            `import Foundation\nfunc bad(_ url: URL, _ data: Data, _ text: String, _ path: String, _ owner: Owner, _ provider: Provider) { ${code} }`,
          ),
          SYSTEM,
        ),
        [`${IOS_SOURCES}/${layer}/Bad.swift: ${named} (${layer})`],
        `${layer}: ${code}`,
      );
}

test("ninguna capa usa la red por otros nombres ni por una vista que carga una dirección", () => {
  forbidden(LAYERS.keys(), [
    ["let a = URLSessionTask.self", "URLSessionTask"],
    ["let a = URLSessionWebSocketTask.self", "URLSessionWebSocketTask"],
    ["let a = NSURLSession.shared", "NSURLSession"],
    ["let a = NSURLSessionConfiguration.self", "NSURLSessionConfiguration"],
    ["let a = NSURLConnection.self", "NSURLConnection"],
    ['let a = NWConnection(host: "h", port: 1, using: .tcp)', "NWConnection"],
    ["let a = AsyncImage(url: url)", "AsyncImage"],
    ["let a = WKWebView()", "WKWebView"],
    ["let a = SFSafariViewController(url: url)", "SFSafariViewController"],
  ]);
});

test("ninguna capa registra nada ni escribe en la salida estándar", () => {
  forbidden(LAYERS.keys(), [
    ["print(text)", "print"],
    ["Swift.print(text)", "print"],
    ["debugPrint(text)", "debugPrint"],
    ["dump(data)", "dump"],
    ['NSLog("%@", text)', "NSLog"],
    ['NSLogv("%@", getVaList([text]))', "NSLogv"],
    ['os_log("%{public}@", text)', "os_log"],
    ['os_signpost(.event, log: .default, name: "leer")', "os_signpost"],
    ['let a = Logger(subsystem: "s", category: "c")', "Logger"],
    ["let a = os.Logger()", "Logger"],
    ['let a = OSLog(subsystem: "s", category: "c")', "OSLog"],
    ["let a = OSSignposter()", "OSSignposter"],
    ["fputs(text, stderr)", "fputs"],
    ["puts(text)", "puts"],
  ]);
});

test("solo el adaptador cerrado de diagnóstico puede usar el logger nativo", () => {
  assert.deepEqual(
    onlyFailure(
      adding(
        "Platform/Other.swift",
        'import os\nlet logger = Logger(subsystem: "s", category: "c")',
      ),
      SYSTEM,
    ),
    [`${IOS_SOURCES}/Platform/Other.swift: Logger (Platform)`],
  );
  assert.deepEqual(
    failures(
      adding(
        "Platform/Diagnostics.swift",
        'import os\nlet logger = Logger(subsystem: "s", category: "c")\nlogger.error("fixed")',
      ),
    ),
    {},
  );
});

test("ninguna capa escribe un archivo, tampoco un adaptador", () => {
  forbidden(LAYERS.keys(), [
    ["try? data.write(to: url)", "write"],
    [
      "try? text.write(toFile: text, atomically: true, encoding: .utf8)",
      "write",
    ],
    ["let a = OutputStream(url: url, append: false)", "OutputStream"],
    ['let a = fopen(text, "w")', "fopen"],
    ["fwrite(text, 1, 1, stdout)", "fwrite"],
    [
      "let a = Text(text).fileExporter(isPresented: shown, item: text) { _ in }",
      "fileExporter",
    ],
    [
      "let a = Text(text).fileMover(isPresented: shown, file: url) { _ in }",
      "fileMover",
    ],
    [
      "UIImageWriteToSavedPhotosAlbum(image, nil, nil, nil)",
      "UIImageWriteToSavedPhotosAlbum",
    ],
  ]);
  // `FileManager` ya delata a quien no es un adaptador; en un adaptador, lo delata crear.
  assert.deepEqual(
    onlyFailure(
      adding(
        "Platform/Bad.swift",
        "import Foundation\nfunc bad(_ path: String, _ data: Data) { _ = FileManager.default.createFile(atPath: path, contents: data) }",
      ),
      SYSTEM,
    ),
    [`${IOS_SOURCES}/Platform/Bad.swift: createFile (Platform)`],
  );
});

test("ninguna capa saca el contenido por compartir, enlaces, arrastre, impresión o selección de SwiftUI", () => {
  forbidden(LAYERS.keys(), [
    ["let a = ShareLink(item: text)", "ShareLink"],
    ["let a = Link(text, destination: url)", "Link"],
    [
      "let a = UIActivityViewController(activityItems: [text], applicationActivities: nil)",
      "UIActivityViewController",
    ],
    [
      "let a = UIDocumentInteractionController(url: url)",
      "UIDocumentInteractionController",
    ],
    ["@Environment(\\.openURL) var go", "openURL"],
    ["let a = OpenURLAction { _ in .handled }", "OpenURLAction"],
    ["let a = Text(text).textSelection(.enabled)", "textSelection"],
    ["let a = Text(text).draggable(text)", "draggable"],
    ["let a = Text(text).onDrag { provider }", "onDrag"],
    ["let a = NSItemProvider(object: text as NSString)", "NSItemProvider"],
    ["let a = UIDragInteraction(delegate: owner)", "UIDragInteraction"],
    ["let a = Text(text).copyable([text])", "copyable"],
    ["let a = Text(text).cuttable(for: String.self) { [text] }", "cuttable"],
    [
      "let a = UIPrintInteractionController.shared",
      "UIPrintInteractionController",
    ],
    ["let a = UIPrintInfo.printInfo()", "UIPrintInfo"],
    ['let a = Text(text).userActivity("ver") { _ in }', "userActivity"],
  ]);
});

test("solo la raíz de composición nombra la actividad del sistema, para decir que no hay ninguna", () => {
  forbidden(
    ["Domain", "Presentation", "Platform", "UI"],
    [['let a = NSUserActivity(activityType: "ver")', "NSUserActivity"]],
  );
  assert.deepEqual(
    failures(
      adding(
        "App/Good.swift",
        "import UIKit\nfunc none(_ scene: UIScene) -> NSUserActivity? { nil }",
      ),
    ),
    {},
  );
});

test("solo un adaptador lee una dirección por un flujo", () => {
  forbidden(
    ["Domain", "Presentation", "UI", "App"],
    [
      ["let a = InputStream(url: url)", "InputStream"],
      ["let a = url.resourceBytes", "resourceBytes"],
    ],
  );
  // A un adaptador no se le prohíben por su nombre, pero hoy ninguno los usa y no están en la
  // lista de lo que `Platform` puede nombrar: quien los necesite tendrá que añadirlos.
  const adapter = failures(
    adding(
      "Platform/Good.swift",
      "import Foundation\nfunc good(_ url: URL) { _ = InputStream(url: url); _ = url.resourceBytes }",
    ),
  );
  assert.deepEqual(adapter, {
    [LISTED]: [
      `${IOS_SOURCES}/Platform/Good.swift: tipo InputStream (Platform)`,
      `${IOS_SOURCES}/Platform/Good.swift: miembro resourceBytes (Platform)`,
    ],
  });
});

test("el adaptador de diagnóstico usa la marca pública de privacidad de os.Logger", () => {
  assert.deepEqual(
    failures(
      adding(
        "Platform/Diagnostics.swift",
        'import os\nstruct Diagnostics { let logger = Logger(subsystem: "s", category: "c")\nfunc log() { logger.error("failure \\(1, privacy: .public)") } }',
      ),
    ),
    {},
  );
});

test("un nombre que solo empieza o acaba como uno prohibido no incumple", () => {
  for (const layer of LAYERS.keys())
    assert.deepEqual(
      failures(
        adding(
          `${layer}/Good.swift`,
          "struct Good { let printed = 1; let writer = 2; let Linked = 3; let dumped = 4; let LoggerName = 5; var rewrite: Int { 0 }; func openURLContexts() {} }",
        ),
      ),
      {},
      layer,
    );
});

test("un nombre del sistema en un comentario, en un texto o como parte de otro no incumple", () => {
  assert.deepEqual(
    failures(
      adding(
        "Presentation/Good.swift",
        '/// No usa `UserDefaults` ni FileManager.\nstruct Good { let note = "URLSession"; let bundleName = 1; var MyBundle: Int { 0 } }',
      ),
    ),
    {},
  );
});

test("la tabla prohíbe en todas las capas la red, el registro, escribir y compartir, y el dispositivo en todas menos en los adaptadores", () => {
  for (const [name, { forbids = [] }] of LAYERS) {
    for (const network of [
      "URLSession*",
      "NSURLSession*",
      "URLRequest",
      "NSUbiquitousKeyValueStore",
      "AppStorage",
      "SceneStorage",
      "print",
      "NSLog",
      "Logger",
      "write",
      "fputs",
      "fileExporter",
      "UIImageWriteToSavedPhotosAlbum",
      "SecItem*",
      "CFPreferences*",
      "ShareLink",
      "Link",
      "textSelection",
      "copyable",
      "NSItemProvider",
      "contentsOf",
    ])
      assert.ok(forbids.includes(network), `${name}: ${network}`);
    assert.equal(forbids.includes("NSUserActivity"), name !== "App", name);
    for (const device of [
      "FileManager",
      "FileHandle",
      "InputStream",
      "UserDefaults",
      "Bundle",
      "UIPasteboard",
      "AVCapture*",
      "resourceBytes",
    ])
      assert.equal(
        forbids.includes(device),
        name !== "Platform",
        `${name}: ${device}`,
      );
  }
});
