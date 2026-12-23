//! Buscar un emoji o un símbolo por su nombre y copiarlo.
//!
//! Con `:` adelante, como se escriben en media internet. Es de las cosas que
//! más se agradecen de un lanzador: el selector del escritorio no existe, y la
//! alternativa es buscarlo en el navegador y copiarlo de ahí.
//!
//! # De dónde salen los datos
//!
//! El set completo —todos los emoji, más símbolos y caracteres Alt-code— vive
//! **vendored** en `datos/emojis.tsv`, que `scripts/genera-emojis.mjs` arma a
//! partir de la base de datos de emojibase en español e inglés y lo incrusta
//! acá con `include_str!`. El lanzador nunca descarga nada al correr: lee lo
//! que ya viajó en el binario. El CI vuelve a correr el generador y falla si el
//! archivo quedó desincronizado, así que no se edita a mano: se regenera.
//!
//! Los nombres oficiales de Unicode están sólo en inglés —«smiling face with
//! smiling eyes»— y nadie escribe eso: cada entrada trae su etiqueta en
//! español, la inglesa y las palabras clave de las dos lenguas, que es lo que
//! se usa para buscar.

use std::sync::OnceLock;

use crate::catalogo::aplicacion::{Origen, Resultado};

use super::puntaje_de_prefijo;

/// Un emoji (o símbolo) y con qué palabras se lo encuentra.
struct Emoji {
    /// El carácter, que es lo que se copia.
    caracter: String,
    /// Cómo se llama. El primero es el que se muestra; el resto son sinónimos.
    nombres: Vec<String>,
}

/// Los datos vendored, generados por `scripts/genera-emojis.mjs`.
const DATOS: &str = include_str!("../../datos/emojis.tsv");

/// Cuánto pesa un sinónimo frente al nombre que se muestra.
///
/// Con el set completo hay miles de entradas y muchas comparten una palabra
/// clave: «fuego» es la etiqueta de 🔥 y, a la vez, una palabra clave de ❤️‍🔥.
/// Las dos darían 100 y el desempate por título decidiría —mal— cuál va
/// primero. Descontar apenas los sinónimos hace que una coincidencia con el
/// nombre que se muestra le gane siempre a la misma coincidencia escondida en
/// una palabra clave, sin por eso dejar afuera lo que sólo coincide por
/// sinónimo: «fire» para 🔥 sigue puntuando alto.
const SINONIMO: f64 = 0.9;

/// La tabla parseada una sola vez. El daemon vive mucho; el costo de parsear
/// los datos vendored se paga en la primera búsqueda y no se vuelve a pagar.
fn emojis() -> &'static [Emoji] {
    static TABLA: OnceLock<Vec<Emoji>> = OnceLock::new();
    TABLA.get_or_init(parsear).as_slice()
}

/// Lee el `.tsv` vendored: una entrada por línea, el carácter y sus nombres
/// separados por tabulaciones.
///
/// Un comentario es una línea en blanco o una que empieza con `#` **y no tiene
/// tabulación**: todas las del archivo generado son prosa sin tabulación. No
/// alcanza con mirar el `#` inicial, porque el emoji de la tecla almohadilla
/// (`#️⃣`) también empieza con `#` —y es una fila válida, con su tabulación—;
/// descartarla la dejaba fuera del lanzador sin que nada avisara.
fn es_comentario(linea: &str) -> bool {
    linea.is_empty() || (linea.starts_with('#') && !linea.contains('\t'))
}

fn parsear() -> Vec<Emoji> {
    DATOS
        .lines()
        .filter(|linea| !es_comentario(linea))
        .filter_map(|linea| {
            let mut campos = linea.split('\t');
            let caracter = campos.next()?;
            if caracter.is_empty() {
                return None;
            }
            let nombres: Vec<String> = campos
                .filter(|nombre| !nombre.is_empty())
                .map(str::to_string)
                .collect();
            // Sin nombre no se puede ni mostrar ni buscar: la fila no sirve.
            (!nombres.is_empty()).then(|| Emoji {
                caracter: caracter.to_string(),
                nombres,
            })
        })
        .collect()
}

