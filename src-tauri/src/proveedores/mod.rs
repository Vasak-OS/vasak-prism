//! Lo que contesta además de las aplicaciones.
//!
//! # Cómo se reparte la consulta
//!
//! Un **prefijo manda**: si lo escrito arranca con `>`, `?` o `:`, contesta ese
//! proveedor y nadie más. Es una elección explícita de quien escribe, y mezclar
//! aplicaciones ahí abajo sería ruido — además de que `:` y `>` aparecen
//! adentro de texto normal todo el tiempo, y sin la regla del prefijo habría
//! que adivinar.
//!
//! Sin prefijo contestan los tres que se pueden decidir mirando lo escrito: la
//! cuenta, las aplicaciones y los recientes. La cuenta no dispara si lo escrito
//! no es una, y los recientes sólo si el nombre coincide.
//!
//! # Y los prefijos de palabra
//!
//! Los de arriba son de un carácter y existen porque sin ellos su proveedor no
//! se podría disparar nunca. Los otros tres —aplicaciones, archivos, ventanas—
//! aparecen sin prefijo, que es lo que uno quiere casi siempre. Lo que faltaba
//! era el otro caso: **acotar**. «notas» trae la aplicación Notas y tapa el
//! archivo `notas.md`; «terminal» trae la terminal y tapa la ventana de
//! terminal que ya está abierta.
//!
//! Para eso va una letra y un espacio: `f ` archivos, `w ` ventanas, `a `
//! aplicaciones. **Acota, no prioriza**: mostrar el resto abajo devuelve
//! exactamente el problema que se quiso resolver.
//!
//! Y como una letra y un espacio es algo que se escribe sin querer —«a casa»,
//! un archivo llamado «w 3»—, **doblar la letra escapa**: `ww 3` busca el texto
//! «w 3» en todos lados. Es la única salida que no necesita una segunda
//! gramática: no hay comillas, ni un carácter nuevo, ni una tecla que aprender
//! aparte de la que ya se aprendió.
//!
//! # El rasgo `Proveedor`
//!
//! Durante mucho tiempo no hubo uno: cada proveedor recibe algo distinto —las
//! aplicaciones necesitan el catálogo y los pesos de uso, los recientes su
//! lista, el resto nada— y devolver cada cosa por la misma puerta obligaba a pasarles
//! a todos lo que necesita el que más necesita. La condición de salida estaba
//! escrita: tendría sentido «cuando entren los archivos (#7), que tardan y van a
//! necesitar contestar por partes». Entraron, así que el rasgo vive ahora en
//! `contrato`: `Proveedor`, con un `Contexto` del que cada uno toma lo suyo, y
//! dos fases —`reclamar` (prefijo exclusivo) y `aportar` (lista combinada)— que
//! son el reparto de `comandos::buscar`, nombrado. Las funciones puras de abajo
//! —`repartir`, `por_prefijo`— siguen siendo la implementación; el rasgo sólo
//! las ordena.

pub mod acciones;
pub mod archivos;
pub mod calculo;
pub mod configuracion;
pub mod contrato;
pub mod desarrollo;
pub mod emoji;
pub mod expresion;
pub mod horarios;
pub mod moneda;
pub mod prefijos;
pub mod procesos;
pub mod recientes;
pub mod shell;
pub mod sistema;
pub mod snippets;
pub mod unidades;
pub mod ventanas;
pub mod web;

use crate::catalogo::aplicacion::Resultado;
use prefijos::Prefijos;

/// El piso de los resultados con prefijo.
///
/// Arriba de cualquier puntaje de texto —que llega hasta 100— porque cuando hay
/// prefijo no compiten con nada: es lo único que se muestra, y el número sólo
/// ordena entre ellos.
const PISO: f64 = 1000.0;

pub fn puntaje_de_prefijo(base: f64) -> f64 {
    PISO + base
}

/// A cuál de los tres sin prefijo acota una letra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acotado {
    Aplicaciones,
    Archivos,
    Ventanas,
}

