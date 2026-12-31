/**
 * La ventana del lanzador, montada.
 *
 * Lo que se comprueba acá no es el dibujo: es el teclado y las carreras. Un
 * lanzador se usa sin mirar —se escribe, se aprieta Enter— y las dos formas de
 * romperlo son que la flecha no lleve a donde se ve y que la lista que se ve no
 * sea la de lo que se escribió.
 */

import { afterEach, beforeEach, describe, expect, spyOn, test } from 'bun:test';
import { mount, type VueWrapper } from '@vue/test-utils';
import { nextTick } from 'vue';
import { ListRow, SearchField } from '@vasakgroup/vue-libvasak';
import { RESULT_LIST_ID, resultOptionId } from '@/components/ResultList.vue';
import Launcher from '@/views/Launcher.vue';
import { contestar, emitir, laVentanaRecibio, loQueSePidio, olvidarTodo } from './dobles';

/** Los prefijos de fábrica, como los devuelve el comando `prefijos`. */
const PREFIJOS_DE_FABRICA = {
	shell: '>',
	web: '?',
	emoji: ':',
	apps: 'a',
	files: 'f',
	windows: 'w',
	kill: '!',
	snippets: ';',
};

/** Más que la espera del lanzador, que es de 40 ms. */
const AFTER_DELAY = 80;

/** Si se le pidió al backend que esconda la ventana. */
function wasHidden() {
	return loQueSePidio.some((call) => call.comando === 'esconder');
}

function row(titulo: string, accion: string | null = null) {
	return {
		id: `${titulo}.desktop`,
		accion,
		titulo,
		subtitulo: null,
		subtituloDato: null,
		icono: null,
		puntaje: 100,
		origen: 'aplicacion' as const,
	};
}

/** Una fila de cualquier otro proveedor. */
function fromProvider(
	origen:
		| 'calculo'
		| 'emoji'
		| 'snippet'
		| 'web'
		| 'comando'
		| 'reciente'
		| 'completar'
		| 'configuracion'
		| 'ventana'
		| 'archivo'
		| 'sistema'
		| 'proceso',
	id: string
) {
	return {
		id,
		accion: null,
		titulo: id,
		subtitulo: null,
		subtituloDato: null,
		icono: null,
		puntaje: 1000,
		origen,
	};
}

/** Una fila de cálculo: lo que se copia va en `id`. */
function calculation(value: string) {
	return {
		id: value,
		accion: null,
		titulo: value,
		subtitulo: 'lanzador.copiar',
		subtituloDato: null,
		icono: 'accessories-calculator',
		puntaje: 1000,
		origen: 'calculo' as const,
	};
}

async function settle(rounds = 6) {
	for (let i = 0; i < rounds; i++) {
		await nextTick();
	}
}

function sleep(ms: number) {
	return new Promise((done) => setTimeout(done, ms));
}

let view: VueWrapper | null = null;

async function type(texto: string) {
	const field = view?.get('input');
	(field?.element as HTMLInputElement).value = texto;
	await field?.trigger('input');
}

async function press(key: string) {
	await view?.get('input').trigger('keydown', { key });
	await settle();
}

beforeEach(() => {
	olvidarTodo();
});

afterEach(() => {
	view?.unmount();
	view = null;
});

