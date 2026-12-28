import assert from "node:assert/strict";
import { test } from "node:test";
import {
  DEFAULT_LOCALE,
  LOCALES,
  LOCALE_NAMES,
  detectLocale,
  fill,
  toLocale,
} from "./locales.mjs";

test("idiomas: nombres, códigos y selección de preferencia comparten una sola regla", () => {
  assert.deepEqual(LOCALES, [
    "es",
    "en",
    "ca",
    "ca-valencia",
    "eu",
    "gl",
    "oc-aranes",
  ]);
  assert.deepEqual(Object.keys(LOCALE_NAMES), [...LOCALES]);
  assert.deepEqual(Object.values(LOCALE_NAMES), [
    "Castellano",
    "English",
    "Català",
    "Valencià",
    "Euskara",
    "Galego",
    "Aranés",
  ]);
  assert.equal(DEFAULT_LOCALE, "es");

  /** @type {[preferred: string[], locale: import("./locales.mjs").Locale][]} */
  const cases = [
    [["es-ES", "en"], "es"],
    [["en-GB"], "en"],
    [["fr-FR", "ca"], "ca"],
    [["ca-ES-valencia", "ca"], "ca-valencia"],
    [["ca-valencia"], "ca-valencia"],
    [["eu"], "eu"],
    [["gl-ES"], "gl"],
    [["oc"], "oc-aranes"],
    [["oc-ES-aranes"], "oc-aranes"],
    [["fr", "de-DE"], "es"],
    [["es-valencia"], "es"],
    [["fr-valencia", "gl"], "gl"],
    [["EU"], "eu"],
    [["es-419"], "es"],
    [["fr", "de-DE", ""], "es"],
    [[], "es"],
  ];
  for (const [preferred, locale] of cases)
    assert.equal(detectLocale(preferred), locale, preferred.join());
  for (const locale of LOCALES) assert.equal(toLocale(locale), locale);
  for (const other of ["", "fr", "ES", "es-ES", "ca-", "oc"])
    assert.equal(toLocale(other), undefined, other);
});

test("marcadores: sustituye solo claves propias y conserva lo que no tiene valor", () => {
  assert.equal(fill("Posición {n}", { n: 3 }), "Posición 3");
  assert.equal(
    fill("Posiciones {from} a {to}: {from}", { from: 1, to: 2 }),
    "Posiciones 1 a 2: 1",
  );
  assert.equal(fill("Código: {code}", { code: "{n}", n: 5 }), "Código: {n}");
  assert.equal(
    fill("Sin {valor} ni {toString}", { n: 1 }),
    "Sin {valor} ni {toString}",
  );
  assert.equal(fill("Sin marcadores", { n: 1 }), "Sin marcadores");
  assert.equal(fill("{n}", { n: 0 }), "0");
  assert.equal(fill("{name}", { name: "" }), "");
  const inherited = Object.create({ name: "heredado" });
  assert.equal(fill("{name}", inherited), "{name}");
});
