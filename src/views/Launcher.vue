<script setup lang="ts">
/**
 * La ventana del lanzador: un campo, una lista, y el teclado.
 *
 * Tres cosas que no se ven en el dibujo y son la mitad del trabajo:
 *
 *  1. **Cada consulta lleva un número.** Las respuestas pueden llegar
 *     desordenadas —la que salió antes tarda más— y sin el número la vieja pisa
 *     a la nueva: se ve la lista de «fir» después de haber escrito «firefox».
 *  2. **La espera antes de buscar es corta**, 40 ms, porque el trabajo está en
 *     Rust. No es para no cargar al backend: es para no pintar una lista por
 *     cada tecla de una palabra escrita rápido.
 *  3. **El catálogo avisa cuando cambia.** Instalar algo mientras la ventana
 *     está abierta rehace la búsqueda sin que nadie toque nada.
 *
 * La ventana no se cierra nunca: se esconde. Se construye al levantar la sesión
 * y vive escondida, que es de lo que depende que abrir el lanzador sea
 * instantáneo. Por eso hay que limpiar al aparecer y no al montar — el montaje
 * pasa una vez y la apertura, cientos.
 */
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useI18n } from '@vasakgroup/tauri-plugin-i18n';
import { SearchField } from '@vasakgroup/vue-libvasak';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import ActionPanel, { ACTION_LIST_ID, actionOptionId } from '@/components/ActionPanel.vue';
import ResultList, { RESULT_LIST_ID, resultOptionId } from '@/components/ResultList.vue';
import {
	type AccionSecundaria,
	accionesSecundarias,
	buscar,
	elegir as chooseInBackend,
	ejecutarSecundaria,
	esconder,
	generacionApertura,
	pegarEnFoco,
	fijar as pinInBackend,
	puedeFijarse,
	type Resultado,
	soltar as unpinInBackend,
} from '@/servicios/busqueda';
import { prefijos as leerPrefijos, type Prefijos, textoDeAyuda } from '@/servicios/prefijos';
import { interpolar } from '@/tools/interpolar';

/** Lo que se espera entre la tecla y la consulta. */
const DELAY = 40;

const { t } = useI18n();

const query = ref('');
const results = ref<Resultado[]>([]);
const selected = ref(0);
const field = ref<InstanceType<typeof SearchField> | null>(null);

/**
 * Los prefijos activos, que el usuario pudo cambiar (#85). `null` hasta que el
 * backend contesta: se piden una vez al montar —la ventana vive montada y
 * escondida, así que están mucho antes de que alguien la abra—. Con ellos la
 * ayuda nombra los prefijos de verdad y el autocompletado web conserva el de
 * ruteo (#90).
 */
const prefijos = ref<Prefijos | null>(null);

/**
 * El proceso que espera confirmación. Cerrar un proceso no pasa de una: elegirlo
 * lo deja acá y muestra el cartel, y recién elegirlo de nuevo lo cierra. `null`
 * cuando no hay nada por confirmar.
 */
const confirming = ref<Resultado | null>(null);

/**
 * El panel de acciones secundarias (#75). Cuando está abierto, las acciones de la
 * fila marcada y cuál de ellas está apuntada; las teclas van al panel y no a la
 * lista. `panelAbierto` y no `acciones.length > 0` porque una fila sin acciones
 * abre el panel igual, con su mensaje de que no hay más que hacer: cerrarlo sin
 * avisar parecería que Ctrl+K no hizo nada.
 */
const panelAbierto = ref(false);
const acciones = ref<AccionSecundaria[]>([]);
const accionMarcada = ref(0);

/**
 * El error de la última acción que falló, para mostrarlo en vez de esconder la
 * ventana en silencio. Es una clave de i18n que manda el backend; vacío si no
 * hay error que mostrar.
 */
const actionError = ref('');

/** El cartel de confirmación, con el nombre y el PID del proceso a cerrar. */
const confirmMessage = computed(() =>
	confirming.value
		? interpolar(t('lanzador.confirmarCierre'), confirming.value.titulo, confirming.value.id)
		: ''
);

