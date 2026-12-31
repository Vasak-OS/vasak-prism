import { invoke } from '@tauri-apps/api/core';

/**
 * De dónde salió una fila.
 *
 * Decide qué pasa al apretar Enter. Lo manda el backend en vez de dejar que la
 * interfaz lo adivine mirando la forma del resultado, que es como se termina
 * con dos lugares que tienen que estar de acuerdo.
 */
export type Origen =
	| 'aplicacion'
	| 'calculo'
	| 'comando'
	| 'web'
	| 'emoji'
	| 'reciente'
	| 'configuracion'
	| 'ventana'
	| 'archivo'
	/** Una acción de sistema curada —energía o sesión—, que se lleva a cabo al elegirla. */
	| 'sistema'
	/** Un proceso del sistema, que se cierra al elegirlo. */
	| 'proceso'
	/** Un fragmento de texto ya expandido, que se copia al elegirlo. */
	| 'snippet'
	/** No hace nada: completa el campo. Un bang a medias, por ejemplo. */
	| 'completar';

/** Una fila de la lista de resultados, tal cual la manda el backend. */
export interface Resultado {
	/** La aplicación, o el texto a copiar cuando la fila es una cuenta. */
	id: string;
	/** La acción de la entrada, si la fila es una acción y no la aplicación. */
	accion: string | null;
	titulo: string;
	subtitulo: string | null;
	/** El **nombre** del icono en el tema, nunca una ruta. */
	icono: string | null;
	/** Lo que va en el `{0}` del subtítulo traducido. */
	subtituloDato: string | null;
	puntaje: number;
	origen: Origen;
	/**
	 * Si quien usa el sistema fijó esta fila para que aparezca primero. Lo manda
	 * el backend en cada fila; opcional acá para que una prueba pueda armar una
	 * fila sin decirlo —no fijada— sin que deje de tipar.
	 */
	fijado?: boolean;
}

export function buscar(consulta: string, limite?: number): Promise<Resultado[]> {
	return invoke<Resultado[]>('buscar', { consulta, limite });
}

/**
 * Qué primitiva lleva a cabo una acción secundaria.
 *
 * El backend ya resolvió el dato, así que la ventana sólo despacha al mismo
 * comando que usaría la acción primaria: copiar un texto o abrir una ruta.
 */
export type Operacion = 'copiar' | 'abrir';

/**
 * Una acción secundaria de una fila (#75): lo que se puede hacer con un resultado
 * además de su acción primaria. La resuelve el backend —una por una, según el
 * origen— y la ventana la pinta en el panel de Ctrl+K y la despacha.
 */
export interface AccionSecundaria {
	/** Identificador estable, para la clave de la lista y las pruebas. */
	id: string;
	/** La **clave** de i18n de la etiqueta: el backend no sabe el idioma. */
	etiqueta: string;
	/** El nombre del icono en el tema, nunca una ruta. */
	icono: string;
	operacion: Operacion;
	/** El dato ya resuelto que recibe la operación. */
	dato: string;
}

/**
 * Las acciones secundarias de una fila, para el panel de Ctrl+K.
 *
 * Se piden sobre la fila marcada y no con cada búsqueda: la fila ya vive acá, así
 * que se manda entera y vuelve resuelta. Una fila sin acciones devuelve la lista
 * vacía y la ventana no abre el panel.
 */
export function accionesSecundarias(resultado: Resultado): Promise<AccionSecundaria[]> {
	return invoke<AccionSecundaria[]>('acciones_secundarias', { resultado });
}

/**
 * Lleva a cabo una acción secundaria.
 *
 * El `switch` está acá, al lado de `elegir`, porque es lo que sabe de la forma de
 * una acción; la vista sólo sabe que se eligió una. El dato ya viene resuelto del
 * backend: la ventana no arma rutas ni nombres.
 */
export function ejecutarSecundaria(accion: AccionSecundaria): Promise<void> {
	switch (accion.operacion) {
		case 'copiar':
			return invoke<void>('copiar', { texto: accion.dato });
		case 'abrir':
			return invoke<void>('abrir', { destino: accion.dato });
	}
}

