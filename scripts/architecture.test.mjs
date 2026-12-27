import assert from "node:assert/strict";
import { test } from "node:test";
import { exitCode } from "./architecture.mjs";
import { measure } from "./architecture/report.mjs";

const CLEAN = [measure("C1", "Cumple", [])];
const BROKEN = [...CLEAN, measure("C2", "Incumple", ["a.rs:1: uno"])];

test("sin --enforce la medida informa y termina con 0, incumpla o no", () => {
  assert.equal(exitCode(CLEAN, []), 0);
  assert.equal(exitCode(BROKEN, []), 0);
});

test("con --enforce una medida que incumple termina con 1: es el control", () => {
  assert.equal(exitCode(BROKEN, ["--enforce"]), 1);
  assert.equal(exitCode(CLEAN, ["--enforce"]), 0);
});