describe('buscar', () => {
	test('lo que se escribe se le pide al backend', async () => {
		contestar('buscar', async () => [row('Firefox')]);
		view = mount(Launcher);

		await type('fire');
		await sleep(AFTER_DELAY);
		await settle();

		expect(loQueSePidio.map((call) => call.comando)).toContain('buscar');
		expect(view.text()).toContain('Firefox');
	});

	test('una palabra escrita rápido es una sola consulta', async () => {
		// La espera no es para no cargar al backend: es para no pintar una lista
		// por cada tecla.
		contestar('buscar', async () => []);
		view = mount(Launcher);

		for (const texto of ['f', 'fi', 'fir', 'fire']) {
			await type(texto);
		}
		await sleep(AFTER_DELAY);

		const queries = loQueSePidio.filter((call) => call.comando === 'buscar');
		expect(queries).toHaveLength(1);
		expect(queries[0]?.args.consulta).toBe('fire');
	});

	test('con el campo vacío no se le pregunta nada al backend', async () => {
		// El lanzador abre con el campo vacío: preguntar ahí sería devolver el
		// catálogo entero para no mostrar nada.
		contestar('buscar', async () => [row('Firefox')]);
		view = mount(Launcher);

		await type('  ');
		await sleep(AFTER_DELAY);
		await settle();

		expect(loQueSePidio.filter((call) => call.comando === 'buscar')).toHaveLength(0);
	});

	test('una respuesta vieja no pisa a la nueva', async () => {
		// La carrera: la consulta que salió antes tarda más. Sin el número de
		// consulta se ve la lista de «fir» después de haber escrito «firefox».
		let soltarLaVieja = () => {};
		let cual = 0;
		contestar('buscar', async () => {
			cual++;
			if (cual === 1) {
				return new Promise((done) => {
					soltarLaVieja = () => done([row('Lo viejo')]);
				});
			}
			return [row('Lo nuevo')];
		});

		view = mount(Launcher);
		await type('fir');
		await sleep(AFTER_DELAY);
		await type('firefox');
		await sleep(AFTER_DELAY);
		await settle();

		expect(view.text()).toContain('Lo nuevo');

		// Y ahora contesta la primera, tarde.
		soltarLaVieja();
		await settle();

		expect(view.text()).toContain('Lo nuevo');
		expect(view.text()).not.toContain('Lo viejo');
	});

	test('instalar algo con la ventana abierta rehace la búsqueda', async () => {
		let cuantas = 0;
		contestar('buscar', async () => {
			cuantas++;
			return cuantas === 1 ? [row('Uno')] : [row('Uno'), row('Dos')];
		});

		view = mount(Launcher);
		await type('u');
		await sleep(AFTER_DELAY);
		await settle();
		expect(view.text()).not.toContain('Dos');

		await emitir('catalogo-cambiado');
		await settle();

		expect(view.text()).toContain('Dos');
	});
});

describe('cuando la ventana vuelve a aparecer', () => {
	test('queda como recién abierta', async () => {
		// La ventana se construye al levantar la sesión y vive escondida: el
		// montaje pasa una vez y la apertura, cientos. Sin limpiar al aparecer,
		// el lanzador se abre con lo que se escribió la vez anterior.
		contestar('buscar', async () => [row('Firefox')]);
		view = mount(Launcher);

		await type('fire');
		await sleep(AFTER_DELAY);
		await settle();
		expect(view.text()).toContain('Firefox');

		await emitir('prism:mostrada');
		await settle();

		expect((view.get('input').element as HTMLInputElement).value).toBe('');
		expect(view.text()).not.toContain('Firefox');
	});

	test('y una respuesta de antes de cerrar no aparece después', async () => {
		// La consulta que quedó en vuelo al esconder la ventana contesta cuando
		// ya se reabrió: sin descartarla, aparecen los resultados de la búsqueda
		// anterior sobre un campo vacío.
		let contestarLaDeAntes = () => {};
		contestar('buscar', async () => {
			return new Promise((done) => {
				contestarLaDeAntes = () => done([row('Lo de antes')]);
			});
		});

		view = mount(Launcher);
		await type('fire');
		await sleep(AFTER_DELAY);

		await emitir('prism:mostrada');
		await settle();
		contestarLaDeAntes();
		await settle();

		expect(view.text()).not.toContain('Lo de antes');
	});
});

