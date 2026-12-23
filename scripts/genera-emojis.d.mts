// Tipos del generador, para que las pruebas lo importen con tipos.
export function construir(datos: {
	es: unknown[];
	en: unknown[];
	curados: { sinonimos: Record<string, string[]>; simbolos: Record<string, string[]> };
	version: string;
}): string[];
