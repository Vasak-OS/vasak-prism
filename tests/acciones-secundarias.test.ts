/**
 * Las acciones secundarias (#75): el servicio y el panel de Ctrl+K.
 *
 * Qué ofrece cada fila lo decide el backend (`acciones::secundarias`, probado en
 * Rust); acá se comprueba lo que la ventana hace con eso: qué le pide al backend,
 * a qué comando despacha cada operación y cómo responde el teclado.
 */

import { afterEach, beforeEach, describe, expect, spyOn, test } from 'bun:test';
import { mount, type VueWrapper } from '@vue/test-utils';
import { nextTick } from 'vue';
import {
	type AccionSecundaria,
	accionesSecundarias,
	ejecutarSecundaria,
	type Resultado,
} from '@/servicios/busqueda';
import Launcher from '@/views/Launcher.vue';
import ResultList from '@/components/ResultList.vue';
import { contestar, emitir, loQueSePidio, olvidarTodo } from './dobles';

const ESPERA_DEL_LANZADOR = 80;

const archivo: Resultado = {
	id: '/home/ana/informe.pdf',
	accion: null,
	titulo: 'informe.pdf',
	subtitulo: null,
	subtituloDato: null,
	icono: null,
	puntaje: 100,
	origen: 'archivo',
};

const ACCIONES: AccionSecundaria[] = [
	{
		id: 'copiar-ruta',
		etiqueta: 'lanzador.accionCopiarRuta',
		icono: 'edit-copy-symbolic',
		operacion: 'copiar',
		dato: '/home/ana/informe.pdf',
	},
	{
		id: 'revelar',
		etiqueta: 'lanzador.accionRevelar',
		icono: 'folder-open-symbolic',
		operacion: 'abrir',
		dato: '/home/ana',
	},
];

async function settle(rounds = 6) {
	for (let i = 0; i < rounds; i++) {
		await nextTick();
		await Promise.resolve();
	}
}

const dormir = (ms: number) => new Promise((listo) => setTimeout(listo, ms));

function comandos() {
	return loQueSePidio.map((call) => call.comando);
}

beforeEach(() => {
	olvidarTodo();
});

describe('servicio', () => {
	test('pide las acciones al backend mandando la fila entera', async () => {
		contestar('acciones_secundarias', async () => ACCIONES);

		const acciones = await accionesSecundarias(archivo);

		expect(acciones).toEqual(ACCIONES);
		expect(loQueSePidio).toEqual([
			{ comando: 'acciones_secundarias', args: { resultado: archivo } },
		]);
	});

	test('una acción de copiar despacha al comando copiar con el dato', async () => {
		contestar('copiar', async () => undefined);
		await ejecutarSecundaria(ACCIONES[0] as AccionSecundaria);
		expect(loQueSePidio).toEqual([
			{ comando: 'copiar', args: { texto: '/home/ana/informe.pdf' } },
		]);
	});

	test('una acción de abrir despacha al comando abrir con el destino', async () => {
		contestar('abrir', async () => undefined);
		await ejecutarSecundaria(ACCIONES[1] as AccionSecundaria);
		expect(loQueSePidio).toEqual([{ comando: 'abrir', args: { destino: '/home/ana' } }]);
	});
});

