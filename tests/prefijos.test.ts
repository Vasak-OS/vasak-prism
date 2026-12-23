import { describe, expect, test } from 'bun:test';
import { type Prefijos, textoDeAyuda } from '@/servicios/prefijos';

const PLANTILLA =
	'{0}f {1}w {2}a {3}cmd {4}web {5}emo {6}kill {7}snip';

const DE_FABRICA: Prefijos = {
	shell: '>',
	web: '?',
	emoji: ':',
	apps: 'a',
	files: 'f',
	windows: 'w',
	kill: '!',
	snippets: ';',
};

describe('textoDeAyuda', () => {
	test('pone cada prefijo en su lugar, en el orden del catálogo', () => {
		const juego: Prefijos = {
			files: '1',
			windows: '2',
			apps: '3',
			shell: '4',
			web: '5',
			emoji: '6',
			kill: '7',
			snippets: '8',
		};

		expect(textoDeAyuda(PLANTILLA, juego)).toBe('1f 2w 3a 4cmd 5web 6emo 7kill 8snip');
	});

	test('un web remapeado aparece en su lugar y no el `?` de fábrica', () => {
		const ayuda = textoDeAyuda(PLANTILLA, { ...DE_FABRICA, web: '/' });

		expect(ayuda).toContain('/web');
		expect(ayuda).not.toContain('?');
	});

	test('con los de fábrica nombra los prefijos de siempre', () => {
		expect(textoDeAyuda(PLANTILLA, DE_FABRICA)).toBe(
			'ff ww aa >cmd ?web :emo !kill ;snip'
		);
	});
});
