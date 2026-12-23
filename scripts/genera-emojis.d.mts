// Tipos del generador, para que las pruebas lo importen con tipos.
interface Curados {
	sinonimos: Record<string, string[]>;
	simbolos: Record<string, string[]>;
}
interface Datos {
	es: unknown[];
	en: unknown[];
	curados: Curados;
	version: string;
}
export function construir(datos: Datos): string[];
export function cargarDatos(): Datos;
export function escribir(salida: string, lineas: string[]): void;
