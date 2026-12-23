/**
 * El generador de los datos de emoji y símbolos del lanzador.
 *
 * `construir()` es la parte pura: recibe los datos de emojibase y los curados y
 * devuelve las líneas del `.tsv`. Se prueba con los datos reales, sin tocar el
 * disco: importar el módulo no debe escribir nada.
 */

import { describe, expect, test } from 'bun:test';
import { mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { cargarDatos, construir, escribir } from '../scripts/genera-emojis.mjs';

const RAIZ = join(import.meta.dir, '..');
const TSV = join(RAIZ, 'src-tauri', 'datos', 'emojis.tsv');
const ruta = (...partes: string[]) => join(RAIZ, ...partes);
const leer = (archivo: string) => JSON.parse(readFileSync(archivo, 'utf8'));

const antes = statSync(TSV).mtimeMs;

const es = leer(ruta('node_modules', 'emojibase-data', 'es', 'compact.json'));
const en = leer(ruta('node_modules', 'emojibase-data', 'en', 'compact.json'));
const curados = leer(ruta('scripts', 'emojis-curados.json'));
const lineas: string[] = construir({ es, en, curados, version: 'test' });
const filas = lineas.filter((l) => !l.startsWith('# '));
const fila = (caracter: string) => filas.find((l) => l.startsWith(`${caracter}\t`));

describe('generador de emojis', () => {
	test('importar el módulo no escribe el archivo de datos', () => {
		expect(statSync(TSV).mtimeMs).toBe(antes);
	});

	test('el encabezado lleva la versión y las filas empiezan con el carácter y un tab', () => {
		expect(lineas[2]).toContain('test');
		expect(filas.length).toBeGreaterThan(4000);
		for (const l of filas) expect(l).toContain('\t');
	});

	test('la tecla almohadilla, que empieza con #, sigue como una fila', () => {
		expect(fila('#️⃣')).toBeDefined();
	});

	test('las variantes de tono de piel entran', () => {
		expect(fila('👍🏻')).toContain('tono de piel claro');
	});

	test('los alias curados llegan a la fila de su carácter', () => {
		expect(fila('😡')).toContain('enojado');
		expect(fila('»')).toContain('right guillemet');
	});

	test('no hay indicadores regionales sueltos ni componentes de piel', () => {
		const sueltos = filas.filter((l) => /^[\u{1F1E6}-\u{1F1FF}]\t/u.test(l));
		expect(sueltos).toEqual([]);
		expect(fila('🏻')).toBeUndefined();
	});

	test('las banderas completas sí entran', () => {
		expect(fila('🇦🇷')).toBeDefined();
	});

	test('no repite ningún carácter', () => {
		const caracteres = filas.map((l) => l.split('\t')[0]);
		expect(new Set(caracteres).size).toBe(caracteres.length);
	});

	test('es determinista: dos corridas dan lo mismo', () => {
		expect(construir({ es, en, curados, version: 'test' })).toEqual(lineas);
	});

	test('el archivo commiteado coincide con lo que genera el módulo', () => {
		const version = leer(ruta('node_modules', 'emojibase-data', 'package.json')).version;
		const esperado = `${construir({ es, en, curados, version }).join('\n')}\n`;
		expect(readFileSync(TSV, 'utf8')).toBe(esperado);
	});

	test('cargarDatos lee de disco los datos de emojibase, los curados y la versión', () => {
		const datos = cargarDatos();
		expect(datos.es.length).toBeGreaterThan(0);
		expect(datos.en.length).toBeGreaterThan(0);
		expect(Object.keys(datos.curados.sinonimos).length).toBeGreaterThan(0);
		expect(Object.keys(datos.curados.simbolos).length).toBeGreaterThan(0);
		expect(typeof datos.version).toBe('string');
		expect(construir(datos).filter((l) => !l.startsWith('# '))).toEqual(filas);
	});

	test('escribir crea el directorio y deja las líneas con un salto final', () => {
		const dir = mkdtempSync(join(tmpdir(), 'genera-emojis-'));
		try {
			const salida = join(dir, 'anidado', 'datos.tsv');
			escribir(salida, ['a\tb', 'c\td']);
			expect(readFileSync(salida, 'utf8')).toBe('a\tb\nc\td\n');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});
});