describe('el teclado', () => {
	async function conTres() {
		contestar('buscar', async () => [row('Uno'), row('Dos'), row('Tres')]);
		view = mount(Launcher);
		await type('o');
		await sleep(AFTER_DELAY);
		await settle();
	}

	function selectedIndex() {
		return view?.findAll('[role="option"]').findIndex(
			(option) => option.attributes('aria-selected') === 'true'
		);
	}

	test('la primera viene elegida', async () => {
		// Escribir y apretar Enter tiene que abrir lo primero sin tocar nada más.
		await conTres();
		expect(selectedIndex()).toBe(0);
	});

	test('las flechas mueven la elección', async () => {
		await conTres();

		await press('ArrowDown');
		expect(selectedIndex()).toBe(1);

		await press('ArrowUp');
		expect(selectedIndex()).toBe(0);
	});

	test('y dan la vuelta en las dos puntas', async () => {
		// En una lista corta es más rápido que volver arriba a mano.
		await conTres();

		await press('ArrowUp');
		expect(selectedIndex()).toBe(2);

		await press('ArrowDown');
		expect(selectedIndex()).toBe(0);
	});

	test('Enter lanza la elegida y esconde la ventana', async () => {
		contestar('ejecutar_fila', async () => undefined);
		await conTres();

		await press('ArrowDown');
		await press('Enter');
		await settle();

		const launched = loQueSePidio.find((call) => call.comando === 'ejecutar_fila');
		expect(launched?.args).toEqual({ resultado: row('Dos') });
		expect(wasHidden()).toBe(true);
	});

	test('y la esconde también si el lanzamiento falla', async () => {
		// Dejarla abierta con la consulta puesta parece que no se apretó nada.
		contestar('ejecutar_fila', async () => {
			throw new Error('no se pudo');
		});
		await conTres();

		await press('Enter');
		await settle();

		expect(wasHidden()).toBe(true);
	});

	test('Escape esconde y deja el campo limpio', async () => {
		// Esconder y no cerrar: la ventana se construye una vez, que es lo que
		// hace que abrir el lanzador sea instantáneo.
		await conTres();

		await press('Escape');
		await settle();

		expect(wasHidden()).toBe(true);
		expect((view?.get('input').element as HTMLInputElement).value).toBe('');
	});

	test('esconder pasa por el backend y no por la ventana de Tauri', async () => {
		// Lo que se ve es la superficie de capa a la que se mudó el WebView; el
		// armazón de Tauri está escondido y vacío desde que arrancó, así que
		// esconderlo a él no hace nada visible.
		await conTres();

		await press('Escape');
		await settle();

		expect(laVentanaRecibio).not.toContain('hide');
	});

	test('una cuenta se copia y no se lanza', async () => {
		// Apretar Enter sobre «4» no puede intentar abrir un programa llamado
		// «4»: la fila dice de dónde salió y eso decide qué pasa.
		contestar('buscar', async () => [calculation('4')]);
		contestar('ejecutar_fila', async () => undefined);
		view = mount(Launcher);

		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();

		// Qué se hace con una cuenta lo decide el backend por el `origen` de la
		// fila: la ventana manda la fila entera y nada más.
		const sent = loQueSePidio.filter((call) => call.comando === 'ejecutar_fila');
		expect(sent).toHaveLength(1);
		expect(sent[0]?.args).toEqual({ resultado: calculation('4') });
		expect(wasHidden()).toBe(true);
	});

	test('cada proveedor le manda su fila entera al backend al apretar Enter', async () => {
		// Qué hace cada forma de fila —copiar, abrir, ejecutar, cerrar— lo decide
		// el backend por el `origen` (`ejecutor_de`, probado en Rust). La ventana
		// no adivina nada: manda la fila tal cual y no elige comando.
		const rows = [
			fromProvider('emoji', '🔥'),
			fromProvider('web', 'https://duckduckgo.com/?q=gatos'),
			fromProvider('reciente', '/home/pato/notas.md'),
			fromProvider('comando', 'systemctl --user status'),
			fromProvider('configuracion', 'network-wifi'),
			fromProvider('ventana', '12'),
			fromProvider('archivo', '/home/pato/notas.md'),
			fromProvider('sistema', 'apagar'),
			fromProvider('proceso', '4242'),
			fromProvider('snippet', 'firma'),
			calculation('4'),
			row('Firefox', 'nueva-ventana'),
		];

		for (const fila of rows) {
			olvidarTodo();
			contestar('buscar', async () => [fila]);
			contestar('ejecutar_fila', async () => undefined);
			view?.unmount();
			view = mount(Launcher);

			await type('x');
			await sleep(AFTER_DELAY);
			await settle();
			await press('Enter');
			// Cerrar un proceso pide un segundo Enter; para el resto sobra.
			if (fila.origen === 'proceso') {
				await press('Enter');
			}
			await settle();

			const sent = loQueSePidio.filter((call) => call.comando === 'ejecutar_fila');
			expect(sent, `${fila.origen} tenía que mandarse una vez a ejecutar_fila`).toHaveLength(1);
			expect(sent[0]?.args, fila.origen).toEqual({ resultado: fila });
			// Los comandos sueltos de antes ya no existen.
			for (const viejo of [
				'lanzar',
				'ejecutar',
				'abrir_configuracion',
				'presentar_ventana',
				'ejecutar_accion_sistema',
				'matar_proceso',
			]) {
				expect(
					loQueSePidio.some((call) => call.comando === viejo),
					`${fila.origen} no tenía que invocar ${viejo}`
				).toBe(false);
			}
		}
	});

	describe('cerrar un proceso pide confirmación', () => {
		/** Una lista con filas de proceso; el `id` es el PID. */
		async function conProcesos(...pids: string[]) {
			contestar('buscar', async () => pids.map((pid) => fromProvider('proceso', pid)));
			contestar('ejecutar_fila', async () => undefined);
			view = mount(Launcher);
			await type('x');
			await sleep(AFTER_DELAY);
			await settle();
		}

		function killRequests() {
			return loQueSePidio.filter((call) => call.comando === 'ejecutar_fila');
		}

		/** El PID —el `id` de la fila— que viajó en la primera orden de cierre. */
		function killedId() {
			return (killRequests()[0]?.args.resultado as { id: string } | undefined)?.id;
		}

		function confirmationText() {
			return view?.find('[role="alert"]').text() ?? '';
		}

		test('el primer Enter muestra el cartel y no cierra nada', async () => {
			await conProcesos('4242');

			await press('Enter');

			expect(confirmationText()).toContain('lanzador.confirmarCierre');
			expect(killRequests()).toHaveLength(0);
			expect(wasHidden()).toBe(false);
		});

		test('el segundo Enter cierra el proceso y esconde la ventana', async () => {
			await conProcesos('4242');

			await press('Enter');
			expect(killRequests()).toHaveLength(0);
			await press('Enter');

			// El `id` de la fila es el PID: va tal cual al backend, que lo parsea.
			expect(killRequests()).toHaveLength(1);
			expect(killedId()).toBe('4242');
			expect(wasHidden()).toBe(true);
		});

		test('Escape cancela la confirmación sin cerrar ni esconder', async () => {
			await conProcesos('4242');

			await press('Enter');
			await press('Escape');

			expect(killRequests()).toHaveLength(0);
			expect(wasHidden()).toBe(false);
			expect(view?.find('[role="alert"]').exists()).toBe(false);
		});

		test('escribir cancela la confirmación', async () => {
			await conProcesos('4242');

			await press('Enter');
			expect(view?.find('[role="alert"]').exists()).toBe(true);
			await type('xy');
			await settle();

			expect(view?.find('[role="alert"]').exists()).toBe(false);
			expect(killRequests()).toHaveLength(0);
			expect(wasHidden()).toBe(false);
		});

		test('si el cierre falla se muestra el error y la ventana queda abierta', async () => {
			await conProcesos('4242');
			contestar('ejecutar_fila', async () => {
				throw new Error('lanzador.cierreSinPermiso');
			});

			await press('Enter');
			await press('Enter');

			expect(killRequests()).toHaveLength(1);
			expect(confirmationText()).toContain('lanzador.cierreSinPermiso');
			expect(wasHidden()).toBe(false);
		});

		test('un Enter mantenido apretado confirma pero no alcanza para cerrar', async () => {
			// La repetición de una tecla sostenida no es un segundo apretón: sin
			// ignorarla, mantener Enter confirma con el primer evento y cierra con
			// el siguiente.
			await conProcesos('4242');

			await press('Enter');
			await view?.get('input').trigger('keydown', { key: 'Enter', repeat: true });
			await settle();

			expect(confirmationText()).toContain('lanzador.confirmarCierre');
			expect(killRequests()).toHaveLength(0);
			expect(wasHidden()).toBe(false);

			// Un Enter aparte, sin repetición, sí confirma el cierre.
			await press('Enter');

			expect(killRequests()).toHaveLength(1);
		});

		test('las flechas siguen repitiendo con la tecla sostenida', async () => {
			await conProcesos('111', '222');

			await view?.get('input').trigger('keydown', { key: 'ArrowDown', repeat: true });
			await settle();
			await press('Enter');
			await press('Enter');

			expect(killedId()).toBe('222');
		});

		test('con el cierre en vuelo otro Enter no manda la señal dos veces', async () => {
			await conProcesos('4242');
			let soltar = () => {};
			contestar(
				'ejecutar_fila',
				() =>
					new Promise<undefined>((done) => {
						soltar = () => done(undefined);
					})
			);

			await press('Enter');
			await press('Enter');
			expect(killRequests()).toHaveLength(1);

			// El primero sigue sin contestar: otro Enter no tiene que mandar uno más.
			await press('Enter');
			expect(killRequests()).toHaveLength(1);

			soltar();
			await settle();
			expect(wasHidden()).toBe(true);
		});

		test('un rechazo viejo no pisa la confirmación nueva', async () => {
			// El cierre de A queda en vuelo; se escribe otra cosa y se confirma B.
			// Cuando A por fin falla, el cartel de B tiene que seguir ahí y el
			// error de A no tiene que aparecer.
			let rechazarA = () => {};
			let cual = 0;
			contestar('buscar', async () => {
				cual++;
				return [fromProvider('proceso', cual === 1 ? '111' : '222')];
			});
			contestar(
				'ejecutar_fila',
				() =>
					new Promise<undefined>((_, rechazar) => {
						rechazarA = () => rechazar(new Error('lanzador.cierreSinPermiso'));
					})
			);
			view = mount(Launcher);
			await type('a');
			await sleep(AFTER_DELAY);
			await settle();

			await press('Enter');
			await press('Enter');
			expect(killRequests()).toHaveLength(1);
			expect(killedId()).toBe('111');

			await type('b');
			await sleep(AFTER_DELAY);
			await settle();
			await press('Enter');
			expect(confirmationText()).toContain('lanzador.confirmarCierre');

			rechazarA();
			await settle();

			expect(confirmationText()).toContain('lanzador.confirmarCierre');
			expect(confirmationText()).not.toContain('lanzador.cierreSinPermiso');
			expect(wasHidden()).toBe(false);
		});

		test('elegir otra fila con una confirmación pendiente confirma la nueva y no cierra la anterior', async () => {
			await conProcesos('111', '222');

			await press('Enter');
			await press('ArrowDown');
			await press('Enter');

			expect(killRequests()).toHaveLength(0);
			expect(confirmationText()).toContain('lanzador.confirmarCierre');

			await press('Enter');

			expect(killRequests()).toHaveLength(1);
			expect(killedId()).toBe('222');
		});
	});

	describe('una acción de sistema que falla', () => {
		async function conAccion() {
			contestar('buscar', async () => [fromProvider('sistema', 'apagar')]);
			view = mount(Launcher);
			await type('x');
			await sleep(AFTER_DELAY);
			await settle();
		}

		test('deja la ventana abierta y muestra el error', async () => {
			contestar('ejecutar_fila', async () => {
				throw new Error('lanzador.accionSistemaFallo');
			});
			await conAccion();

			await press('Enter');

			expect(loQueSePidio.filter((call) => call.comando === 'ejecutar_fila')).toHaveLength(1);
			expect(view?.find('[role="alert"]').text()).toContain('lanzador.accionSistemaFallo');
			expect(wasHidden()).toBe(false);
		});

		test('si sale bien esconde la ventana y no hay error', async () => {
			contestar('ejecutar_fila', async () => undefined);
			await conAccion();

			await press('Enter');

			expect(view?.find('[role="alert"]').exists()).toBe(false);
			expect(wasHidden()).toBe(true);
		});

		test('un rechazo viejo no pisa lo que se escribió después', async () => {
			let rechazar = () => {};
			contestar(
				'ejecutar_fila',
				() =>
					new Promise<undefined>((_, no) => {
						rechazar = () => no(new Error('lanzador.accionSistemaFallo'));
					})
			);
			await conAccion();

			await press('Enter');
			await type('y');
			await settle();
			rechazar();
			await settle();

			expect(view?.find('[role="alert"]').exists()).toBe(false);
		});

		test('el rechazo tardío de una acción anterior no pisa el error de la siguiente', async () => {
			const rechazos = new Map<string, (e: Error) => void>();
			contestar(
				'ejecutar_fila',
				(args) =>
					new Promise<undefined>((_, no) => {
						rechazos.set(String((args.resultado as { id: string }).id), no);
					})
			);
			contestar('buscar', async () => [
				fromProvider('sistema', 'apagar'),
				fromProvider('sistema', 'reiniciar'),
			]);
			view = mount(Launcher);
			await type('x');
			await sleep(AFTER_DELAY);
			await settle();

			// Dos acciones seguidas, sin escribir en el medio.
			await press('Enter');
			await press('ArrowDown');
			await press('Enter');
			expect(rechazos.size).toBe(2);

			// Rechaza primero la segunda, y después la primera (la tardía).
			rechazos.get('reiniciar')?.(new Error('error de reiniciar'));
			await settle();
			expect(view?.find('[role="alert"]').text()).toContain('error de reiniciar');

			rechazos.get('apagar')?.(new Error('error de apagar'));
			await settle();

			expect(view?.find('[role="alert"]').text()).toContain('error de reiniciar');
			expect(view?.find('[role="alert"]').text()).not.toContain('error de apagar');
		});
	});

	test('una fila de completar escribe en el campo y no cierra', async () => {
		// Un bang a medias: ofrecerle a alguien que siga escribiendo es más útil
		// que no ofrecerle nada, y cerrar la ventana ahí sería lo contrario de lo
		// que pidió.
		contestar('prefijos', async () => PREFIJOS_DE_FABRICA);
		contestar('buscar', async () => [fromProvider('completar', '!w ')]);
		view = mount(Launcher);
		await settle();

		await type('?!w');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();

		// El bang vuelve con el prefijo de ruteo de la web: sin él la próxima
		// búsqueda iría a otro proveedor (#90).
		expect((view.get('input').element as HTMLInputElement).value).toBe('?!w ');
		expect(wasHidden()).toBe(false);
	});

	describe('el autocompletado web conserva el prefijo de ruteo activo (#90)', () => {
		async function completarBang(prefijos: typeof PREFIJOS_DE_FABRICA, escrito: string) {
			contestar('prefijos', async () => prefijos);
			contestar('buscar', async () => [fromProvider('completar', '!w ')]);
			view = mount(Launcher);
			await settle();

			await type(escrito);
			await sleep(AFTER_DELAY);
			await settle();
			loQueSePidio.length = 0;
			await press('Enter');
			await sleep(AFTER_DELAY);
			await settle();
		}

		function consultas() {
			return loQueSePidio
				.filter((call) => call.comando === 'buscar')
				.map((call) => call.args.consulta);
		}

		test('con el web de fábrica el campo queda con el prefijo y se busca con él', async () => {
			await completarBang(PREFIJOS_DE_FABRICA, '?!w');

			expect((view?.get('input').element as HTMLInputElement).value).toBe('?!w ');
			expect(consultas()).toContain('?!w ');
		});

		test('con el web remapeado el campo lleva el prefijo nuevo y no cae en el de procesos', async () => {
			await completarBang({ ...PREFIJOS_DE_FABRICA, web: '/' }, '/!w');

			expect((view?.get('input').element as HTMLInputElement).value).toBe('/!w ');
			expect(consultas()).toContain('/!w ');
			// Sin el prefijo, `!w ` lo atrapa el proveedor de procesos (`!`).
			expect(consultas()).not.toContain('!w ');
		});
	});

	test('con la lista vacía las flechas no hacen nada', async () => {
		contestar('buscar', async () => []);
		view = mount(Launcher);
		await type('zzz');
		await sleep(AFTER_DELAY);
		await settle();

		await press('ArrowDown');
		await press('Enter');

		expect(loQueSePidio.filter((call) => call.comando === 'ejecutar_fila')).toHaveLength(0);
	});
});