/**
 * Fija una fila para que aparezca primero cuando coincide, o la suelta.
 *
 * Es estado de uso por ítem —como la frecuencia—, no una opción de
 * configuración: por eso vive en el registro del propio lanzador y no en
 * Ajustes. Se manda `id` y `accion`, que es lo que identifica una fila; el
 * backend arma con eso la misma clave con la que ordena y aprende del uso.
 */
export function fijar(resultado: Resultado): Promise<void> {
	return invoke<void>('fijar', { id: resultado.id, accion: resultado.accion });
}

export function soltar(resultado: Resultado): Promise<void> {
	return invoke<void>('soltar', { id: resultado.id, accion: resultado.accion });
}

/**
 * Qué orígenes tiene sentido fijar: apps —y sus acciones—, archivos y recientes.
 *
 * Lo demás —una cuenta, un emoji, un proceso, un comando— es la respuesta a lo
 * que se escribió en el momento, no algo a lo que se vuelve. La fuente única de
 * esta regla vive acá para que la fila y la ventana no decidan cada una por su
 * lado cuál ofrece fijar y cuál intenta hacerlo.
 */
export function puedeFijarse(origen: Origen): boolean {
	return origen === 'aplicacion' || origen === 'archivo' || origen === 'reciente';
}

/**
 * Hace lo que corresponda con la fila elegida.
 *
 * Decidir qué hacer —copiar, abrir, lanzar, cerrar un proceso— es del backend:
 * se le manda la fila entera y él la despacha por su `origen`
 * (`proveedores::contrato::ejecutor_de`), igual que `acciones_secundarias`. La
 * ventana ya no arma rutas ni elige comando: antes había un `switch` acá que
 * repartía por forma, y eso vive ahora en Rust —el único lugar que sabe de la
 * forma de un resultado—. `completar` no llega hasta acá: no hace nada en el
 * backend, lo resuelve la vista escribiendo en el campo.
 *
 * Devuelve si la fila **copió** al portapapeles (un emoji, un cálculo, un
 * fragmento): es lo único que se puede pegar en la ventana enfocada, y la decide
 * el backend —el único que sabe la forma de cada fila—, no la ventana. Con eso
 * la vista sabe si, tras esconder la barra, pedir el pegado (#84).
 */
export function elegir(resultado: Resultado): Promise<boolean> {
	return invoke<boolean>('ejecutar_fila', { resultado });
}

/**
 * Esconde la ventana.
 *
 * Pasa por el backend y no por `getCurrentWindow().hide()`: lo que se ve no es
 * la ventana de Tauri sino la superficie de capa a la que se mudó el WebView, y
 * el armazón de Tauri está escondido y vacío desde que arrancó. Esconderlo a él
 * no hace nada visible.
 */
export function esconder(): Promise<void> {
	return invoke<void>('esconder');
}

/**
 * Pega el último resultado copiado en la ventana que tenía el foco (#84).
 *
 * Se pide **después** de esconder la barra: recién ahí el compositor le devolvió
 * el foco a la ventana de antes, y el pegado —un Ctrl+V sintético sobre el texto
 * que `ejecutar_fila` ya dejó en el portapapeles— cae donde tiene que caer. El
 * backend decide si hay con qué: si el pegado está apagado o no hay un ayudante
 * (`wtype`/`ydotool`) instalado, no hace nada y el texto queda igual copiado,
 * que es el comportamiento de siempre. Por eso no devuelve nada ni se espera un
 * resultado: es un extra sobre el copiar, nunca lo reemplaza.
 *
 * Lleva la `generacion` de la apertura en que se eligió la fila (la que trajo el
 * evento `prism:mostrada`): el backend sólo inyecta si sigue siendo la vigente,
 * así que descartar y reabrir con la copia en vuelo invalida el pegado de la
 * interacción previa (#108).
 */
export function pegarEnFoco(generacion: number): Promise<void> {
	return invoke<void>('pegar_en_foco', { generacion });
}

/**
 * La generación de la apertura vigente (#108).
 *
 * Se consulta una vez al montar, después de registrar el manejador de
 * `prism:mostrada`: si la ventana se mostró al arrancar, el evento de esa primera
 * apertura salió antes de que hubiera quién lo escuchara, y sin esto la interfaz
 * se quedaría en la generación 0 y el primer pegado no caería. Con esto arranca
 * sincronizada con el backend.
 */
export function generacionApertura(): Promise<number> {
	return invoke<number>('generacion_apertura');
}