/**
 * La ayuda de la ventana vacía, con los prefijos activos interpolados (#90).
 *
 * Mientras los prefijos no llegaron se muestra la plantilla cruda: en la
 * práctica llegan al montar, mucho antes de la primera apertura, así que es sólo
 * una red por si el pedido fallara.
 */
const ayudaPrefijos = computed(() =>
	prefijos.value ? textoDeAyuda(t('lanzador.prefijos'), prefijos.value) : t('lanzador.prefijos')
);

/**
 * Qué lista maneja el campo y cuál de sus opciones está marcada, para que un
 * lector de pantalla la diga sin sacar el foco del campo. Con el panel de acciones
 * abierto y con acciones, lo que se recorre es el panel; si no, la lista de
 * resultados. Un panel vacío no es un listbox: su mensaje no es una opción.
 */
const panelEsListbox = computed(() => panelAbierto.value && acciones.value.length > 0);

const listboxId = computed(() => {
	if (panelEsListbox.value) return ACTION_LIST_ID;
	return results.value.length > 0 ? RESULT_LIST_ID : undefined;
});

const activeOptionId = computed(() => {
	if (panelEsListbox.value) return actionOptionId(accionMarcada.value);
	return results.value.length > 0 ? resultOptionId(selected.value) : undefined;
});

let queryNumber = 0;
let timer: ReturnType<typeof setTimeout> | null = null;
let stopCatalogListener: UnlistenFn | null = null;
let stopShownListener: UnlistenFn | null = null;
/** Hay un cierre en vuelo: no mandar otro para el mismo proceso. */
let killPending = false;
/** La «generación» de la interacción; cambia al escribir, resetear o confirmar
 *  otra fila, para descartar el rechazo de un pedido que ya quedó viejo. */
let actionGen = 0;
/** La «generación» del pedido de acciones secundarias; cambia al escribir, al
 *  cerrar el panel o al pedir otras, para descartar una respuesta que llega tarde
 *  y no reabrir el panel con las acciones de una fila que ya no está marcada. */
let accionesGen = 0;
/** La «generación» del pegado (#84): sube en cada elección que se ejecuta. Un
 *  segundo Enter entra antes de que el primero resuelva —`choose` no se espera—,
 *  así que cada elección recuerda su número y sólo pega si sigue siendo la
 *  última; sin esto dos Enter sobre una fila que copia pegarían dos veces. */
let pasteGen = 0;
/** La generación de la apertura vigente, tal como la manda `prism:mostrada`
 *  (#108). Cada elección recuerda la suya y se la pasa al pegado; el backend sube
 *  esta generación en cada reapertura, así que descartar y reabrir con la copia
 *  en vuelo invalida el pegado de la interacción previa aunque la marca de
 *  descarte se haya limpiado. Es el par del `pasteGen`, pero contra el ciclo de
 *  vida de la ventana y no contra un segundo Enter. */
let openGen = 0;

async function runQuery(text: string) {
	const mine = ++queryNumber;

	if (!text.trim()) {
		results.value = [];
		selected.value = 0;
		return;
	}

	try {
		const rows = await buscar(text);
		// La respuesta de una consulta que ya no es la última se descarta. Sin
		// esto se ve la lista de «fir» después de haber escrito «firefox».
		if (mine !== queryNumber) return;
		results.value = rows;
		selected.value = 0;
	} catch {
		if (mine !== queryNumber) return;
		results.value = [];
	}
}

function onType(text: string) {
	query.value = text;
	// Escribir descarta cualquier confirmación o error que haya quedado, y cierra
	// el panel de acciones: la atención ya está en otra búsqueda, y las acciones
	// eran de la fila de antes.
	cancelConfirm();
	cerrarPanel();

	if (timer) clearTimeout(timer);
	timer = setTimeout(() => runQuery(query.value), DELAY);
}

function move(step: number) {
	const count = results.value.length;
	if (count === 0) return;
	// Da la vuelta: bajar desde la última lleva a la primera. En una lista corta
	// es más rápido que volver arriba a mano.
	selected.value = (selected.value + step + count) % count;
}