describe('la ayuda de los prefijos', () => {
	test('se ve con el campo vacío', async () => {
		// Es el único momento en que hay lugar para decir que los prefijos
		// existen, y una sintaxis que no se ve es una sintaxis que no se usa: es
		// lo que le pasó a la búsqueda vieja, que no tenía ni atajo.
		const launcher = mount(Launcher);
		await nextTick();

		expect(launcher.text()).toContain('lanzador.prefijos');
		launcher.unmount();
	});

	test('y se va apenas se escribe', async () => {
		// Con algo escrito el lugar es de los resultados.
		contestar('buscar', async () => []);
		const launcher = mount(Launcher);
		await launcher.find('input').setValue('firefox');
		await new Promise((done) => setTimeout(done, AFTER_DELAY));
		await nextTick();

		expect(launcher.text()).not.toContain('lanzador.prefijos');
		launcher.unmount();
	});
});

describe('las piezas salen de la librería', () => {
	test('el campo es el SearchField grande y sin canto', async () => {
		view = mount(Launcher);
		await nextTick();

		const search = view.findComponent(SearchField);
		expect(search.exists()).toBe(true);
		expect(search.props('size')).toBe('lg');
		expect(search.props('bare')).toBe(true);
		// Sin la cruz: Escape ya vacía y esconde, y una cruz sería un control
		// que la pantalla no tenía.
		expect(search.props('clearable')).toBe(false);
	});

	test('y anuncia la lista que maneja y la opción marcada', async () => {
		// Es lo que deja que un lector de pantalla diga por cuál resultado se
		// pasa con las flechas sin sacar el foco del campo.
		contestar('buscar', async () => [row('Firefox'), row('Files')]);
		view = mount(Launcher);
		await type('fi');
		await sleep(AFTER_DELAY);
		await settle();

		const input = view.get('input');
		expect(input.attributes('role')).toBe('combobox');
		expect(input.attributes('aria-controls')).toBe(RESULT_LIST_ID);
		expect(input.attributes('aria-expanded')).toBe('true');
		expect(input.attributes('aria-activedescendant')).toBe(resultOptionId(0));

		await press('ArrowDown');
		expect(view.get('input').attributes('aria-activedescendant')).toBe(resultOptionId(1));
		expect(view.find(`#${resultOptionId(1)}`).attributes('aria-selected')).toBe('true');
	});

	test('sin resultados no dice que maneje una lista', async () => {
		view = mount(Launcher);
		await nextTick();

		const input = view.get('input');
		expect(input.attributes('role')).toBeUndefined();
		expect(input.attributes('aria-controls')).toBeUndefined();
		expect(input.attributes('aria-activedescendant')).toBeUndefined();
	});

	test('las filas son ListRow', async () => {
		contestar('buscar', async () => [row('Firefox')]);
		view = mount(Launcher);
		await type('fire');
		await sleep(AFTER_DELAY);
		await settle();

		expect(view.findAllComponents(ListRow)).toHaveLength(1);
	});

	test('el panel es la superficie translúcida del escritorio, con la esquina de la ventana', async () => {
		// La regresión de antes: decía `rounded-window`, que no existe, y el
		// panel abría con las esquinas cuadradas. Y va en `ui-shell`, no en
		// `ui-float`: opaco tapaba el desenfoque que pone Wayfire detrás
		// (vue-libvasak `docs/once-ui.md` §13).
		view = mount(Launcher);
		await nextTick();

		const panel = view.get('.rounded-corner-window');
		expect(panel.classes()).toEqual(expect.arrayContaining(['bg-ui-shell', 'shadow-surface-l']));
		expect(panel.classes().some((name) => /^bg-ui-(?:bg|float)/.test(name))).toBe(false);
		expect(panel.classes().some((name) => name.includes('backdrop-blur'))).toBe(false);
	});

	test('el canto de afuera del panel es el que se elige en Configuración, no el fijo', async () => {
		// El lanzador es un emergente del escritorio, como el panel y los
		// carteles: su borde de afuera sigue el grosor y el color de
		// `style.border` (vue-libvasak 2.16, utilidad `window-border`). Con
		// `border border-ui-line` se quedaba con el canto fino de siempre
		// aunque el resto del escritorio cambiara.
		view = mount(Launcher);
		await nextTick();

		const panel = view.get('.rounded-corner-window');
		expect(panel.classes()).toContain('window-border');
		expect(panel.classes()).not.toContain('border-ui-line');
		expect(panel.classes()).not.toContain('border');
	});
});

