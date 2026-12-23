import assert from "node:assert/strict";
import { mkdtemp, readFile, mkdir, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const root = process.cwd();
const head = spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" });
assert.equal(head.status, 0, "Se necesita un commit local");
const revision = head.stdout.trim();
assert.ok(process.env.npm_execpath, "Ejecuta npm run rebuild");
const workspace = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-"));
await mkdir("artifacts", { recursive: true });
for (const name of ["A", "B"])
  await rm(`artifacts/rebuild-${name}.json`, { force: true });
const result = {
  platform: `${process.platform}-${process.arch}`,
  revision,
  executableEqual: false,
  webEqual: false,
  valid: false,
  attempts: [],
  builds: [],
};
const save = () =>
  writeFile("artifacts/rebuild.json", JSON.stringify(result, null, 2) + "\n");
for (const name of ["A", "B"]) {
  const path = join(workspace, name);
  const env = { ...process.env, CARGO_TARGET_DIR: join(path, "target") };
  // Los clones tienen Git: no deben heredar metadatos de un archivo de fuentes.
  for (const key of [
    "SEALEDLINES_REVISION",
    "SEALEDLINES_SOURCE_DIRTY",
    "SOURCE_DATE_EPOCH",
  ])
    delete env[key];
  const run = (command, args) => {
    const child = spawnSync(command, args, {
      cwd: command === "git" && args[0] === "clone" ? root : path,
      env,
      stdio: "inherit",
    });
    if (child.status !== 0) throw new Error(`Falló ${command}`);
  };
  const attempt = { name, status: "failed" };
  try {
    run("git", [
      "clone",
      "--no-hardlinks",
      "--no-checkout",
      "--quiet",
      root,
      path,
    ]);
    run("git", ["checkout", "--quiet", "--detach", revision]);
    run(process.execPath, [process.env.npm_execpath, "ci"]);
    run(process.execPath, ["scripts/package.mjs", "--no-bundle"]);
    attempt.status = "completed";
  } catch {
    attempt.status = "failed";
  }
  try {
    const report = JSON.parse(
      await readFile(join(path, "artifacts/build.json"), "utf8"),
    );
    await writeFile(
      `artifacts/rebuild-${name}.json`,
      JSON.stringify(report, null, 2) + "\n",
    );
    result.builds.push(report);
    assert.equal(report.revision, revision);
    assert.equal(report.revisionAtEnd, revision);
    assert.equal(report.dirty, false);
    assert.equal(report.sourceChangedDuringBuild, false);
    assert.equal(report.platform, result.platform);
    assert.match(report.executable.sha256, /^[a-f0-9]{64}$/);
    assert.ok(Array.isArray(report.web) && report.web.length > 0);
    for (const file of report.web) {
      assert.ok(file.path);
      assert.match(file.sha256, /^[a-f0-9]{64}$/);
    }
    attempt.valid = true;
  } catch {
    attempt.valid = false;
  }
  result.attempts.push(attempt);
  await save();
}
if (result.builds.length === 2) {
  result.executableEqual =
    result.builds[0].executable?.sha256 === result.builds[1].executable?.sha256;
  result.webEqual =
    JSON.stringify(result.builds[0].web) ===
    JSON.stringify(result.builds[1].web);
}
result.valid =
  result.attempts.every((a) => a.status === "completed" && a.valid) &&
  result.executableEqual &&
  result.webEqual;
await save();
if (!result.valid) {
  console.error(
    `Reconstrucción fallida: consulta artifacts/rebuild.json; se conserva ${workspace}`,
  );
  process.exitCode = 1;
} else {
  await rm(workspace, { recursive: true });
  console.log(
    "Dos clones de la revisión prevista: ejecutable y web coinciden; no se comparan instaladores.",
  );
}