/**
 * Completa el campo con la sugerencia de un bang a medias (#90), sin ejecutar
 * nada. La sugerencia es el texto de adentro del buscador web —un bang como
 * «!w »—, sin el prefijo de ruteo con que se llegó. Reemplazar el campo entero
 * por ella lo perdería, y la próxima búsqueda iría a otro proveedor (con el `?`
 * remapeado, a cualquiera); por eso se antepone el prefijo web activo para que
 * el reemplazo siga enrutando a la web.
 */
async function completar(result: Resultado) {
	cancelConfirm();
	query.value = (prefijos.value?.web ?? '') + result.id;
	field.value?.focus();
	await runQuery(query.value);
}

/**
 * Qué hacer con un fallo al ejecutar la fila, y si por eso la ventana tiene que
 * quedar abierta.
 *
 * Un proceso o una acción de sistema que falló se lo dice al usuario y la
 * ventana queda abierta: un «no tenés permiso», un «ya no existe» o un apagado
 * que polkit negó, escondidos sin dejar rastro, parecen que se cumplieron
 * (decisión 2: nunca roto). El backend manda una clave de i18n. Pero sólo si
 * nadie se movió mientras tanto: un rechazo que llega después de que el usuario
 * escribió o eligió otra fila no pisa lo que hay ahora.
 *
 * El resto se esconde igual: dejar la ventana abierta parece que no se apretó
 * nada. Lo que falló va al diario, pero por `origen` y no por `id`: en un emoji,
 * un cálculo o un fragmento el `id` es el texto que se iba a copiar —y un
 * fragmento puede llevar algo privado—, no un dato de diagnóstico.
 */
function manejarFallo(result: Resultado, gen: number, error: unknown): boolean {
	if (result.origen !== 'proceso' && result.origen !== 'sistema') {
		console.error('No se pudo abrir', result.origen, error);
		return false;
	}
	if (gen === actionGen) {
		actionError.value = mensajeDeError(error);
		if (result.origen === 'proceso') confirming.value = null;
	}
	return true;
}

async function choose(index: number) {
	const result = results.value[index];
	if (!result) return;

	// Una acción primaria cierra el panel de acciones secundarias si estaba
	// abierto —un clic en una fila llega acá con el panel abierto—: así no queda
	// un panel (quizá vacío, para un origen sin acciones) tapando el Enter de una
	// confirmación, e invalida de paso un pedido de acciones en vuelo. No toca la
	// confirmación de proceso, que sigue en dos pasos.
	cerrarPanel();

	// Una fila de completar no hace nada: escribe en el campo y deja seguir. Es
	// para cuando lo escrito todavía no alcanza —un bang a medias— y ofrecerle a
	// alguien que siga escribiendo es más útil que no ofrecerle nada.
	if (result.origen === 'completar') {
		await completar(result);
		return;
	}

	// Un proceso no se cierra de una: la primera elección pide confirmación y la
	// segunda —sobre la misma fila— la ejecuta. El issue #82 pide confirmar
	// antes de matar, y además achica la ventana del PID reusado. Elegir otra
	// fila mientras hay una confirmación pendiente la reemplaza, no ejecuta a
	// ciegas lo que estaba marcado.
	if (result.origen === 'proceso' && confirming.value?.id !== result.id) {
		confirming.value = result;
		actionError.value = '';
		// Nueva confirmación: lo que haya en vuelo ya no manda sobre la pantalla.
		actionGen++;
		return;
	}

	// `choose` no se espera desde `onKey`, así que un segundo Enter puede entrar
	// antes de que el primero termine. `killPending` evita mandar dos veces la
	// señal al mismo proceso; `gen` recuerda la interacción de este pedido para
	// no dejar que un rechazo viejo pise una confirmación nueva.
	if (result.origen === 'proceso') {
		if (killPending) return;
		killPending = true;
	}
	// Cada acción de sistema abre su propia generación: dos seguidas, sin
	// escribir en el medio, compartirían el número y el rechazo tardío de la
	// primera podría pisar el error de la segunda. El proceso ya la sube en su
	// confirmación; las demás acciones no la necesitan porque no muestran error.
	if (result.origen === 'sistema') actionGen++;
	const gen = actionGen;
	// Esta elección reclama el pegado: si entra otra antes de que ésta resuelva,
	// aquélla se queda con la última generación y el pegado de ésta se descarta.
	const miPaste = ++pasteGen;
	// Y recuerda la apertura en que ocurre: si la barra se descarta y reabre con
	// la copia en vuelo, la generación vigente sube y el backend no inyecta este
	// pegado en la ventana que quede enfocada tras reabrir (#108).
	const miApertura = openGen;

	let copio = false;
	try {
		copio = await chooseInBackend(result);
	} catch (error) {
		if (manejarFallo(result, gen, error)) return;
	} finally {
		if (result.origen === 'proceso') killPending = false;
	}

	await close();

	// Una fila que copió —un emoji, un cálculo, un fragmento— se pega en la
	// ventana que tenía el foco, recién ahora que la barra ya se escondió y el
	// compositor le devolvió el foco (#84). Va después de `close` a propósito: con
	// la barra visible el pegado caería en el lanzador. Se pide sólo cuando de
	// verdad hubo algo que copiar; si el copiado falló, `copio` quedó en `false` y
	// no se pega nada (no hay qué). Y sólo si esta elección sigue siendo la última:
	// un segundo Enter abrió otra, que se queda con el pegado. El backend decide si
	// hay con qué pegar —el toggle y el ayudante— y si la barra no se descartó en
	// el medio; si no, el texto ya quedó copiado, como siempre.
	if (copio && miPaste === pasteGen) await pegarEnFoco(miApertura);
}

