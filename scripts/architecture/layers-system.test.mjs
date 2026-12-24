// Las API del sistema que cada capa de la aplicación de iOS no puede usar: la red y el estado
// guardado en ninguna, el dispositivo solo en los adaptadores.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  application,
  failures,
  inputs,
  onlyFailure,
  swift,
} from "./fixture.mjs";
import { IOS_SOURCES, LAYERS } from "./layers.mjs";

const IMPORTS = "iOS: módulos importados fuera de la lista de su capa";
const SYSTEM = "iOS: API del sistema que no son de la capa que las usa";

/**
 * Entradas con una fuente más en la aplicación de iOS.
 * @param {string} file
 * @param {string} text
 */
const adding = (file, text) => ({
  ...inputs(),
  swift: [...application(), swift(file, text)],
});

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
    const failed = failures(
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
        "import AVFoundation\nimport UIKit\nfunc good(_ url: URL) { _ = FileManager.default; _ = UserDefaults.standard; _ = Bundle.main; _ = NotificationCenter.default; _ = try? FileHandle(forReadingFrom: url); _ = try? Data(contentsOf: url); _ = UIPasteboard.general; _ = AVCaptureSession() }",
      ),
    ),
    {},
  );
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

test("la tabla prohíbe la red en todas las capas y el dispositivo en todas menos en los adaptadores", () => {
  for (const [name, { forbids = [] }] of LAYERS) {
    for (const network of [
      "URLSession",
      "URLRequest",
      "NSUbiquitousKeyValueStore",
      "AppStorage",
      "SceneStorage",
    ])
      assert.ok(forbids.includes(network), `${name}: ${network}`);
    for (const device of [
      "FileManager",
      "FileHandle",
      "UserDefaults",
      "Bundle",
      "UIPasteboard",
      "AVCapture*",
    ])
      assert.equal(
        forbids.includes(device),
        name !== "Platform",
        `${name}: ${device}`,
      );
  }
});