describe('cuando falla elegir algo que se copia', () => {
	test('el diario no recibe el texto del fragmento', async () => {
		// En un fragmento el `id` es el texto ya expandido, y puede ser privado:
		// lo que falló va al diario por su origen, nunca por su contenido.
		const secreto = 'clave-privada-9f3a1c';
		contestar('buscar', async () => [fromProvider('snippet', secreto)]);
		contestar('ejecutar_fila', async () => {
			throw new Error('wl-copy no está');
		});
		const diario = spyOn(console, 'error').mockImplementation(() => {});
		try {
			view = mount(Launcher);
			await type('fr');
			await sleep(AFTER_DELAY);
			await settle();

			await press('Enter');
			await settle();

			expect(loQueSePidio.some((call) => call.comando === 'ejecutar_fila')).toBe(true);
			expect(diario).toHaveBeenCalled();
			const registrado = JSON.stringify(
				diario.mock.calls.map((args) => args.map((a) => (a instanceof Error ? a.message : a)))
			);
			expect(registrado).not.toContain(secreto);
			expect(registrado).toContain('snippet');
		} finally {
			diario.mockRestore();
		}
	});
});

describe('pegar el resultado en la ventana enfocada (#84)', () => {
	async function elegirLaFila(fila: ReturnType<typeof calculation>) {
		contestar('buscar', async () => [fila]);
		view = mount(Launcher);
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();
	}

	const comandos = () => loQueSePidio.map((call) => call.comando);

	test('una fila que copió se pega, y recién después de esconder la barra', async () => {
		contestar('ejecutar_fila', async () => true);

		await elegirLaFila(calculation('4'));

		const orden = comandos();
		expect(orden).toContain('pegar_en_foco');
		expect(orden.indexOf('esconder')).toBeGreaterThanOrEqual(0);
		expect(orden.indexOf('pegar_en_foco')).toBeGreaterThan(orden.indexOf('esconder'));
		expect(orden.filter((c) => c === 'pegar_en_foco')).toHaveLength(1);
	});

	test('una fila que no copió no se pega', async () => {
		contestar('ejecutar_fila', async () => false);

		await elegirLaFila(calculation('4'));

		expect(wasHidden()).toBe(true);
		expect(comandos()).not.toContain('pegar_en_foco');
	});

	test('si copiar falla no se pega nada', async () => {
		// Pegar sin haber copiado pegaría lo que hubiera antes en el portapapeles.
		contestar('ejecutar_fila', async () => {
			throw new Error('no se pudo copiar');
		});

		await elegirLaFila(calculation('4'));

		expect(wasHidden()).toBe(true);
		expect(comandos()).not.toContain('pegar_en_foco');
	});

	const pedidosDePegado = () =>
		loQueSePidio.filter((call) => call.comando === 'pegar_en_foco').map((call) => call.args);

	test('el pegado lleva la generación de la apertura en que se eligió la fila', async () => {
		contestar('ejecutar_fila', async () => true);
		contestar('buscar', async () => [calculation('4')]);
		view = mount(Launcher);
		await settle();
		await emitir('prism:mostrada', 7);
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();

		expect(pedidosDePegado()).toEqual([{ generacion: 7 }]);
	});

	test('descartar y reabrir con la copia en vuelo pide el pegado con la generación vieja (#108)', async () => {
		// La copia queda abierta mientras la barra se descarta y se reabre: llega una
		// nueva `prism:mostrada` con generación mayor. El pegado se pide igual, pero con
		// la generación de la apertura en que se eligió, que el backend ya no tiene
		// por vigente y por eso lo rechaza.
		let soltar: (copio: boolean) => void = () => {};
		const copia = new Promise<boolean>((resolve) => {
			soltar = resolve;
		});
		contestar('ejecutar_fila', async () => copia);
		contestar('buscar', async () => [calculation('4')]);
		view = mount(Launcher);
		await settle();
		await emitir('prism:mostrada', 1);
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();

		await press('Enter');
		await emitir('prism:mostrada', 2);
		soltar(true);
		await settle();

		expect(pedidosDePegado()).toEqual([{ generacion: 1 }]);
	});

	test('si la primera apertura salió antes de montar, el pegado lleva la generación del backend', async () => {
		// Arranque por atajo: la ventana se mostró (generación 5) antes de que la
		// interfaz registrara el oyente, así que `prism:mostrada` nunca llega. Sin
		// sincronizar al montar, el pegado se pediría con 0 y el backend lo rechazaría.
		contestar('generacion_apertura', async () => 5);
		contestar('ejecutar_fila', async () => true);
		contestar('buscar', async () => [calculation('4')]);
		view = mount(Launcher);
		await settle();
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();

		expect(pedidosDePegado()).toEqual([{ generacion: 5 }]);
	});

	test('la sincronización al montar no pisa una generación más nueva que trajo un evento', async () => {
		// El pedido de la generación sigue en vuelo cuando llega la apertura 9; al
		// resolver con 4 (más vieja) la generación vigente tiene que seguir en 9.
		let resolverGeneracion: (g: number) => void = () => {};
		contestar(
			'generacion_apertura',
			() =>
				new Promise<number>((resolve) => {
					resolverGeneracion = resolve;
				})
		);
		contestar('ejecutar_fila', async () => true);
		contestar('buscar', async () => [calculation('4')]);
		view = mount(Launcher);
		await settle();
		await emitir('prism:mostrada', 9);
		resolverGeneracion(4);
		await settle();
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();
		await press('Enter');
		await settle();

		expect(pedidosDePegado()).toEqual([{ generacion: 9 }]);
	});

	test('dos Enter seguidos sobre una fila que copia pegan una sola vez', async () => {
		// El primer copiado queda abierto hasta que entre el segundo Enter: así las dos
		// elecciones están en vuelo a la vez, como pasa con un doble Enter real.
		let soltar: (copio: boolean) => void = () => {};
		const primero = new Promise<boolean>((resolve) => {
			soltar = resolve;
		});
		let llamadas = 0;
		contestar('ejecutar_fila', async () => {
			llamadas++;
			return llamadas === 1 ? primero : true;
		});
		contestar('buscar', async () => [calculation('4')]);
		view = mount(Launcher);
		await type('2+2');
		await sleep(AFTER_DELAY);
		await settle();

		await press('Enter');
		await press('Enter');
		soltar(true);
		await settle();

		expect(llamadas).toBe(2);
		expect(comandos().filter((c) => c === 'pegar_en_foco')).toHaveLength(1);
	});
});
