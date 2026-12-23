/**
 * Fijar resultados arriba (pin) en la ventana: el servicio, la fila y el teclado.
 *
 * El orden en sí lo decide el backend (`rankear`, probado en Rust); acá se
 * comprueba lo que la ventana hace con eso: qué le pide al backend, cuándo
 * ofrece fijar y qué se ve en una fila fijada.
 */

import { afterEach, beforeEach, describe, expect, test } from 'bun:test';
import { mount, type VueWrapper } from '@vue/test-utils';
import { nextTick } from 'vue';
import ResultList from '@/components/ResultList.vue';
import {
	fijar,
	type Origen,
	puedeFijarse,
	type Resultado,
	soltar,
} from '@/servicios/busqueda';
import Launcher from '@/views/Launcher.vue';
import { contestar, loQueSePidio, olvidarTodo } from './dobles';

const ESPERA_DEL_LANZADOR = 80;

function fila(origen: Origen, extra: Partial<Resultado> = {}): Resultado {
	return {
		id: `${origen}.id`,
		accion: null,
		titulo: `Fila ${origen}`,
		subtitulo: null,
		subtituloDato: null,
		icono: null,
		puntaje: 100,
		origen,
		...extra,
	};
}

async function settle(rounds = 6) {
	for (let i = 0; i < rounds; i++) {
		await nextTick();
		await Promise.resolve();
	}
}

const dormir = (ms: number) => new Promise((listo) => setTimeout(listo, ms));

let montado: VueWrapper | null = null;

beforeEach(() => {
	olvidarTodo();
});

afterEach(() => {
	montado?.unmount();
	montado = null;
});

describe('el servicio de fijados', () => {
	test('fijar le pide al backend fijar la fila por su id y su acción', async () => {
		await fijar(fila('aplicacion', { id: 'firefox.desktop', accion: 'privada' }));

		expect(loQueSePidio).toEqual([
			{ comando: 'fijar', args: { id: 'firefox.desktop', accion: 'privada' } },
		]);
	});

	test('soltar le pide al backend soltar la fila por su id y su acción', async () => {
		await soltar(fila('archivo', { id: '/home/a/nota.txt', accion: null }));

		expect(loQueSePidio).toEqual([
			{ comando: 'soltar', args: { id: '/home/a/nota.txt', accion: null } },
		]);
	});

	test('sólo se pueden fijar aplicaciones, archivos y recientes', () => {
		const fijables: Origen[] = ['aplicacion', 'archivo', 'reciente'];
		const noFijables: Origen[] = [
			'calculo',
			'emoji',
			'proceso',
			'web',
			'comando',
			'snippet',
			'configuracion',
			'ventana',
			'completar',
		];

		for (const origen of fijables) expect(puedeFijarse(origen)).toBe(true);
		for (const origen of noFijables) expect(puedeFijarse(origen)).toBe(false);
	});
});

describe('la insignia de fijado en la fila', () => {
	function pin() {
		return montado?.find('button[aria-label]');
	}

	function montar(filas: Resultado[], selected: number) {
		montado = mount(ResultList, { props: { results: filas, selected } });
	}

	test('una fila fijada muestra el botón para soltarla aunque no esté marcada', async () => {
		montar([fila('aplicacion', { fijado: true })], -1);
		await settle();

		expect(pin()?.attributes('aria-label')).toBe('lanzador.soltar');
	});

	test('una fila marcada y fijable ofrece fijarla', async () => {
		montar([fila('aplicacion')], 0);
		await settle();

		expect(pin()?.attributes('aria-label')).toBe('lanzador.fijar');
	});

	test('una fila fijable que no está marcada no muestra nada', async () => {
		montar([fila('aplicacion')], -1);
		await settle();

		expect(pin()?.exists()).toBe(false);
	});

	test('una fila que no se puede fijar no ofrece el pin ni marcada', async () => {
		montar([fila('calculo')], 0);
		await settle();

		expect(pin()?.exists()).toBe(false);
	});

	test('tocar el pin pide fijar o soltar y no elige la fila', async () => {
		montar([fila('aplicacion', { fijado: true })], 0);
		await settle();

		await pin()?.trigger('click');

		expect(montado?.emitted('togglePin')?.[0]).toEqual([0]);
		expect(montado?.emitted('choose')).toBeUndefined();
	});
});

describe('Ctrl+P en el lanzador', () => {
	async function abrirCon(filas: Resultado[]) {
		contestar('buscar', async () => filas);
		contestar('fijar', async () => undefined);
		contestar('soltar', async () => undefined);
		montado = mount(Launcher);
		const campo = montado.get('input');
		(campo.element as HTMLInputElement).value = 'f';
		await campo.trigger('input');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();
		loQueSePidio.length = 0;
	}

	async function ctrlP() {
		await montado?.get('input').trigger('keydown', { key: 'p', ctrlKey: true });
		await settle();
	}

	const comandos = () => loQueSePidio.map((c) => c.comando);

	test('sobre una app sin fijar la fija y rehace la búsqueda', async () => {
		await abrirCon([fila('aplicacion', { id: 'firefox.desktop' })]);

		await ctrlP();

		expect(loQueSePidio[0]).toEqual({
			comando: 'fijar',
			args: { id: 'firefox.desktop', accion: null },
		});
		expect(comandos()).toContain('buscar');
		expect(comandos().indexOf('buscar')).toBeGreaterThan(comandos().indexOf('fijar'));
	});

	test('sobre una fila ya fijada la suelta', async () => {
		await abrirCon([fila('aplicacion', { id: 'firefox.desktop', fijado: true })]);

		await ctrlP();

		expect(comandos()).toContain('soltar');
		expect(comandos()).not.toContain('fijar');
	});

	test('con Cmd+P (meta) también fija', async () => {
		await abrirCon([fila('archivo', { id: '/home/a/nota.txt' })]);

		await montado?.get('input').trigger('keydown', { key: 'P', metaKey: true });
		await settle();

		expect(comandos()).toContain('fijar');
	});

	test('sobre una cuenta o un proceso no fija ni suelta nada', async () => {
		for (const origen of ['calculo', 'proceso'] as const) {
			olvidarTodo();
			montado?.unmount();
			await abrirCon([fila(origen)]);

			await ctrlP();

			expect(comandos()).not.toContain('fijar');
			expect(comandos()).not.toContain('soltar');
		}
	});

	test('una «p» sola no fija: se escribe en el campo', async () => {
		await abrirCon([fila('aplicacion')]);

		await montado?.get('input').trigger('keydown', { key: 'p' });
		await settle();

		expect(comandos()).not.toContain('fijar');
	});

	test('si el backend no puede guardar el pin no rehace la búsqueda', async () => {
		await abrirCon([fila('aplicacion')]);
		contestar('fijar', async () => {
			throw 'lanzador.sinRegistroUso';
		});
		const errores = console.error;
		console.error = () => {};
		try {
			await ctrlP();
		} finally {
			console.error = errores;
		}

		expect(comandos()).toEqual(['fijar']);
	});
});