describe('panel de acciones en el lanzador', () => {
	let view: VueWrapper | null = null;

	afterEach(() => {
		view?.unmount();
		view = null;
	});

	async function press(key: string, extra: Record<string, unknown> = {}) {
		await view?.get('input').trigger('keydown', { key, ...extra });
		await settle();
	}

	const ctrlK = () => press('k', { ctrlKey: true });

	async function conUnArchivo(acciones: AccionSecundaria[] = ACCIONES) {
		contestar('buscar', async () => [archivo]);
		contestar('acciones_secundarias', async () => acciones);
		contestar('copiar', async () => undefined);
		contestar('abrir', async () => undefined);
		view = mount(Launcher);
		const campo = view.get('input');
		(campo.element as HTMLInputElement).value = 'informe';
		await campo.trigger('input');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();
	}

	const opciones = () => view?.findAll('#prism-actions [role="option"]') ?? [];
	const marcada = () => opciones().findIndex((o) => o.attributes('aria-selected') === 'true');

	test('Ctrl+K abre el panel con las acciones que contesta el backend', async () => {
		await conUnArchivo();
		expect(opciones()).toHaveLength(0);

		await ctrlK();

		const pedido = loQueSePidio.find((call) => call.comando === 'acciones_secundarias');
		expect((pedido?.args.resultado as Resultado).id).toBe(archivo.id);
		expect(opciones()).toHaveLength(2);
		expect(view?.text()).toContain('lanzador.accionCopiarRuta');
		expect(view?.text()).toContain('lanzador.accionRevelar');
	});

	test('Ctrl+K de nuevo cierra el panel', async () => {
		await conUnArchivo();
		await ctrlK();
		expect(opciones()).toHaveLength(2);

		await ctrlK();

		expect(opciones()).toHaveLength(0);
	});

	test('las flechas mueven la marca dentro del panel y dan la vuelta', async () => {
		await conUnArchivo();
		await ctrlK();
		expect(marcada()).toBe(0);

		await press('ArrowDown');
		expect(marcada()).toBe(1);
		await press('ArrowDown');
		expect(marcada()).toBe(0);
		await press('ArrowUp');
		expect(marcada()).toBe(1);
	});

	test('Enter ejecuta la acción marcada y esconde la ventana', async () => {
		await conUnArchivo();
		await ctrlK();
		await press('ArrowDown');

		await press('Enter');

		const abrir = loQueSePidio.find((call) => call.comando === 'abrir');
		expect(abrir?.args).toEqual({ destino: '/home/ana' });
		expect(comandos()).not.toContain('copiar');
		expect(comandos()).not.toContain('ejecutar_fila');
		expect(comandos()).toContain('esconder');
	});

	test('Enter sobre copiar copia el dato', async () => {
		await conUnArchivo();
		await ctrlK();

		await press('Enter');

		const copiar = loQueSePidio.find((call) => call.comando === 'copiar');
		expect(copiar?.args).toEqual({ texto: '/home/ana/informe.pdf' });
	});

	test('Escape cierra el panel sin esconder la ventana', async () => {
		await conUnArchivo();
		await ctrlK();

		await press('Escape');

		expect(opciones()).toHaveLength(0);
		expect(comandos()).not.toContain('esconder');
	});

	test('escribir cierra el panel', async () => {
		await conUnArchivo();
		await ctrlK();
		expect(opciones()).toHaveLength(2);

		const campo = view?.get('input');
		(campo?.element as HTMLInputElement).value = 'informes';
		await campo?.trigger('input');
		await settle();

		expect(opciones()).toHaveLength(0);
	});

	test('si el backend rechaza las acciones, Ctrl+K abre el panel vacío y no esconde la ventana', async () => {
		const consola = spyOn(console, 'error').mockImplementation(() => {});
		try {
			await conUnArchivo();
			contestar('acciones_secundarias', async () => {
				throw new Error('no se pudieron leer');
			});

			await ctrlK();

			expect(opciones()).toHaveLength(0);
			expect(view?.text()).toContain('lanzador.accionesVacio');
			expect(comandos()).not.toContain('esconder');
			expect(consola).toHaveBeenCalled();
		} finally {
			consola.mockRestore();
		}
	});

	test('una respuesta tardía de las acciones no reabre el panel si se escribió mientras tanto', async () => {
		await conUnArchivo();
		let resolver: (acciones: AccionSecundaria[]) => void = () => {};
		contestar(
			'acciones_secundarias',
			() => new Promise<AccionSecundaria[]>((listo) => (resolver = listo))
		);

		await ctrlK(); // queda esperando la respuesta
		expect(comandos()).toContain('acciones_secundarias'); // el pedido sí arrancó
		const campo = view?.get('input');
		(campo?.element as HTMLInputElement).value = 'informes';
		await campo?.trigger('input'); // onType cierra el panel
		await settle();

		resolver(ACCIONES); // y recién ahora contesta el backend
		await settle();

		expect(opciones()).toHaveLength(0);
		expect(view?.text()).not.toContain('lanzador.accionRevelar');
		expect(view?.text()).not.toContain('lanzador.accionesVacio');
	});

	test('mover la marca a otra fila con el panel abierto lo cierra', async () => {
		contestar('buscar', async () => [archivo, { ...archivo, id: '/home/ana/otro.pdf', titulo: 'otro.pdf' }]);
		contestar('acciones_secundarias', async () => ACCIONES);
		view = mount(Launcher);
		const campo = view.get('input');
		(campo.element as HTMLInputElement).value = 'pdf';
		await campo.trigger('input');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();

		await ctrlK();
		expect(opciones()).toHaveLength(2);

		view.findComponent(ResultList).vm.$emit('point', 1); // hover sobre otra fila
		await settle();

		expect(opciones()).toHaveLength(0);
		// Cerrado, no abierto pero vacío.
		expect(view?.text()).not.toContain('lanzador.accionesVacio');
	});

	test('cambiar la marca con el pedido pendiente no abre el panel con las acciones de la fila vieja', async () => {
		contestar('buscar', async () => [
			archivo,
			{ ...archivo, id: '/home/ana/otro.pdf', titulo: 'otro.pdf' },
		]);
		view = mount(Launcher);
		const campo = view.get('input');
		(campo.element as HTMLInputElement).value = 'pdf';
		await campo.trigger('input');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();
		let resolver: (acciones: AccionSecundaria[]) => void = () => {};
		contestar(
			'acciones_secundarias',
			() => new Promise<AccionSecundaria[]>((listo) => (resolver = listo))
		);

		await ctrlK(); // el panel todavía no se abrió: espera al backend
		expect(comandos()).toContain('acciones_secundarias');
		view.findComponent(ResultList).vm.$emit('point', 1); // cambia la fila marcada
		await settle();

		resolver(ACCIONES); // llegan las acciones de la fila A, tarde
		await settle();

		expect(opciones()).toHaveLength(0);
		expect(view?.text()).not.toContain('lanzador.accionesVacio');

		// Con el panel cerrado, Enter es la acción primaria de la fila nueva (la 1).
		contestar('ejecutar_fila', async () => undefined);
		await press('Enter');

		const ejecutadas = loQueSePidio.filter((call) => call.comando === 'ejecutar_fila');
		expect(ejecutadas.map((call) => call.args)).toEqual([
			{ resultado: { ...archivo, id: '/home/ana/otro.pdf', titulo: 'otro.pdf' } },
		]);
	});

	test('elegir una fila de proceso cierra el panel vacío y muestra la confirmación', async () => {
		const proceso = {
			...archivo,
			id: '4242',
			titulo: 'firefox',
			origen: 'proceso' as const,
		};
		contestar('buscar', async () => [proceso]);
		contestar('acciones_secundarias', async () => []);
		view = mount(Launcher);
		const campo = view.get('input');
		(campo.element as HTMLInputElement).value = '!fire';
		await campo.trigger('input');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();

		await ctrlK();
		expect(view?.text()).toContain('lanzador.accionesVacio');

		view.findComponent(ResultList).vm.$emit('choose', 0); // un clic en la fila
		await settle();

		expect(view?.text()).not.toContain('lanzador.accionesVacio');
		expect(view?.find('[role="alert"]').text()).toContain('lanzador.confirmarCierre');
		expect(comandos()).not.toContain('ejecutar_fila');
	});

	test('rehacer la búsqueda por un cambio del catálogo cierra el panel', async () => {
		await conUnArchivo();
		await ctrlK();
		expect(opciones()).toHaveLength(2);

		await emitir('catalogo-cambiado');
		await dormir(ESPERA_DEL_LANZADOR);
		await settle();

		expect(opciones()).toHaveLength(0);
	});

	test('una fila sin acciones abre el panel con el aviso y Enter no ejecuta nada', async () => {
		await conUnArchivo([]);
		await ctrlK();

		expect(opciones()).toHaveLength(0);
		expect(view?.text()).toContain('lanzador.accionesVacio');

		await press('Enter');

		expect(comandos()).not.toContain('copiar');
		expect(comandos()).not.toContain('abrir');
		expect(comandos()).not.toContain('ejecutar_fila');
	});
});
