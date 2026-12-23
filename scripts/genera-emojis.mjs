#!/usr/bin/env node
// Genera los datos vendored del proveedor de emoji y símbolos del lanzador.
//
// Lee la base de datos de emojibase (dependencia de desarrollo, nunca de
// ejecución) en español e inglés, más los datos curados de
// `emojis-curados.json`, y escribe un archivo de texto plano que el Rust
// incrusta con `include_str!`. Así el set completo viaja commiteado en el
// repositorio y el lanzador nunca descarga nada al correr.
//
// Se corre con `bun scripts/genera-emojis.mjs` (o node). El CI lo vuelve a
// correr y falla si el archivo generado quedó desincronizado: editarlo a mano
// no sirve, se regenera.
//
// Formato de salida (una entrada por línea):
//
//   <carácter>\t<nombre 1>\t<nombre 2>\t…
//
// El primer nombre es el que se muestra; el resto son sinónimos de búsqueda, en
// español e inglés. Las líneas que empiezan con `#` seguido de un espacio son
// comentarios (un emoji como `#️⃣` empieza con `#` pero no con `# `).
//
// La lógica vive en `construir()`, una función pura que devuelve las líneas;
// `main()` sólo escribe el archivo. Separarlas deja probar la generación sin
// tocar el disco (ver `tests/genera-emojis.test.ts`).

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const AQUI = dirname(fileURLToPath(import.meta.url));
const RAIZ = join(AQUI, "..");
const SALIDA = join(RAIZ, "src-tauri", "datos", "emojis.tsv");

function leerJson(ruta) {
  return JSON.parse(readFileSync(ruta, "utf8"));
}

function cargarLocale(locale) {
  return leerJson(join(RAIZ, "node_modules", "emojibase-data", locale, "compact.json"));
}

function versionEmojibase() {
  return leerJson(join(RAIZ, "node_modules", "emojibase-data", "package.json")).version;
}

function cargarCurados() {
  return leerJson(join(AQUI, "emojis-curados.json"));
}

// Dos grupos no sirven en un selector: los componentes (tonos de piel y pelo
// sueltos) y los indicadores regionales de una sola letra (los ladrillos con
// los que se arman las banderas). Las banderas enteras y las variantes de piel
// completas (p. ej. 👍🏽) sí entran.
const GRUPO_COMPONENTES = 2;
const ES_INDICADOR_SUELTO = (hexcode) => /^1F1[EF][0-9A-F]$/.test(hexcode);

// Pliega un texto para comparar nombres duplicados: minúsculas y sin acentos.
// Es la misma idea que el puntaje de Rust; acá sólo sirve para no repetir dos
// veces el mismo nombre con y sin tilde.
function plegar(texto) {
  return texto
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

// Agrega nombres a una entrada sin repetir (comparando plegado) y sin vacíos.
function sumarNombres(destino, nombres) {
  for (const nombre of nombres) {
    const limpio = nombre.trim();
    if (!limpio) continue;
    const clave = plegar(limpio);
    if (destino.vistos.has(clave)) continue;
    destino.vistos.add(clave);
    destino.nombres.push(limpio);
  }
}

// Cada entrada de emojibase, con sus variantes de piel aplanadas en una lista
// de registros `{ unicode, label, hexcode, group }`. La entrada base va
// primero; después las de piel, que llevan su propia etiqueta («… : tono de
// piel claro»).
function conVariantes(entrada) {
  return [entrada, ...(entrada.skins ?? [])];
}

// Devuelve las líneas del `.tsv`, en orden. Función pura: no toca el disco.
export function construir({ es, en, curados, version }) {
  const esPorHex = new Map();
  for (const entrada of es) {
    for (const registro of conVariantes(entrada)) {
      esPorHex.set(registro.hexcode, registro);
    }
  }

  // Clave por carácter: si un símbolo curado coincide con uno de la base, se
  // funden los nombres en una sola fila en vez de repetir el carácter.
  const porCaracter = new Map();
  const asegurar = (caracter) => {
    let entrada = porCaracter.get(caracter);
    if (!entrada) {
      entrada = { caracter, nombres: [], vistos: new Set() };
      porCaracter.set(caracter, entrada);
    }
    return entrada;
  };

  // Emoji, en el orden de emojibase (grupo y orden), con las variantes de piel
  // justo después de su emoji base.
  const emoji = en
    .filter((e) => e.group !== GRUPO_COMPONENTES && !ES_INDICADOR_SUELTO(e.hexcode))
    .sort((a, b) => (a.group - b.group) || (a.order - b.order));

  for (const base of emoji) {
    for (const registro of conVariantes(base)) {
      const caracter = registro.unicode;
      if (!caracter) continue;
      const registroEs = esPorHex.get(registro.hexcode);
      const entrada = asegurar(caracter);
      // La etiqueta en español se muestra; si no hay, la inglesa.
      sumarNombres(entrada, [registroEs?.label ?? registro.label]);
      sumarNombres(entrada, curados.sinonimos[caracter] ?? []);
      sumarNombres(entrada, [registro.label]);
      sumarNombres(entrada, registroEs?.tags ?? []);
      sumarNombres(entrada, registro.tags ?? []);
    }
  }

  // Símbolos y Alt-codes, después de los emoji.
  const orden = [...porCaracter.keys()];
  for (const [caracter, nombres] of Object.entries(curados.simbolos)) {
    if (!porCaracter.has(caracter)) orden.push(caracter);
    sumarNombres(asegurar(caracter), nombres);
  }

  const lineas = [
    "# Datos del proveedor de emoji y símbolos del lanzador.",
    "# GENERADO por scripts/genera-emojis.mjs — NO editar a mano.",
    `# Emoji: emojibase-data ${version} (es + en). Símbolos: emojis-curados.json.`,
    "# Formato: <carácter>\\t<nombre a mostrar>\\t<sinónimos de búsqueda…>",
  ];
  for (const caracter of orden) {
    const entrada = porCaracter.get(caracter);
    if (!entrada || entrada.nombres.length === 0) continue;
    lineas.push([entrada.caracter, ...entrada.nombres].join("\t"));
  }
  return lineas;
}

// Junta de disco todo lo que `construir()` necesita: las dos locales de
// emojibase, los datos curados y la versión del paquete. Separada de `main()`
// para poder probarla.
export function cargarDatos() {
  return {
    es: cargarLocale("es"),
    en: cargarLocale("en"),
    curados: cargarCurados(),
    version: versionEmojibase(),
  };
}

// Escribe las líneas en `salida`, creando el directorio si falta. Recibe la
// ruta en vez de usar la constante, así una prueba escribe en un temporal sin
// pisar el `.tsv` versionado.
export function escribir(salida, lineas) {
  mkdirSync(dirname(salida), { recursive: true });
  writeFileSync(salida, lineas.join("\n") + "\n", "utf8");
}

function main() {
  const lineas = construir(cargarDatos());
  escribir(SALIDA, lineas);
  console.log(`Escrito ${SALIDA}: ${lineas.length - 4} entradas.`);
}

// Sólo escribe cuando se corre como script, no cuando una prueba lo importa.
// `import.meta.main` lo resuelve bun; con node se compara la ruta del módulo
// contra el argumento con el que se lo invocó.
const esPrincipal =
  typeof import.meta.main === "boolean"
    ? import.meta.main
    : process.argv[1] === fileURLToPath(import.meta.url);
if (esPrincipal) {
  main();
}