/**
 * Fija o suelta la fila: lo que no estaba fijado se fija, y al revés.
 *
 * El backend persiste el cambio; después se rehace la búsqueda para que la fila
 * suba o baje y la insignia cambie, en vez de adivinar de este lado cómo queda
 * la lista. Sólo se fija lo que tiene sentido fijar —una fila ya fijada siempre
 * se puede soltar—; un cierre de proceso o un cálculo no se tocan.
 */
async function togglePin(index: number) {
	const result = results.value[index];
	if (!result) return;
	if (!result.fijado && !puedeFijarse(result.origen)) return;

	try {
		await (result.fijado ? unpinInBackend(result) : pinInBackend(result));
	} catch (error) {
		// Si no se pudo guardar —sin registro de uso, por ejemplo— se deja la
		// ventana como está: el pin que no persiste es peor que no fijar nada.
		console.error('No se pudo fijar', result.origen, error);
		return;
	}

	await runQuery(query.value);
}

/**
 * Abre el panel de acciones secundarias sobre la fila marcada (#75).
 *
 * Las acciones las resuelve el backend —una por una, según el origen de la fila—,
 * así que se piden recién al abrir y no en cada búsqueda: calcularlas para las
 * cincuenta filas en cada tecla sería armar cincuenta listas para mostrar una. Con
 * una confirmación de cierre pendiente no se abre: esa fila está en medio de otra
 * decisión.
 */
async function abrirAcciones() {
	const result = results.value[selected.value];
	if (!result || confirming.value) return;

	// La generación de este pedido: si mientras se resuelve el usuario escribe,
	// cierra el panel o pide las de otra fila, la respuesta que llegue tarde ya no
	// manda y no reabre el panel, como el `queryNumber` de la búsqueda.
	const gen = ++accionesGen;

	let resueltas: AccionSecundaria[];
	try {
		resueltas = await accionesSecundarias(result);
	} catch (error) {
		console.error('No se pudieron leer las acciones', result.origen, error);
		resueltas = [];
	}
	if (gen !== accionesGen) return;

	acciones.value = resueltas;
	accionMarcada.value = 0;
	panelAbierto.value = true;
}

/** Mueve la marca dentro del panel, dando la vuelta como en la lista. */
function moverAccion(step: number) {
	const count = acciones.value.length;
	if (count === 0) return;
	accionMarcada.value = (accionMarcada.value + step + count) % count;
}

/**
 * Lleva a cabo la acción marcada y esconde la ventana.
 *
 * Como la acción primaria de una copia o una apertura: lo que falla va al diario
 * —por la operación, no por el dato, que puede ser una ruta privada— y la ventana
 * se esconde igual, porque dejarla abierta parecería que no se apretó nada.
 */
