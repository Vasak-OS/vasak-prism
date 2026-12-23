#!/usr/bin/env node
// Genera los datos vendored del proveedor de emoji y símbolos del lanzador.
//
// Lee la base de datos de emojibase (dependencia de desarrollo, nunca de
// ejecución) en español e inglés y escribe un archivo de texto plano que el
// Rust incrusta con `include_str!`. Así el set completo viaja commiteado en el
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
// español e inglés. Las líneas que empiezan con `#` son comentarios.

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const AQUI = dirname(fileURLToPath(import.meta.url));
const RAIZ = join(AQUI, "..");
const SALIDA = join(RAIZ, "src-tauri", "datos", "emojis.tsv");

function cargar(locale) {
  const ruta = join(RAIZ, "node_modules", "emojibase-data", locale, "compact.json");
  return JSON.parse(readFileSync(ruta, "utf8"));
}

function versionEmojibase() {
  const ruta = join(RAIZ, "node_modules", "emojibase-data", "package.json");
  return JSON.parse(readFileSync(ruta, "utf8")).version;
}

// Dos grupos no sirven en un selector: los componentes (tonos de piel y pelo
// sueltos) y los indicadores regionales de una sola letra (los ladrillos con
// los que se arman las banderas). Las banderas enteras sí entran.
const GRUPO_COMPONENTES = 2;
const ES_INDICADOR_SUELTO = (hexcode) => /^1F1[EF][0-9A-F]$/.test(hexcode);

// Sinónimos en español rioplatense que la base no trae y que ya estaban en el
// set curado a mano: no se pierden al pasar al set completo. Van después de la
// etiqueta de la base, que sigue siendo la que se muestra.
const SINONIMOS = {
  "😀": ["feliz", "smile"],
  "😂": ["llorar de risa", "lol"],
  "😉": ["guiño", "wink"],
  "😍": ["enamorado", "corazones"],
  "😎": ["lentes", "cool"],
  "🤔": ["duda"],
  "😴": ["dormido", "sueño"],
  "😭": ["llanto"],
  "😡": ["bronca"],
  "🥳": ["fiesta", "festejo"],
  "🤡": ["payaso"],
  "💀": ["calavera", "muerto"],
  "👽": ["extraterrestre"],
  "👍": ["pulgar arriba", "bien", "ok"],
  "👎": ["pulgar abajo", "mal"],
  "👏": ["aplauso"],
  "🙏": ["gracias", "por favor", "rezar"],
  "🤝": ["apretón de manos", "trato"],
  "💪": ["fuerza", "músculo"],
  "👋": ["hola", "saludo", "chau"],
  "🫡": ["saludo militar"],
  "🤷": ["qué se yo", "encogerse"],
  "❤️": ["amor"],
  "🔥": ["fuego"],
  "⚡": ["rayo", "electricidad"],
  "💡": ["idea", "lámpara"],
  "✅": ["listo", "hecho", "tilde"],
  "❌": ["error", "cruz", "no"],
  "⚠️": ["advertencia", "cuidado"],
  "🚀": ["cohete", "lanzamiento"],
  "🎉": ["festejo", "celebración"],
  "🐛": ["bicho", "error"],
  "🔒": ["candado", "cerrado"],
  "🔑": ["llave", "clave"],
  "📌": ["chinche", "fijar"],
  "🔍": ["lupa", "buscar"],
  "🗑️": ["basura", "borrar"],
  "📎": ["clip", "adjunto"],
  "✏️": ["lápiz", "editar"],
  "📝": ["nota", "escribir"],
  "📅": ["calendario", "fecha"],
  "⏰": ["reloj", "alarma", "hora"],
  "📧": ["correo", "mail"],
  "💬": ["mensaje", "chat", "globo"],
  "☕": ["café"],
  "🍺": ["cerveza", "birra"],
  "🎂": ["torta", "cumpleaños"],
  "🌙": ["luna", "noche"],
  "☀️": ["sol", "día"],
  "🌧️": ["lluvia"],
  "🐧": ["pingüino", "linux"],
  "🖥️": ["computadora", "pantalla"],
  "💻": ["notebook", "laptop"],
  "📱": ["teléfono", "celular"],
  "🎵": ["música", "nota musical"],
  "📷": ["cámara", "foto"],
  "🏠": ["casa", "hogar"],
  "🚗": ["auto", "coche"],
  "✈️": ["avión", "vuelo"],
};