/// Cómo hay que repartir lo escrito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reparto<'a> {
    /// A un solo proveedor, con lo que queda después de la letra.
    Uno(Acotado, &'a str),
    /// A todos, con la consulta **ya desdoblada** si venía escapada.
    Todos(&'a str),
}

/// Reparte lo escrito entre un proveedor y todos.
///
/// La letra sola no alcanza: hace falta el espacio. Sin esa regla, escribir
/// «firefox» empezaría acotando a archivos en la primera tecla y la lista
/// saltaría de un proveedor a otro mientras se escribe.
///
/// Las letras que acotan salen de `prefijos`, no de una tabla fija: quien usa
/// el sistema las puede cambiar (#85).
pub fn repartir<'a>(prefijos: &Prefijos, consulta: &'a str) -> Reparto<'a> {
    let consulta = consulta.trim_start();
    let acotan = prefijos.acotan();
    let mut caracteres = consulta.chars();

    let Some(letra) = caracteres.next() else {
        return Reparto::Todos(consulta);
    };
    let minuscula = letra.to_ascii_lowercase();

    let Some((_, adonde)) = acotan
        .iter()
        .find(|(cual, _)| cual.to_ascii_lowercase() == minuscula)
    else {
        return Reparto::Todos(consulta);
    };

    let segunda = caracteres.next();

    // `f algo`: acota.
    if segunda == Some(' ') {
        return Reparto::Uno(*adonde, caracteres.as_str());
    }

    // `ff algo`: no acota, y lo que se busca es `f algo`. Se corta un carácter
    // en vez de armar una cadena nueva: la letra que sobra es la primera, así
    // que lo que queda ya es exactamente el texto que se quiso escribir.
    if segunda.map(|una| una.to_ascii_lowercase()) == Some(minuscula)
        && caracteres.next() == Some(' ')
    {
        return Reparto::Todos(&consulta[letra.len_utf8()..]);
    }

    Reparto::Todos(consulta)
}

/// Contesta si lo escrito arranca con un prefijo.
///
/// `None` significa «esto no es mío»: la consulta sigue su camino normal.
///
/// Los prefijos salen de `prefijos` (#85). Se comparan sin distinguir
/// mayúsculas ASCII, igual que las letras que acotan: si alguien pone `shell =
/// g`, tanto `g algo` como `G algo` van a la shell.
///
/// El prefijo de procesos (`procesos`) **no** está acá: su proveedor lee el
/// sistema —recorre `/proc`— y necesita la caché que vive en el estado, así que
/// lo atiende `comandos::buscar` antes de llegar a esta función. Los tres de
/// acá son puros y no tocan nada, que es lo que les permite contestar sin
/// estado — salvo que la web recibe los buscadores por parámetro (#81), leídos
/// del estado como los prefijos, que es lo que le permite seguir siendo pura.
pub fn por_prefijo(
    prefijos: &Prefijos,
    buscadores: &web::Buscadores,
    consulta: &str,
    limite: usize,
) -> Option<Vec<Resultado>> {
    let consulta = consulta.trim_start();
    let mut caracteres = consulta.chars();
    let prefijo = caracteres.next()?.to_ascii_lowercase();
    let resto = caracteres.as_str();

    if prefijo == prefijos.shell.to_ascii_lowercase() {
        Some(shell::buscar(resto))
    } else if prefijo == prefijos.web.to_ascii_lowercase() {
        Some(web::buscar(buscadores, resto))
    } else if prefijo == prefijos.emoji.to_ascii_lowercase() {
        Some(emoji::buscar(resto, limite))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `repartir` con los prefijos de fábrica, para que las pruebas de la
    /// gramática sigan leyéndose sin repetir el juego de prefijos en cada
    /// línea. Las pruebas con prefijos cambiados viven en `prefijos.rs`.
    fn repartir(consulta: &str) -> Reparto<'_> {
        super::repartir(&Prefijos::por_defecto(), consulta)
    }

    #[test]
    fn una_letra_y_un_espacio_acotan() {
        // Los dos casos del issue: «notas» trae la aplicación y tapa el
        // archivo, «terminal» trae la terminal y tapa la ventana abierta.
        assert_eq!(
            repartir("f notas"),
            Reparto::Uno(Acotado::Archivos, "notas")
        );
        assert_eq!(
            repartir("w terminal"),
            Reparto::Uno(Acotado::Ventanas, "terminal")
        );
        assert_eq!(
            repartir("a notas"),
            Reparto::Uno(Acotado::Aplicaciones, "notas")
        );
    }

    #[test]
    fn todas_las_letras_de_la_tabla_acotan() {
        // Recorre la tabla en vez de repetirla: una letra que se agregue queda
        // probada sin tocar esto, que es lo que hace que la tabla valga la pena.
        for (letra, adonde) in Prefijos::por_defecto().acotan() {
            let consulta = format!("{letra} algo");
            assert_eq!(
                repartir(&consulta),
                Reparto::Uno(adonde, "algo"),
                "«{letra} » tendría que acotar"
            );
        }
    }

    #[test]
    fn la_letra_sola_no_acota() {
        // Sin esta regla, escribir «firefox» acotaría a archivos en la primera
        // tecla y la lista saltaría de un proveedor a otro mientras se escribe.
        assert_eq!(repartir("firefox"), Reparto::Todos("firefox"));
        assert_eq!(repartir("f"), Reparto::Todos("f"));
        assert_eq!(repartir("wayland"), Reparto::Todos("wayland"));
    }

    #[test]
    fn doblar_la_letra_escapa() {
        // El caso que el issue dejaba abierto: un archivo que se llama «w 3».
        assert_eq!(repartir("ww 3"), Reparto::Todos("w 3"));
        assert_eq!(repartir("ff notas"), Reparto::Todos("f notas"));
        assert_eq!(repartir("aa casa"), Reparto::Todos("a casa"));
    }

    #[test]
    fn doblar_una_letra_que_no_acota_no_escapa_nada() {
        // «zz algo» es texto, no un escape: si se desdoblara, buscar un archivo
        // llamado «zz» sería imposible y nadie sabría por qué.
        assert_eq!(repartir("zz algo"), Reparto::Todos("zz algo"));
        assert_eq!(repartir("ffmpeg"), Reparto::Todos("ffmpeg"));
    }

    #[test]
    fn una_letra_que_no_esta_en_la_tabla_no_acota() {
        assert_eq!(repartir("x algo"), Reparto::Todos("x algo"));
        assert_eq!(repartir("z algo"), Reparto::Todos("z algo"));
    }

    #[test]
    fn se_acota_con_mayuscula_tambien() {
        // Quien deja el bloqueo de mayúsculas puesto no está pidiendo otra cosa.
        assert_eq!(
            repartir("F notas"),
            Reparto::Uno(Acotado::Archivos, "notas")
        );
        assert_eq!(repartir("FF notas"), Reparto::Todos("F notas"));
    }

    #[test]
    fn los_espacios_de_adelante_no_cambian_nada() {
        assert_eq!(
            repartir("   f notas"),
            Reparto::Uno(Acotado::Archivos, "notas")
        );
        assert_eq!(repartir("  ww 3"), Reparto::Todos("w 3"));
    }

    #[test]
    fn acotar_sin_escribir_nada_acota_igual() {
        // `f ` y nada más no devuelve filas, pero acota: es lo que hace que la
        // interfaz pueda decir en qué modo está antes de que se escriba.
        assert_eq!(repartir("f "), Reparto::Uno(Acotado::Archivos, ""));
    }

    #[test]
    fn la_consulta_vacia_no_rompe() {
        assert_eq!(repartir(""), Reparto::Todos(""));
        assert_eq!(repartir("   "), Reparto::Todos(""));
    }

    #[test]
    fn un_primer_caracter_de_varios_bytes_no_rompe() {
        // `repartir` corta la cadena por bytes para desdoblar. Con un carácter
        // multibyte adelante, cortar en 1 sería un pánico por índice que no cae
        // en un límite de carácter.
        assert_eq!(repartir("ñ algo"), Reparto::Todos("ñ algo"));
        assert_eq!(repartir("日 本"), Reparto::Todos("日 本"));
        assert_eq!(repartir("é"), Reparto::Todos("é"));
    }

    #[test]
    fn los_prefijos_de_un_caracter_no_los_toca() {
        // `> f algo` es un comando que empieza con «f». El reparto por letra
        // corre después del de un carácter, y acá se fija que no se adelante.
        assert_eq!(repartir("> f algo"), Reparto::Todos("> f algo"));
        assert_eq!(repartir("? f algo"), Reparto::Todos("? f algo"));
    }
}