/// Los emojis y símbolos que coinciden con lo escrito.
pub fn buscar(consulta: &str, limite: usize) -> Vec<Resultado> {
    let consulta = consulta.trim();

    let mut filas: Vec<(f64, Resultado)> = emojis()
        .iter()
        .filter_map(|emoji| {
            // Sin consulta se muestran todos: abrir `:` y ver qué hay es una
            // forma legítima de usarlo.
            let puntaje = if consulta.is_empty() {
                1.0
            } else {
                emoji
                    .nombres
                    .iter()
                    .enumerate()
                    .map(|(posicion, nombre)| {
                        let base = crate::catalogo::puntaje::puntaje(consulta, nombre);
                        // El nombre que se muestra pesa entero; los sinónimos,
                        // apenas menos, para no empatar con él (ver `SINONIMO`).
                        if posicion == 0 {
                            base
                        } else {
                            base * SINONIMO
                        }
                    })
                    .fold(0.0_f64, f64::max)
            };

            (puntaje > 0.0).then(|| {
                (
                    puntaje,
                    Resultado {
                        // Lo que se copia.
                        id: emoji.caracter.clone(),
                        accion: None,
                        titulo: format!("{}  {}", emoji.caracter, emoji.nombres[0]),
                        subtitulo: Some("lanzador.copiar".to_string()),
                        subtitulo_dato: None,
                        // Sin icono: el emoji **es** el icono, y poner uno al
                        // lado lo dejaría compitiendo con él.
                        icono: None,
                        puntaje: puntaje_de_prefijo(puntaje),
                        origen: Origen::Emoji,
                    },
                )
            })
        })
        .collect();

    filas.sort_by(|(a, uno), (b, otro)| {
        b.partial_cmp(a)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| uno.titulo.cmp(&otro.titulo))
    });

    filas
        .into_iter()
        .take(limite)
        .map(|(_, fila)| fila)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caracteres(consulta: &str) -> Vec<String> {
        buscar(consulta, 10)
            .into_iter()
            .map(|fila| fila.id)
            .collect()
    }

    #[test]
    fn se_busca_en_español() {
        // Los nombres oficiales de Unicode están sólo en inglés, y nadie escribe
        // «smiling face with smiling eyes».
        assert!(caracteres("corazon").contains(&"❤️".to_string()));
        assert!(caracteres("fuego").contains(&"🔥".to_string()));
        assert!(caracteres("pinguino").contains(&"🐧".to_string()));
    }

    #[test]
    fn y_en_ingles_tambien() {
        assert!(caracteres("fire").contains(&"🔥".to_string()));
        assert!(caracteres("rocket").contains(&"🚀".to_string()));
    }

    #[test]
    fn los_acentos_no_hacen_falta() {
        // Va por el mismo puntaje que todo lo demás, que pliega los acentos.
        assert!(caracteres("guiño").contains(&"😉".to_string()));
        assert!(caracteres("guino").contains(&"😉".to_string()));
    }

    #[test]
    fn se_copia_el_caracter_y_se_muestra_con_su_nombre() {
        let fila = buscar("fuego", 1).pop().expect("hay uno");
        assert_eq!(fila.id, "🔥");
        assert!(fila.titulo.contains("🔥"));
        assert!(fila.titulo.contains("fuego"));
    }

    #[test]
    fn el_emoji_no_lleva_icono_al_lado() {
        // El emoji **es** el icono; otro al lado competiría con él.
        assert_eq!(buscar("fuego", 1)[0].icono, None);
    }

    #[test]
    fn sin_consulta_se_muestran_todos() {
        // Abrir `:` y ver qué hay es una forma legítima de usarlo.
        assert_eq!(buscar("", 10).len(), 10);
        assert!(!buscar("", 500).is_empty());
    }

    #[test]
    fn lo_que_no_esta_no_inventa_nada() {
        assert!(caracteres("zzzzz").is_empty());
    }

    #[test]
    fn hay_signos_que_no_son_emoji_pero_se_buscan_igual() {
        // La raya y los puntos suspensivos no están en ningún teclado y se usan
        // en cada párrafo.
        assert!(caracteres("raya").contains(&"—".to_string()));
        assert!(caracteres("grados").contains(&"°".to_string()));
    }

    #[test]
    fn el_limite_se_respeta() {
        assert!(buscar("a", 3).len() <= 3);
    }

    #[test]
    fn el_set_completo_encuentra_un_emoji_fuera_del_set_curado_en_español() {
        assert_eq!(caracteres("unicornio").first(), Some(&"🦄".to_string()));
        assert_eq!(caracteres("aguacate").first(), Some(&"🥑".to_string()));
    }

    #[test]
    fn el_set_completo_encuentra_un_emoji_fuera_del_set_curado_en_ingles() {
        assert_eq!(caracteres("unicorn").first(), Some(&"🦄".to_string()));
        assert_eq!(caracteres("avocado").first(), Some(&"🥑".to_string()));
    }

    #[test]
    fn las_banderas_se_buscan_por_el_nombre_del_pais() {
        let fila = buscar("argentina", 1).pop().expect("hay una bandera");
        assert_eq!(fila.id, "🇦🇷");
        assert!(fila.titulo.contains("Bandera: Argentina"));
    }

    #[test]
    fn los_simbolos_nuevos_se_buscan_en_los_dos_idiomas() {
        assert_eq!(caracteres("infinito").first(), Some(&"∞".to_string()));
        assert_eq!(caracteres("infinity").first(), Some(&"∞".to_string()));
        assert!(caracteres("bitcoin").contains(&"₿".to_string()));
    }

    #[test]
    fn las_flechas_y_los_trazos_de_caja_estan_en_el_set() {
        assert!(caracteres("flecha doble").contains(&"↔".to_string()));
        assert!(caracteres("box horizontal").contains(&"─".to_string()));
    }

    #[test]
    fn el_resultado_copia_el_caracter_tal_cual_y_se_marca_como_emoji() {
        let fila = buscar("unicornio", 1).pop().expect("hay uno");
        assert_eq!(fila.id, "🦄");
        assert_eq!(fila.origen, Origen::Emoji);
        assert_eq!(fila.subtitulo, Some("lanzador.copiar".to_string()));
        assert_eq!(fila.icono, None);
    }

    #[test]
    fn el_nombre_que_se_muestra_desempata_a_favor_sobre_una_palabra_clave() {
        // «fuego» es el nombre de 🔥 y sólo una palabra clave de ❤️‍🔥: sin el
        // descuento a los sinónimos empatan y decidía el título.
        assert_eq!(caracteres("fuego").first(), Some(&"🔥".to_string()));
        assert_eq!(buscar("fuego", 1)[0].id, "🔥");
    }

    // Todos los ids de una búsqueda sin el tope de diez, para comprobar que el
    // carácter está entre los resultados aunque no sea de los primeros.
    fn todos(consulta: &str) -> Vec<String> {
        buscar(consulta, 5000)
            .into_iter()
            .map(|fila| fila.id)
            .collect()
    }

    #[test]
    fn la_tecla_almohadilla_no_se_descarta_como_comentario() {
        // El emoji `#️⃣` empieza con `#`: antes el parser lo tomaba por comentario
        // y la fila desaparecía.
        for consulta in ["keycap", "teclas"] {
            assert!(
                todos(consulta).contains(&"#️⃣".to_string()),
                "«{consulta}» tendría que traer #️⃣"
            );
        }
    }

    #[test]
    fn es_comentario_distingue_la_almohadilla_de_un_emoji() {
        assert!(es_comentario(""));
        assert!(es_comentario("# un comentario"));
        assert!(!es_comentario("#️⃣\tTeclas: #\tkeycap"));
    }

    #[test]
    fn las_variantes_de_tono_de_piel_se_buscan() {
        assert!(todos("tono de piel claro").contains(&"👍🏻".to_string()));
        assert!(todos("pulgar").contains(&"👍🏽".to_string()));
    }

    #[test]
    fn los_alias_restaurados_se_encuentran() {
        for (consulta, esperado) in [
            ("enojado", "😡"),
            ("sonrisa leve", "🙂"),
            ("brillos", "✨"),
            ("nervioso", "😅"),
        ] {
            assert!(
                todos(consulta).contains(&esperado.to_string()),
                "«{consulta}» tendría que traer {esperado}"
            );
        }
    }

    #[test]
    fn el_guillemet_de_cierre_se_busca_por_su_nombre_en_ingles() {
        assert!(todos("right guillemet").contains(&"»".to_string()));
    }
}