// Símbolos y caracteres Alt-code que no son emoji y no viven en la base: no hay
// tecla para ellos y se escriben en cada párrafo. Cada uno con su nombre en
// español e inglés. El orden de este arreglo es el orden en que salen, después
// de los emoji.
const SIMBOLOS = [
  // Flechas
  ["→", ["flecha derecha", "arrow right"]],
  ["←", ["flecha izquierda", "arrow left"]],
  ["↑", ["flecha arriba", "arrow up"]],
  ["↓", ["flecha abajo", "arrow down"]],
  ["↔", ["flecha doble", "left right arrow"]],
  ["⇒", ["implica", "flecha doble derecha", "rightwards double arrow"]],
  ["⇐", ["flecha doble izquierda", "leftwards double arrow"]],
  ["↵", ["enter", "retorno", "return"]],
  // Puntuación y tipografía
  ["—", ["raya", "guion largo", "em dash"]],
  ["–", ["guion medio", "en dash"]],
  ["…", ["puntos suspensivos", "ellipsis"]],
  ["•", ["viñeta", "bullet"]],
  ["·", ["punto medio", "middle dot"]],
  ["«", ["comilla angular abre", "guillemet"]],
  ["»", ["comilla angular cierra"]],
  ["“", ["comilla abre", "left quote"]],
  ["”", ["comilla cierra", "right quote"]],
  ["‘", ["comilla simple abre", "left single quote"]],
  ["’", ["comilla simple cierra", "apostrofo", "right single quote"]],
  ["¡", ["apertura admiracion", "inverted exclamation"]],
  ["¿", ["apertura interrogacion", "inverted question"]],
  ["§", ["seccion", "section"]],
  ["¶", ["parrafo", "calderon", "pilcrow"]],
  ["†", ["daga", "cruz", "dagger"]],
  ["‡", ["doble daga", "double dagger"]],
  ["™", ["marca", "trademark"]],
  ["©", ["copyright", "derechos"]],
  ["®", ["registrado", "registered"]],
  ["№", ["numero", "numero ordinal", "numero symbol"]],
  // Moneda
  ["€", ["euro"]],
  ["£", ["libra", "pound"]],
  ["¥", ["yen", "yuan"]],
  ["¢", ["centavo", "cent"]],
  ["₿", ["bitcoin"]],
  ["₽", ["rublo", "ruble"]],
  ["₹", ["rupia", "rupee"]],
  // Matemática
  ["×", ["por", "multiplicar", "times"]],
  ["÷", ["dividir", "division", "divide"]],
  ["±", ["mas menos", "plus minus"]],
  ["∓", ["menos mas", "minus plus"]],
  ["≈", ["aproximado", "approximately"]],
  ["≠", ["distinto", "no igual", "not equal"]],
  ["≡", ["identico", "equivalent"]],
  ["≤", ["menor o igual", "less or equal"]],
  ["≥", ["mayor o igual", "greater or equal"]],
  ["∞", ["infinito", "infinity"]],
  ["√", ["raiz", "square root"]],
  ["∑", ["sumatoria", "sum"]],
  ["∏", ["productoria", "product"]],
  ["∫", ["integral"]],
  ["∂", ["derivada parcial", "partial"]],
  ["∇", ["nabla", "gradiente"]],
  ["∆", ["delta", "incremento"]],
  ["π", ["pi"]],
  ["µ", ["micro", "mu"]],
  ["‰", ["por mil", "permille"]],
  ["°", ["grado", "grados", "degree"]],
  ["′", ["prima", "minuto", "prime"]],
  ["″", ["doble prima", "segundo", "double prime"]],
  ["∈", ["pertenece", "element of"]],
  ["∉", ["no pertenece", "not element of"]],
  ["∅", ["conjunto vacio", "empty set"]],
  ["∴", ["por lo tanto", "therefore"]],
  ["½", ["un medio", "one half"]],
  ["¼", ["un cuarto", "one quarter"]],
  ["¾", ["tres cuartos", "three quarters"]],
  ["⅓", ["un tercio", "one third"]],
  ["⅔", ["dos tercios", "two thirds"]],
  ["²", ["al cuadrado", "superindice dos", "squared"]],
  ["³", ["al cubo", "superindice tres", "cubed"]],
  // Letras griegas de uso corriente
  ["α", ["alfa", "alpha"]],
  ["β", ["beta"]],
  ["γ", ["gamma"]],
  ["δ", ["delta minuscula"]],
  ["θ", ["theta"]],
  ["λ", ["lambda"]],
  ["σ", ["sigma minuscula"]],
  ["φ", ["phi"]],
  ["ω", ["omega minuscula"]],
  ["Ω", ["ohm", "omega"]],
  ["Σ", ["sigma", "sumatoria griega"]],
  ["Δ", ["delta mayuscula", "incremento griego"]],
  // Vistos y cruces (presentación de texto, no emoji)
  ["✓", ["tilde", "visto", "check"]],
  ["✔", ["tilde gruesa", "heavy check"]],
  ["✗", ["cruz", "ballot x"]],
  ["✘", ["cruz gruesa", "heavy ballot x"]],
  ["☑", ["casilla marcada", "checkbox"]],
  ["☐", ["casilla vacia", "empty checkbox"]],
  // Estrellas y figuras
  ["★", ["estrella llena", "black star"]],
  ["☆", ["estrella vacia", "white star"]],
  ["♥", ["corazon negro", "black heart"]],
  ["♦", ["diamante", "rombo", "diamond"]],
  ["♣", ["trebol", "club"]],
  ["♠", ["pica", "spade"]],
  ["♪", ["nota musical", "eighth note"]],
  ["♫", ["notas musicales", "beamed notes"]],
  ["■", ["cuadrado lleno", "black square"]],
  ["□", ["cuadrado vacio", "white square"]],
  ["▪", ["cuadradito lleno", "small black square"]],
  ["▫", ["cuadradito vacio", "small white square"]],
  ["●", ["circulo lleno", "black circle"]],
  ["○", ["circulo vacio", "white circle"]],
  ["◆", ["rombo lleno", "black diamond"]],
  ["◇", ["rombo vacio", "white diamond"]],
  ["►", ["triangulo derecha", "play", "right pointer"]],
  ["◄", ["triangulo izquierda", "left pointer"]],
  // Dibujo de cajas (Alt-code clásico)
  ["│", ["linea vertical", "box vertical"]],
  ["─", ["linea horizontal", "box horizontal"]],
  ["┌", ["esquina superior izquierda", "box down right"]],
  ["┐", ["esquina superior derecha", "box down left"]],
  ["└", ["esquina inferior izquierda", "box up right"]],
  ["┘", ["esquina inferior derecha", "box up left"]],
  ["├", ["te izquierda", "box vertical right"]],
  ["┤", ["te derecha", "box vertical left"]],
  ["┬", ["te abajo", "box down horizontal"]],
  ["┴", ["te arriba", "box up horizontal"]],
  ["┼", ["cruce", "box cross"]],
  ["║", ["doble vertical", "double vertical"]],
  ["═", ["doble horizontal", "double horizontal"]],
  ["█", ["bloque lleno", "full block"]],
  ["▓", ["bloque denso", "dark shade"]],
  ["▒", ["bloque medio", "medium shade"]],
  ["░", ["bloque claro", "light shade"]],
];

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

