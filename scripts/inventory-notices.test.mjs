// Qué archivos de un paquete cuentan como aviso de licencia y cómo se anotan.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { collectNotices } from "./inventory/notices.mjs";
import { hex } from "./inventory-fixture.mjs";

/** @import { Notices } from "./inventory/types.mjs" */

const ACCEPTED = [
  "LICENSE",
  "licence.md",
  "License-MIT",
  "COPYING",
  "copying_lesser",
  "NOTICE.txt",
  "third-party-license",
  "THIRD_PARTY_LICENCE.html",
];
const REJECTED = [
  "LICENSES",
  "UNLICENSE",
  "license2",
  "README.md",
  "notices",
  "third-party",
  "third-party-licenses",
  "thirdpartylicense",
];
const DEEP = join("a", "b", "c", "d");

/**
 * Carpeta de un paquete con esos archivos; el contenido de cada uno es su ruta.
 * @param {string[]} files
 * @param {(directory: string, notices: Notices) => Promise<void>} check
 */
async function inPackage(files, check) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-notices-"));
  try {
    for (const file of files) {
      await mkdir(dirname(join(directory, file)), { recursive: true });
      await writeFile(join(directory, file), `Texto de ${file}\n`);
    }
    await check(directory, { texts: new Map(), supplements: {} });
  } finally {
    await rm(directory, { recursive: true });
  }
}

/**
 * Lo anotado, como pares «texto, componentes», ordenados.
 * @param {Notices} notices
 */
const noted = (notices) =>
  [...notices.texts]
    .map(([hash, { text, components }]) => {
      assert.equal(hash, hex(text));
      return [text, [...components].sort()];
    })
    .sort();

test("son avisos los archivos de licencia, copia o aviso de la raíz del paquete", () =>
  inPackage(
    [...ACCEPTED, ...REJECTED, join("src", "LICENSE")],
    async (directory, notices) => {
      assert.equal(
        await collectNotices(notices, directory, "p@1"),
        ACCEPTED.length,
      );
      assert.deepEqual(
        noted(notices),
        ACCEPTED.map((file) => [`Texto de ${file}\n`, [`p@1: ${file}`]]).sort(),
      );
      // Lo mismo, dicho: sin fuentes nativas no se baja a las subcarpetas.
      const again = { texts: new Map(), supplements: {} };
      assert.equal(
        await collectNotices(again, directory, "p@1", false),
        ACCEPTED.length,
      );
    },
  ));

test("con fuentes nativas se busca también en las subcarpetas, hasta cuatro niveles", () =>
  inPackage(
    [
      "LICENSE",
      join("src", "COPYING"),
      join(DEEP, "NOTICE"),
      join(DEEP, "e", "LICENSE"),
    ],
    async (directory, notices) => {
      assert.equal(await collectNotices(notices, directory, "n@2", true), 3);
      assert.deepEqual(
        noted(notices),
        ["LICENSE", join("src", "COPYING"), join(DEEP, "NOTICE")]
          .map((file) => [`Texto de ${file}\n`, [`n@2: ${file}`]])
          .sort(),
      );
    },
  ));

test("un mismo texto se anota una vez, con todos los componentes que lo traen", () =>
  inPackage(["LICENSE"], async (directory, notices) => {
    assert.equal(await collectNotices(notices, directory, "uno@1"), 1);
    assert.equal(await collectNotices(notices, directory, "dos@2"), 1);
    assert.deepEqual(noted(notices), [
      ["Texto de LICENSE\n", ["dos@2: LICENSE", "uno@1: LICENSE"]],
    ]);
    // Una carpeta que no existe no aporta avisos ni es un fallo.
    assert.equal(
      await collectNotices(notices, join(directory, "ausente"), "tres@3"),
      0,
    );
    assert.equal(notices.texts.size, 1);
    // Cualquier otro fallo de lectura sí se ve.
    await assert.rejects(
      collectNotices(notices, join(directory, "LICENSE"), "cuatro@4"),
      { code: "ENOTDIR" },
    );
  }));
