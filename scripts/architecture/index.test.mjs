// El informe entero de la medida: qué mide, bajo qué criterio, en qué orden y qué anota.
import assert from "node:assert/strict";
import { test } from "node:test";
import { inputs } from "./fixture.mjs";
import { measureAll } from "./index.mjs";

test("las medidas salen en el orden del informe, cada una con su criterio", () => {
  const { measures, notes } = measureAll(inputs());
  assert.deepEqual(
    measures.map(({ criterion, name, findings }) => [
      criterion,
      name,
      findings.length,
    ]),
    [
      ["C1", "Dependencias del dominio distintas de su lista", 0],
      ["C1", "Dependencias de la aplicación distintas de su lista", 0],
      ["C2", "Dependencias de las demás capas distintas de su lista", 0],
      ["C2", "Dependencias entre crates del proyecto fuera de la tabla", 0],
      ["C2", "Crates y reglas de dependencia que no se corresponden", 0],
      ["C2", "Dependencias que no son de crates.io ni del área de trabajo", 0],
      ["C5", "Característica testing activada fuera de dev-dependencies", 0],
      ["C5", "Característica testing activada por omisión", 0],
      ["C10", "Objetivos con las pruebas desactivadas", 0],
      ["C10", "Archivos de tests/ que cargo test no ejecuta", 0],
      ["C10", "Archivos de examples/ y schemas/ distintos del manifiesto", 0],
      ["C2", "iOS: fuentes fuera de la carpeta de una capa", 0],
      ["C2", "iOS: capas sin ninguna fuente", 0],
      ["C2", "iOS: módulos importados fuera de la lista de su capa", 0],
      ["C2", "iOS: nombres de una capa de la que no se puede depender", 0],
      ["C2", "iOS: API del sistema que no son de la capa que las usa", 0],
      ["C2", "iOS: nombres del sistema que no están en la lista de su capa", 0],
      ["C2", "iOS: tipos declarados con el mismo nombre en dos capas", 0],
    ],
  );
  assert.deepEqual(notes, [
    "Crates medidos: 10",
    "Contratos congelados: 1",
    "Fuentes Swift de iOS medidas: 5",
  ]);
});