/// El reparto con prefijos cambiados (#85).
///
/// Si `repartir` o `por_prefijo` siguieran leyendo los caracteres de antes e
/// ignoraran el parámetro, todas estas fallan: es lo que atrapan.
#[cfg(test)]
mod con_prefijos_cambiados {
    use super::*;
    use crate::catalogo::aplicacion::Origen;

    /// `por_prefijo` con los buscadores de fábrica, para que estas pruebas de la
    /// gramática de prefijos no repitan el juego de buscadores en cada línea. Las
    /// pruebas con buscadores configurados viven en `web.rs`.
    fn por_prefijo(prefijos: &Prefijos, consulta: &str, limite: usize) -> Option<Vec<Resultado>> {
        super::por_prefijo(prefijos, &web::Buscadores::por_defecto(), consulta, limite)
    }

    fn con_shell(c: char) -> Prefijos {
        Prefijos {
            shell: c,
            ..Prefijos::por_defecto()
        }
    }

    #[test]
    fn la_shell_responde_al_prefijo_nuevo() {
        let filas = por_prefijo(&con_shell('/'), "/ls -la", 10).expect("«/» es de la shell");
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "ls -la");
        assert_eq!(filas[0].origen, Origen::Comando);
    }

    #[test]
    fn con_los_de_fabrica_la_barra_no_es_de_la_shell() {
        assert!(por_prefijo(&Prefijos::por_defecto(), "/algo", 10).is_none());
    }

    #[test]
    fn al_cambiar_la_shell_el_viejo_prefijo_deja_de_despachar() {
        assert!(por_prefijo(&con_shell('/'), "> ls", 10).is_none());
        assert!(por_prefijo(&Prefijos::por_defecto(), "> ls", 10).is_some());
    }

    #[test]
    fn el_prefijo_de_la_shell_no_distingue_mayusculas() {
        let p = con_shell('g');
        for consulta in ["g algo", "G algo"] {
            let filas = por_prefijo(&p, consulta, 10).expect("tendría que ser de la shell");
            assert_eq!(filas[0].origen, Origen::Comando, "{consulta}");
        }
    }

    #[test]
    fn la_web_y_el_emoji_tambien_se_cambian() {
        let p = Prefijos {
            web: '!',
            emoji: ';',
            ..Prefijos::por_defecto()
        };
        assert!(por_prefijo(&p, "!rust", 10).is_some());
        assert!(por_prefijo(&p, ";gato", 10).is_some());
        assert!(por_prefijo(&p, "?rust", 10).is_none());
        assert!(por_prefijo(&p, ":gato", 10).is_none());
    }

    #[test]
    fn sin_consulta_no_hay_prefijo() {
        assert!(por_prefijo(&Prefijos::por_defecto(), "", 10).is_none());
        assert!(por_prefijo(&Prefijos::por_defecto(), "  ", 10).is_none());
    }

    #[test]
    fn repartir_acota_con_la_letra_nueva() {
        let p = Prefijos {
            archivos: 'x',
            ..Prefijos::por_defecto()
        };
        assert_eq!(
            repartir(&p, "x algo"),
            Reparto::Uno(Acotado::Archivos, "algo")
        );
        assert_eq!(
            repartir(&p, "X algo"),
            Reparto::Uno(Acotado::Archivos, "algo")
        );
    }

    #[test]
    fn repartir_con_la_letra_vieja_ya_no_acota() {
        let p = Prefijos {
            archivos: 'x',
            ..Prefijos::por_defecto()
        };
        assert_eq!(repartir(&p, "f algo"), Reparto::Todos("f algo"));
    }

    #[test]
    fn doblar_la_letra_nueva_escapa() {
        let p = Prefijos {
            ventanas: 'k',
            ..Prefijos::por_defecto()
        };
        assert_eq!(repartir(&p, "kk 3"), Reparto::Todos("k 3"));
    }
}

