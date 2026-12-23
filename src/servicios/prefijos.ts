import { invoke } from '@tauri-apps/api/core';
import { interpolar } from '@/tools/interpolar';

/**
 * Los prefijos activos del lanzador, como los manda el backend (#85, #90).
 *
 * Las claves son las de `vasak.conf`, en inglés: las mismas con que la
 * configuración nombra cada prefijo. Quien usa el sistema los pudo cambiar, así
 * que la ventana no los da por sabidos —ni para la ayuda ni para el ruteo— y los
 * pide. El backend es la única fuente: acá no se valida ni se decide nada.
 */
export interface Prefijos {
	shell: string;
	web: string;
	emoji: string;
	apps: string;
	files: string;
	windows: string;
	kill: string;
	snippets: string;
}

/** Pide al backend los prefijos activos. */
export function prefijos(): Promise<Prefijos> {
	return invoke<Prefijos>('prefijos');
}

/**
 * Arma la ayuda de la ventana vacía con los prefijos activos.
 *
 * La plantilla vive en el catálogo de idioma —así la palabra que acompaña a cada
 * prefijo se traduce— con un marcador por prefijo; acá se rellenan con los que
 * de verdad están puestos. **El orden importa**: tiene que ser el de los
 * marcadores del catálogo, archivos · ventanas · aplicaciones · comando · web ·
 * emoji · procesos · fragmentos. Un orden cambiado nombraría cada prefijo con la
 * palabra de otro.
 */
export function textoDeAyuda(plantilla: string, p: Prefijos): string {
	return interpolar(
		plantilla,
		p.files,
		p.windows,
		p.apps,
		p.shell,
		p.web,
		p.emoji,
		p.kill,
		p.snippets
	);
}