async function elegirAccion(index: number) {
	const accion = acciones.value[index];
	if (!accion) return;

	try {
		await ejecutarSecundaria(accion);
	} catch (error) {
		console.error('No se pudo ejecutar la acción', accion.operacion, error);
	}
	await close();
}

/** Cierra el panel y vuelve a la lista, sin tocar la búsqueda. */
function cerrarPanel() {
	panelAbierto.value = false;
	acciones.value = [];
	accionMarcada.value = 0;
	// Un pedido de acciones en vuelo ya no debe reabrir el panel.
	accionesGen++;
}

/**
 * El panel es de la fila que estaba marcada al abrirlo. Si la marca o la lista
 * cambian —un hover emite `point`, o un cambio de catálogo rehace la búsqueda y
 * reinicia `selected`—, sus acciones dejan de corresponder a lo marcado.
 *
 * Se sube la generación aunque el panel todavía no esté abierto: un pedido de
 * acciones en vuelo, hecho sobre la fila vieja, no debe abrir el panel al volver
 * —la comprobación de `abrirAcciones` lo descarta—. Si el panel ya estaba
 * abierto, además se cierra. Abrir el panel no toca `selected` ni `results`, así
 * que esto no se dispara solo; moverse dentro del panel cambia `accionMarcada`,
 * no `selected`, así que tampoco.
 */
watch([selected, results], () => {
	accionesGen++;
	if (panelAbierto.value) cerrarPanel();
});

/** Saca el mensaje de un rechazo de `invoke`: Tauri rechaza con la cadena que
 *  devolvió Rust, pero una prueba puede lanzar un `Error`. */