/// Que la ayuda de la ventana tenga un marcador por cada prefijo (#90).
///
/// La ayuda ya no lleva las letras escritas: es una plantilla con `{0}`..`{7}`
/// que la ventana rellena con los prefijos **activos**. El riesgo cambió de
/// lugar: ahora es agregar un prefijo y olvidarse de su casilla en la
/// plantilla —el prefijo anda igual, pero nadie lo descubre— o dejar los dos
/// idiomas con juegos de marcadores distintos.
#[cfg(test)]
mod ayuda {
    use super::*;

    fn catalogo(idioma: &str) -> String {
        let ruta = format!("locales/{idioma}.yml");
        std::fs::read_to_string(&ruta).unwrap_or_else(|_| panic!("falta {ruta}"))
    }

    fn linea_de_la_ayuda(idioma: &str) -> String {
        catalogo(idioma)
            .lines()
            .find(|linea| linea.trim_start().starts_with("prefijos:"))
            .unwrap_or_else(|| panic!("falta `lanzador.prefijos` en {idioma}.yml"))
            .to_string()
    }

    /// Cuántos prefijos hay: un marcador por cada uno.
    fn cantidad_de_prefijos() -> usize {
        Prefijos::por_defecto().de_un_caracter().len() + Prefijos::por_defecto().acotan().len()
    }

    #[test]
    fn la_ayuda_tiene_un_marcador_por_cada_prefijo() {
        for idioma in ["es", "en"] {
            let ayuda = linea_de_la_ayuda(idioma);

            for n in 0..cantidad_de_prefijos() {
                let marcador = format!("{{{n}}}");
                assert_eq!(
                    ayuda.matches(&marcador).count(),
                    1,
                    "{idioma}.yml debe tener exactamente un {marcador}: {ayuda}"
                );
            }
        }
    }

    #[test]
    fn la_ayuda_no_lleva_marcadores_de_mas() {
        for idioma in ["es", "en"] {
            let ayuda = linea_de_la_ayuda(idioma);
            let sobrante = format!("{{{}}}", cantidad_de_prefijos());

            assert!(
                !ayuda.contains(&sobrante),
                "{idioma}.yml tiene {sobrante}, que no corresponde a ningún prefijo"
            );
        }
    }

    #[test]
    fn los_dos_idiomas_tienen_los_mismos_marcadores() {
        let marcadores = |idioma: &str| {
            let ayuda = linea_de_la_ayuda(idioma);
            (0..10)
                .map(|n| ayuda.contains(&format!("{{{n}}}")))
                .collect::<Vec<_>>()
        };

        assert_eq!(marcadores("es"), marcadores("en"));
    }
}