function generar() {
  const es = cargar("es");
  const en = cargar("en");
  const esPorHex = new Map(es.map((e) => [e.hexcode, e]));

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

  // Emoji, en el orden de emojibase (grupo y orden).
  const emoji = en
    .filter((e) => e.group !== GRUPO_COMPONENTES && !ES_INDICADOR_SUELTO(e.hexcode))
    .sort((a, b) => (a.group - b.group) || (a.order - b.order));

  for (const entradaEn of emoji) {
    const caracter = entradaEn.unicode;
    if (!caracter) continue;
    const entradaEs = esPorHex.get(entradaEn.hexcode);
    const entrada = asegurar(caracter);
    // La etiqueta en español se muestra; si no hay, la inglesa.
    sumarNombres(entrada, [entradaEs?.label ?? entradaEn.label]);
    sumarNombres(entrada, SINONIMOS[caracter] ?? []);
    sumarNombres(entrada, [entradaEn.label]);
    sumarNombres(entrada, entradaEs?.tags ?? []);
    sumarNombres(entrada, entradaEn.tags ?? []);
  }

  // Símbolos y Alt-codes, después de los emoji.
  const orden = [...porCaracter.keys()];
  for (const [caracter, nombres] of SIMBOLOS) {
    if (!porCaracter.has(caracter)) orden.push(caracter);
    sumarNombres(asegurar(caracter), nombres);
  }

  const lineas = [
    "# Datos del proveedor de emoji y símbolos del lanzador.",
    "# GENERADO por scripts/genera-emojis.mjs — NO editar a mano.",
    `# Emoji: emojibase-data ${versionEmojibase()} (es + en). Símbolos: curados.`,
    "# Formato: <carácter>\\t<nombre a mostrar>\\t<sinónimos de búsqueda…>",
  ];
  for (const caracter of orden) {
    const entrada = porCaracter.get(caracter);
    if (!entrada || entrada.nombres.length === 0) continue;
    lineas.push([entrada.caracter, ...entrada.nombres].join("\t"));
  }

  mkdirSync(dirname(SALIDA), { recursive: true });
  writeFileSync(SALIDA, lineas.join("\n") + "\n", "utf8");
  const filas = lineas.length - 4;
  console.log(`Escrito ${SALIDA}: ${filas} entradas.`);
}

generar();