function mensajeDeError(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

/** Olvida la confirmación pendiente y el error mostrado. */
function cancelConfirm() {
	confirming.value = null;
	actionError.value = '';
	// Cambió la interacción: un pedido en vuelo ya no debe pisar la pantalla.
	actionGen++;
}

/** Deja la ventana como recién abierta, sin tocarla. */
function reset() {
	query.value = '';
	results.value = [];
	selected.value = 0;
	cancelConfirm();
	cerrarPanel();
	// La consulta que estuviera en vuelo ya no interesa: si contestara después
	// de reabrir, aparecerían los resultados de la búsqueda anterior sobre un
	// campo vacío.
	queryNumber++;
}

async function close() {
	reset();
	await esconder();
}

/** Una combinación con modificador (Ctrl o Cmd) y una letra, mirando la tecla sin
 *  distinguir mayúsculas: una `k` sola se escribe en el campo, Ctrl+K no. */
function esAtajo(event: KeyboardEvent, letra: string): boolean {
	return (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === letra;
}

/** Abre o cierra el panel de acciones de la fila marcada (#75). */
function alternarPanel() {
	if (panelAbierto.value) {
		cerrarPanel();
	} else {
		// `onKey` es sincrónico: la promesa se suelta a propósito, como el
		// `togglePin`; `abrirAcciones` atrapa lo suyo.
		abrirAcciones().catch(() => {});
	}
}

/**
 * Las teclas con el panel de acciones abierto: las flechas recorren las acciones,
 * Enter ejecuta la marcada, Escape cierra el panel sin esconder la ventana.
 * Escribir sigue llegando al campo (no pasa por acá).
 */
function manejarTeclaDelPanel(event: KeyboardEvent) {
	switch (event.key) {
		case 'ArrowDown':
			event.preventDefault();
			moverAccion(1);
			break;
		case 'ArrowUp':
			event.preventDefault();
			moverAccion(-1);
			break;
		case 'Enter':
			event.preventDefault();
			// Un Enter sostenido repite el evento: se ignora la repetición, como
			// en la lista.
			if (event.repeat) break;
			// `onKey` es sincrónico, así que la promesa se suelta a propósito:
			// `elegirAccion` ya atrapa lo suyo.
			elegirAccion(accionMarcada.value).catch(() => {});
			break;
		case 'Escape':
			event.preventDefault();
			cerrarPanel();
			break;
	}
}

/** Las teclas con el panel cerrado: navegar la lista, elegir y esconder. */
function manejarTeclaDeLaLista(event: KeyboardEvent) {
	switch (event.key) {
		case 'ArrowDown':
			event.preventDefault();
			move(1);
			break;
		case 'ArrowUp':
			event.preventDefault();
			move(-1);
			break;
		case 'Enter':
			event.preventDefault();
			// Un Enter mantenido apretado repite el evento: se ignora la
			// repetición. Si no, al confirmar un proceso la misma tecla sostenida
			// lo cerraría sin un segundo apretón aparte, que es justo lo que la
			// confirmación tiene que exigir. Las flechas sí repiten, para navegar.
			if (event.repeat) break;
			choose(selected.value);
			break;
		case 'Escape':
			event.preventDefault();
			// Con una confirmación pendiente, Escape la cancela y deja la ventana
			// abierta: es la salida de «no, no lo cierres». Sin nada pendiente,
			// esconde como siempre.
			if (confirming.value) {
				cancelConfirm();
			} else {
				close();
			}
			break;
	}
}

function onKey(event: KeyboardEvent) {
	// Ctrl+K (o Cmd+K) abre o cierra el panel de acciones secundarias (#75). Va
	// primero —y vale esté el panel abierto o no— porque también es su cierre.
	if (esAtajo(event, 'k')) {
		event.preventDefault();
		alternarPanel();
		return;
	}

	// Con el panel abierto, las teclas lo manejan a él y no a la lista.
	if (panelAbierto.value) {
		manejarTeclaDelPanel(event);
		return;
	}

	// Ctrl+P (o Cmd+P) fija o suelta la fila marcada. `onKey` es sincrónico: la
	// promesa se suelta a propósito, `togglePin` atrapa y registra lo suyo.
	if (esAtajo(event, 'p')) {
		event.preventDefault();
		togglePin(selected.value).catch(() => {});
		return;
	}

	manejarTeclaDeLaLista(event);
}

onMounted(async () => {
	await nextTick();
	field.value?.focus();

	// El manejador de las apariciones va primero, antes de cualquier otro await: si
	// la ventana se mostró al arrancar —el atajo levantó el proceso—, el evento de
	// esa apertura pudo salir ya, y cuanto antes esté el oyente menos se pierde. El
	// foco hay que ponerlo de nuevo en cada aparición: la superficie estuvo
	// escondida y el campo lo perdió. El dato del evento es la generación de esta
	// apertura (#108): se recuerda para atar a ella el pegado que se pida, de modo
	// que un pegado de una apertura anterior no caiga tras reabrir.
	stopShownListener = await listen<number>('prism:mostrada', async (evento) => {
		openGen = evento.payload;
		reset();
		await nextTick();
		field.value?.focus();
	});

	// Y se sincroniza la generación con el backend: si la ventana se mostró al
	// arrancar, el evento de esa primera apertura salió antes de que este oyente
	// existiera, y sin esto la interfaz se quedaría en 0 y el primer pegado no
	// caería (#108). `max` no pisa una generación más nueva que un evento haya
	// traído mientras este pedido estaba en vuelo.
	try {
		// El valor del backend va a una constante antes del `max`: si se leyera
		// `openGen` como operando de `max` se evaluaría ANTES de resolver el await,
		// y un `prism:mostrada` llegado mientras tanto quedaría pisado.
		const delBackend = await generacionApertura();
		openGen = Math.max(openGen, delBackend);
	} catch (error) {
		console.error('No se pudo sincronizar la generación de apertura', error);
	}

	// Una vez: los prefijos no cambian mientras la sesión vive (un cambio desde
	// Ajustes vale en la siguiente, como las secciones). Si el pedido falla, la
	// ayuda queda con la plantilla cruda y el reemplazo web sin prefijo —peor que
	// con ellos, pero la ventana abre igual—.
	try {
		prefijos.value = await leerPrefijos();
	} catch (error) {
		console.error('No se pudieron leer los prefijos', error);
	}

	stopCatalogListener = await listen('catalogo-cambiado', () => runQuery(query.value));
});

onBeforeUnmount(() => {
	if (timer) clearTimeout(timer);
	stopCatalogListener?.();
	stopShownListener?.();
});
</script>

<template>
  <div class="flex h-screen w-screen items-start justify-center p-6">
    <!-- La superficie del escritorio: `ui-shell`, el fondo de la ventana al
         85 % y sin `backdrop-blur`, con el canto de afuera que se elige en
         Configuración (`window-border`) y la sombra de Once UI.
         El desenfoque de lo de atrás lo pone Wayfire, y sólo se ve si la
         superficie deja pasar algo: en `ui-float`, opaca, lo tapaba
         (vue-libvasak `docs/once-ui.md` §13). -->
    <div
      class="flex max-h-[70vh] w-full max-w-[640px] flex-col overflow-hidden rounded-corner-window window-border bg-ui-shell shadow-surface-l">
      <!-- `py-1.5` con el campo de 40 da los mismos 52 px de alto que tenía la
           cabecera con `py-3` y el texto grande a mano: cambia el campo, no el
           formato del panel. -->
      <!-- `spellcheck` se hereda: va en la cabecera porque el campo de la
           librería no lo declara, y subrayar en rojo «firefox» no ayuda. -->
      <div class="flex items-center gap-3 border-b border-ui-line-weak px-2 py-1.5" spellcheck="false">
        <SearchField
          ref="field"
          class="w-full"
          size="lg"
          bare
          :clearable="false"
          :model-value="query"
          :placeholder="t('lanzador.escribi')"
          :label="t('lanzador.escribi')"
          :listbox-id="listboxId"
          :active-option-id="activeOptionId"
          :expanded="results.length > 0 || panelAbierto"
          @update:model-value="onType"
          @keydown="onKey" />
      </div>

      <ResultList
        v-if="results.length > 0"
        :results="results"
        :selected="selected"
        @choose="choose"
        @point="(index: number) => (selected = index)"
        @toggle-pin="togglePin" />

      <p v-else-if="query.trim()" class="px-4 py-6 text-center text-sm text-tx-muted">
        {{ t('lanzador.nada') }}
      </p>

      <!-- Con el campo vacío el panel no mostraba nada, y era el único momento
           en que hay lugar para decir que los prefijos existen. Una sintaxis
           que no se ve es una sintaxis que no se usa: es lo que le pasó a la
           búsqueda vieja, que no tenía ni atajo. -->
      <p v-else class="px-4 py-4 text-center text-xs text-tx-muted">
        {{ ayudaPrefijos }}
      </p>

      <!-- El panel de acciones secundarias de la fila marcada (#75), que abre
           Ctrl+K. Flota abajo de la lista con la forma de Once UI y el color del
           esquema (decisión 8); la navegación con teclado la enruta la vista. -->
      <ActionPanel
        v-if="panelAbierto"
        :actions="acciones"
        :selected="accionMarcada"
        @choose="elegirAccion"
        @point="(index: number) => (accionMarcada = index)" />

      <!-- Cerrar un proceso no pasa de un Enter: este cartel dice qué se va a
           cerrar y cómo seguir o echarse atrás. El color es el `warning` del
           esquema del sistema, no uno literal (decisión 8). -->
      <p
        v-if="confirming"
        class="border-t border-ui-line-weak px-4 py-2.5 text-center text-sm text-status-warning"
        role="alert">
        {{ confirmMessage }}
      </p>

      <!-- Un cierre que falló se dice, no se esconde en silencio (decisión 2:
           nunca roto). `actionError` es una clave de i18n que manda el backend. -->
      <p
        v-else-if="actionError"
        class="border-t border-ui-line-weak px-4 py-2.5 text-center text-sm text-status-error"
        role="alert">
        {{ t(actionError) }}
      </p>

      <!-- El atajo del panel de acciones, para que Ctrl+K no sea una tecla
           escondida —una sintaxis que no se ve no se usa, lo mismo que la ayuda
           de prefijos resuelve arriba (#75)—. Sólo con resultados y con nada más
           compitiendo abajo: una confirmación, un error o el panel ya abierto
           ocupan ese lugar. -->
      <p
        v-if="results.length > 0 && !panelAbierto && !confirming && !actionError"
        class="border-t border-ui-line-weak px-4 py-1.5 text-center text-xs text-tx-muted">
        {{ t('lanzador.accionesAtajo') }}
      </p>
    </div>
  </div>
</template>
