/**
 * Las claves de las filas de la lista de resultados.
 *
 * Dos fragmentos que expanden al mismo texto producen filas con el mismo `id` y
 * la misma `accion` (el `id` de un fragmento es el texto expandido). Si la
 * `:key` sale sólo de eso, las dos filas comparten clave: Vue avisa de claves
 * duplicadas y al actualizar puede reutilizar la fila equivocada, dejando un
 * título que no corresponde. La clave lleva la posición absoluta para que sea
 * única aunque el contenido se repita.
 */

import { afterEach, describe, expect, jest, test } from 'bun:test';
import { mount, type VueWrapper } from '@vue/test-utils';
import { nextTick } from 'vue';
import ResultList from '@/components/ResultList.vue';
import type { Resultado } from '@/servicios/busqueda';

function fila(titulo: string, id = 'mismo-texto'): Resultado {
	return {
		id,
		accion: null,
		titulo,
		subtitulo: null,
		subtituloDato: null,
		icono: null,
		puntaje: 100,
		origen: 'snippet',
	};
}

let montado: VueWrapper | null = null;

afterEach(() => {
	montado?.unmount();
	montado = null;
	jest.restoreAllMocks();
});

function titulos(): string[] {
	return montado?.findAll('[title]').map((n) => n.attributes('title') ?? '') ?? [];
}

describe('las filas con el mismo id y la misma accion', () => {
	test('no repiten clave: Vue no avisa de claves duplicadas al actualizar', async () => {
		const avisos = jest.spyOn(console, 'warn').mockImplementation(() => {});
		montado = mount(ResultList, { props: { results: [fila('uno', 'otro')], selected: 0 } });

		await montado.setProps({ results: [fila('A'), fila('B'), fila('C')] });
		await nextTick();
		await montado.setProps({ results: [fila('B'), fila('A'), fila('C')] });
		await nextTick();

		const duplicadas = avisos.mock.calls.filter((c) => String(c[0]).includes('Duplicate keys'));
		expect(duplicadas).toEqual([]);
	});

	test('cada fila muestra su propio título, en orden, tras actualizar la lista', async () => {
		montado = mount(ResultList, {
			props: { results: [fila('viejo-1'), fila('viejo-2')], selected: 0 },
		});

		await montado.setProps({ results: [fila('nuevo-1'), fila('nuevo-2'), fila('nuevo-3')] });
		await nextTick();

		expect(titulos()).toEqual(['nuevo-1', 'nuevo-2', 'nuevo-3']);
	});
});
