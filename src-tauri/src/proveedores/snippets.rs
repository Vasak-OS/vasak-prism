//! Fragmentos de texto: disparadores que el usuario define y que expanden a un
//! texto, con el prefijo configurable `;`.
//!
//! La idea es la de cualquier expansor de texto: se guarda `dir` → la dirección
//! de uno, `fecha` → la fecha de hoy, y en vez de escribir lo largo se escribe
//! lo corto. Acá eso vive en el lanzador: con `;` adelante se busca entre los
//! fragmentos por su disparador, y al elegir uno se copia su texto **ya
//! expandido** al portapapeles, igual que un emoji o una cuenta.
//!
//! # De dónde salen
//!
//! Son **configuración del usuario**, no una lista fija: se definen en
//! `vasak.conf`, bajo `launcher.snippets`, como un objeto de disparador → texto.
//! El lanzador sólo los lee, una vez al arrancar, como hace con los prefijos
//! (#85) y las secciones de la configuración: un cambio desde Ajustes vale en la
//! sesión siguiente. Quien los edita es la ventana de Ajustes, no un panel de
//! este programa.
//!
//! # Por qué se toleran los fragmentos malos y no se descarta todo
//!
//! Los prefijos se descartan enteros si uno choca, porque forman un sistema
//! —dos que colisionan dejan uno inalcanzable— y media tabla es más confusa que
//! ninguna. Los fragmentos no: cada uno es independiente, no interactúa con los
//! demás, y uno con un valor que no es texto no vuelve inalcanzables a los otros.
//! Así que una entrada mala se saltea y las buenas siguen valiendo; el salteo se
//! registra en el diario para que no sea mudo.
//!
//! # Por qué el reloj y el portapapeles entran por argumento
//!
//! La expansión resuelve marcadores dinámicos —`{fecha}`, `{hora}`,
//! `{fechahora}` y `{portapapeles}`—, así que depende de qué hora es y de qué hay
//! copiado. `expandir` y `responder` reciben el instante y el contenido del
//! portapapeles en vez de leerlos, igual que `horarios` con el reloj: es lo que
//! hace que la expansión se pueda probar sin depender de cuándo corren las
//! pruebas ni de qué haya copiado el usuario.

use chrono::{DateTime, Local};
use serde_json::Value;

use crate::catalogo::aplicacion::{Origen, Resultado};

use super::prefijos::Prefijos;
use super::puntaje_de_prefijo;

/// El icono de cada fila, por nombre del tema como todos los demás.
const ICONO: &str = "edit-paste";

/// El subtítulo: la clave del catálogo de idioma, que la interfaz traduce. Es
/// la misma que usan el emoji y la cuenta —«Enter copia el resultado»— porque
/// la acción es la misma.
const SUBTITULO: &str = "lanzador.copiar";

/// Cuántos caracteres del texto expandido entran en la vista previa del título.
const VISTA: usize = 60;

/// Un fragmento: el disparador con que se lo busca y la plantilla a la que
/// expande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    /// Lo que se escribe después del prefijo para encontrarlo (`dir`, `fecha`).
    pub disparador: String,
    /// El texto al que expande, con los marcadores `{fecha}`, `{hora}`,
    /// `{fechahora}` y `{portapapeles}` todavía sin resolver.
    pub plantilla: String,
}

/// Los fragmentos del usuario, leídos de `vasak.conf`.
///
/// Ordenados por disparador para que la lista sea estable: un objeto JSON no
/// promete orden, y sin ordenar la misma configuración podría mostrar las filas
/// en cualquier orden entre arranques.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snippets {
    lista: Vec<Snippet>,
}

impl Snippets {
    /// Los fragmentos tal cual quedan en la lista, ordenados por disparador.
    pub fn lista(&self) -> &[Snippet] {
        &self.lista
    }

    /// Arma los fragmentos desde el documento de `vasak.conf` ya parseado.
    ///
    /// Lee la sección `launcher.snippets`. Si falta, o existe pero no es un
    /// objeto, no hay fragmentos —no tenerlos es lo normal—. De cada entrada se
    /// toma el disparador (la clave, recortada) y la plantilla (el valor, que
    /// tiene que ser texto); una entrada con el disparador vacío o con un valor
    /// que no es texto se saltea, y las demás quedan.
    pub fn desde_vasak_conf(conf: &Value) -> Self {
        let Some(snippets) = conf.get("launcher").and_then(|l| l.get("snippets")) else {
            return Self::default();
        };

        let Some(objeto) = snippets.as_object() else {
            eprintln!(
                "[vasak-prism] «launcher.snippets» no es un objeto de fragmentos: no hay fragmentos"
            );
            return Self::default();
        };

        let mut lista = Vec::with_capacity(objeto.len());
        for (clave, valor) in objeto {
            let disparador = clave.trim();
            if disparador.is_empty() {
                eprintln!("[vasak-prism] un fragmento con el disparador vacío: lo salteo");
                continue;
            }
            let Some(plantilla) = valor.as_str() else {
                eprintln!("[vasak-prism] el fragmento «{disparador}» no tiene un texto: lo salteo");
                continue;
            };
            lista.push(Snippet {
                disparador: disparador.to_string(),
                plantilla: plantilla.to_string(),
            });
        }

        lista.sort_by(|a, b| a.disparador.cmp(&b.disparador));
        Self { lista }
    }
}

/// Resuelve un marcador dinámico contra el instante y el portapapeles dados, o
/// `None` si el nombre no es uno de los que se conocen.
///
/// Los formatos de fecha y hora son fijos y no los elige el usuario: así ninguno
/// puede ser una cadena de `strftime` inválida que haga entrar en pánico al
/// formatear. La fecha va en ISO (`%Y-%m-%d`), que ordena y no depende de la
/// región. `{portapapeles}` trae el contenido que se le pasa. `{cursor}` se
/// difiere a #84 (type-to-paste): hoy la acción es copiar, así que un punto de
/// inserción no tiene efecto; se resuelve a vacío para quitarlo limpio en vez de
/// dejarlo literal.
fn marcador(nombre: &str, ahora: DateTime<Local>, portapapeles: &str) -> Option<String> {
    match nombre {
        "fecha" => Some(ahora.format("%Y-%m-%d").to_string()),
        "hora" => Some(ahora.format("%H:%M").to_string()),
        "fechahora" => Some(ahora.format("%Y-%m-%d %H:%M").to_string()),
        "portapapeles" => Some(portapapeles.to_string()),
        "cursor" => Some(String::new()),
        _ => None,
    }
}

/// Expande una plantilla: reemplaza los marcadores conocidos y deja lo demás.
///
/// Un marcador es `{nombre}`. Los que se conocen (`fecha`, `hora`, `fechahora`,
/// `portapapeles`, `cursor`) se reemplazan por su valor —`cursor` por nada—; uno
/// desconocido —`{foo}`— se deja literal, para no comerse texto que el usuario
/// quiso escribir entre llaves. Para una llave de verdad están los escapes `{{`
/// → `{` y `}}` → `}`.
pub fn expandir(plantilla: &str, ahora: DateTime<Local>, portapapeles: &str) -> String {
    let mut salida = String::with_capacity(plantilla.len());
    let mut caracteres = plantilla.chars().peekable();

    while let Some(c) = caracteres.next() {
        match c {
            '{' if caracteres.peek() == Some(&'{') => {
                caracteres.next();
                salida.push('{');
            }
            '}' if caracteres.peek() == Some(&'}') => {
                caracteres.next();
                salida.push('}');
            }
            '{' => {
                // Junta hasta la primera `}`. No hay anidación: una `{` adentro
                // es parte del nombre, y como ningún marcador la lleva, termina
                // siendo un nombre desconocido y se deja literal.
                let mut nombre = String::new();
                let mut cerrado = false;
                for d in caracteres.by_ref() {
                    if d == '}' {
                        cerrado = true;
                        break;
                    }
                    nombre.push(d);
                }

                match marcador(&nombre, ahora, portapapeles) {
                    Some(valor) if cerrado => salida.push_str(&valor),
                    // Desconocido pero cerrado: se rearma tal cual estaba.
                    _ if cerrado => {
                        salida.push('{');
                        salida.push_str(&nombre);
                        salida.push('}');
                    }
                    // Una `{` que nunca cierra: literal, con lo que la seguía.
                    _ => {
                        salida.push('{');
                        salida.push_str(&nombre);
                    }
                }
            }
            _ => salida.push(c),
        }
    }

    salida
}

/// Si la plantilla usa de verdad el marcador `{portapapeles}`.
///
/// Mismas reglas de escape que `expandir`: `{{portapapeles}}` es el literal
/// `{portapapeles}` y no cuenta, y un `{portapapeles` sin cerrar tampoco. Sirve
/// para que el gate de `comandos::buscar` lea el portapapeles sólo cuando algún
/// fragmento lo va a expandir, y no en cada tecla por un marcador escapado.
pub fn usa_portapapeles(plantilla: &str) -> bool {
    let mut caracteres = plantilla.chars().peekable();

    while let Some(c) = caracteres.next() {
        match c {
            '{' if caracteres.peek() == Some(&'{') => {
                caracteres.next();
            }
            '}' if caracteres.peek() == Some(&'}') => {
                caracteres.next();
            }
            '{' => {
                let mut nombre = String::new();
                let mut cerrado = false;
                for d in caracteres.by_ref() {
                    if d == '}' {
                        cerrado = true;
                        break;
                    }
                    nombre.push(d);
                }
                if cerrado && nombre == "portapapeles" {
                    return true;
                }
            }
            _ => {}
        }
    }

    false
}

/// El texto expandido comprimido a una línea para el título de la fila.
///
/// Los saltos de línea y los espacios seguidos se colapsan a uno solo —un
/// título es una línea— y se recorta a `VISTA` caracteres con un `…`. Recorta
/// por caracteres y no por bytes para no partir uno de varios bytes al medio.
fn vista_previa(texto: &str) -> String {
    let compacto = texto.split_whitespace().collect::<Vec<_>>().join(" ");

    if compacto.chars().count() > VISTA {
        let recortado: String = compacto.chars().take(VISTA.saturating_sub(1)).collect();
        format!("{recortado}…")
    } else {
        compacto
    }
}

/// Si lo escrito arranca con el prefijo de fragmentos, devuelve el resto.
///
/// `None` significa «esto no es mío». Como los demás prefijos, no distingue
/// mayúsculas ASCII. Vive acá y no en `por_prefijo` porque el proveedor necesita
/// la lista de fragmentos, que no es pura: la lee del estado `comandos::buscar`.
pub fn desprefijar<'a>(prefijos: &Prefijos, consulta: &'a str) -> Option<&'a str> {
    let consulta = consulta.trim_start();
    let mut caracteres = consulta.chars();
    let primero = caracteres.next()?;
    primero
        .eq_ignore_ascii_case(&prefijos.snippets)
        .then_some(caracteres.as_str())
}

/// Las filas para lo escrito después del prefijo de fragmentos.
///
/// Sin nada escrito se muestran todos —abrir `;` y ver qué hay es una forma
/// legítima de usarlo—; con algo escrito, los que coinciden por disparador, con
/// el mismo puntaje difuso que el resto del lanzador. Cada fila lleva el texto ya
/// expandido en el `id` (lo que se copia) y una vista previa en el título.
pub fn responder(
    resto: &str,
    snippets: &Snippets,
    ahora: DateTime<Local>,
    portapapeles: &str,
    limite: usize,
) -> Vec<Resultado> {
    let consulta = resto.trim();

    let mut filas: Vec<(f64, Resultado)> = snippets
        .lista
        .iter()
        .filter_map(|snippet| {
            let puntaje = if consulta.is_empty() {
                1.0
            } else {
                crate::catalogo::puntaje::puntaje(consulta, &snippet.disparador)
            };

            (puntaje > 0.0).then(|| {
                let expandido = expandir(&snippet.plantilla, ahora, portapapeles);
                (
                    puntaje,
                    Resultado {
                        // Lo que se copia: el texto expandido entero.
                        id: expandido.clone(),
                        accion: None,
                        titulo: format!("{}  {}", snippet.disparador, vista_previa(&expandido)),
                        subtitulo: Some(SUBTITULO.to_string()),
                        subtitulo_dato: None,
                        icono: Some(ICONO.to_string()),
                        puntaje: puntaje_de_prefijo(puntaje),
                        origen: Origen::Snippet,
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

/// Lee los fragmentos de `vasak.conf`; una lista vacía si el archivo falta, no
/// se puede leer o no es JSON válido.
///
/// La ruta la da el plugin de configuración, el mismo lugar del que la toman los
/// prefijos y las demás aplicaciones. Se lee una vez, al arrancar.
pub fn leer<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Snippets {
    use tauri_plugin_config_manager::ConfigManagerExt;

    let Ok(ruta) = app.config_manager().config_path() else {
        return Snippets::default();
    };
    desde_ruta(&ruta)
}

/// Lee, parsea y arma los fragmentos de un archivo `vasak.conf`.
///
/// Separado de `leer` para poder probarlo con un archivo de verdad sin un
/// `AppHandle`. Un archivo ilegible o con JSON roto se registra; que falte no,
/// porque no tenerlo es lo normal.
fn desde_ruta(ruta: &std::path::Path) -> Snippets {
    let texto = match std::fs::read_to_string(ruta) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Snippets::default(),
        Err(e) => {
            eprintln!(
                "[vasak-prism] no pude leer {} ({e}): no hay fragmentos",
                ruta.display()
            );
            return Snippets::default();
        }
    };

    match serde_json::from_str::<Value>(&texto) {
        Ok(conf) => Snippets::desde_vasak_conf(&conf),
        Err(e) => {
            eprintln!("[vasak-prism] vasak.conf no es JSON válido ({e}): no hay fragmentos");
            Snippets::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    /// El instante fijo de todas las pruebas: nunca la hora real.
    fn fijo() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 22, 15, 4, 0).unwrap()
    }

    fn con(pares: &[(&str, &str)]) -> Snippets {
        let mut objeto = serde_json::Map::new();
        for (clave, valor) in pares {
            objeto.insert((*clave).to_string(), json!(valor));
        }
        Snippets::desde_vasak_conf(&json!({ "launcher": { "snippets": objeto } }))
    }

    fn disparadores(f: &Snippets) -> Vec<&str> {
        f.lista().iter().map(|x| x.disparador.as_str()).collect()
    }

    // --- La lectura: `desde_vasak_conf` -------------------------------------

    #[test]
    fn sin_la_seccion_snippets_no_hay_fragmentos() {
        assert!(Snippets::desde_vasak_conf(&json!({})).lista().is_empty());
        assert!(
            Snippets::desde_vasak_conf(&json!({ "launcher": { "x": 1 } }))
                .lista()
                .is_empty()
        );
    }

    #[test]
    fn un_snippets_que_no_es_un_objeto_no_da_fragmentos() {
        for malo in [json!("hola"), json!(5), json!(["a"]), json!(null)] {
            let conf = json!({ "launcher": { "snippets": malo } });
            assert!(Snippets::desde_vasak_conf(&conf).lista().is_empty());
        }
    }

    #[test]
    fn un_valor_que_no_es_texto_se_saltea_y_los_demas_quedan() {
        let conf = json!({ "launcher": { "snippets": {
            "num": 5, "bool": true, "nulo": null, "lista": ["a"], "dir": "Calle 1"
        } } });
        let f = Snippets::desde_vasak_conf(&conf);
        assert_eq!(
            f.lista(),
            [Snippet {
                disparador: "dir".into(),
                plantilla: "Calle 1".into()
            }]
        );
    }

    #[test]
    fn un_disparador_vacio_o_de_espacios_se_saltea() {
        let f = con(&[("", "a"), ("   ", "b"), ("ok", "c")]);
        assert_eq!(disparadores(&f), ["ok"]);
    }

    #[test]
    fn el_disparador_se_recorta() {
        let f = con(&[("  dir  ", "Calle 1")]);
        assert_eq!(disparadores(&f), ["dir"]);
    }

    #[test]
    fn la_lista_sale_ordenada_por_disparador() {
        let f = con(&[("zeta", "1"), ("alfa", "2"), ("medio", "3")]);
        assert_eq!(disparadores(&f), ["alfa", "medio", "zeta"]);
    }

    // --- La expansión: `expandir` -------------------------------------------

    #[test]
    fn los_marcadores_de_fecha_y_hora_se_resuelven() {
        assert_eq!(expandir("{fecha}", fijo(), ""), "2026-12-22");
        assert_eq!(expandir("{hora}", fijo(), ""), "15:04");
        assert_eq!(expandir("{fechahora}", fijo(), ""), "2026-12-22 15:04");
    }

    #[test]
    fn un_marcador_desconocido_queda_literal() {
        assert_eq!(expandir("a {foo} b", fijo(), ""), "a {foo} b");
    }

    #[test]
    fn las_llaves_dobles_son_llaves_literales() {
        assert_eq!(expandir("{{fecha}}", fijo(), ""), "{fecha}");
        assert_eq!(expandir("{{ y }}", fijo(), ""), "{ y }");
    }

    #[test]
    fn una_llave_sin_cerrar_queda_literal() {
        assert_eq!(expandir("hola {fecha", fijo(), ""), "hola {fecha");
        assert_eq!(expandir("{", fijo(), ""), "{");
    }

    #[test]
    fn varios_marcadores_en_un_texto_se_resuelven_todos() {
        assert_eq!(
            expandir("Hoy {fecha} a las {hora} ({fechahora}) {x}", fijo(), ""),
            "Hoy 2026-12-22 a las 15:04 (2026-12-22 15:04) {x}"
        );
    }

    #[test]
    fn un_texto_sin_marcadores_no_cambia() {
        assert_eq!(
            expandir("Calle Falsa 123, ñandú", fijo(), ""),
            "Calle Falsa 123, ñandú"
        );
    }

    #[test]
    fn la_expansion_usa_el_reloj_pasado_y_no_la_hora_real() {
        let otro = Local.with_ymd_and_hms(2001, 1, 2, 3, 4, 5).unwrap();
        assert_eq!(expandir("{fechahora}", otro, ""), "2001-01-02 03:04");
        assert_ne!(
            expandir("{fechahora}", otro, ""),
            expandir("{fechahora}", fijo(), "")
        );
    }

    // --- El prefijo: `desprefijar` ------------------------------------------

    fn prefijos_con_letra() -> Prefijos {
        Prefijos {
            snippets: 'l',
            ..Prefijos::por_defecto()
        }
    }

    #[test]
    fn desprefijar_devuelve_el_resto_sin_distinguir_mayusculas() {
        let p = prefijos_con_letra();
        assert_eq!(desprefijar(&p, "l algo"), Some(" algo"));
        assert_eq!(desprefijar(&p, "L algo"), Some(" algo"));
    }

    #[test]
    fn desprefijar_con_el_prefijo_de_fabrica() {
        assert_eq!(desprefijar(&Prefijos::por_defecto(), ";dir"), Some("dir"));
    }

    #[test]
    fn desprefijar_ignora_lo_que_no_empieza_con_el_prefijo() {
        let p = prefijos_con_letra();
        assert_eq!(desprefijar(&p, "algo"), None);
        assert_eq!(desprefijar(&p, ""), None);
        assert_eq!(desprefijar(&p, "   "), None);
    }

    #[test]
    fn desprefijar_recorta_los_espacios_de_adelante() {
        let p = prefijos_con_letra();
        assert_eq!(desprefijar(&p, "   l dir"), Some(" dir"));
    }

    // --- Las filas: `responder` ---------------------------------------------

    #[test]
    fn sin_nada_escrito_se_muestran_todos() {
        let f = con(&[("a", "1"), ("b", "2"), ("c", "3")]);
        assert_eq!(responder("", &f, fijo(), "", 10).len(), 3);
        assert_eq!(responder("   ", &f, fijo(), "", 10).len(), 3);
    }

    #[test]
    fn el_limite_se_respeta() {
        let f = con(&[("a", "1"), ("b", "2"), ("c", "3")]);
        assert_eq!(responder("", &f, fijo(), "", 2).len(), 2);
        assert!(responder("", &f, fijo(), "", 0).is_empty());
    }

    #[test]
    fn con_texto_filtra_por_disparador() {
        let f = con(&[("direccion", "Calle 1"), ("firma", "Saludos")]);
        let filas = responder("dire", &f, fijo(), "", 10);
        assert_eq!(filas.len(), 1);
        assert!(filas[0].titulo.starts_with("direccion"));
        assert!(responder("zzzz", &f, fijo(), "", 10).is_empty());
    }

    #[test]
    fn la_fila_lleva_el_texto_expandido_en_el_id_y_los_datos_del_proveedor() {
        let f = con(&[("fecha", "Hoy es {fecha}")]);
        let filas = responder("fecha", &f, fijo(), "", 10);
        assert_eq!(filas.len(), 1);
        let fila = &filas[0];
        assert_eq!(fila.id, "Hoy es 2026-12-22");
        assert_eq!(fila.origen, Origen::Snippet);
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.copiar"));
        assert!(fila.icono.is_some());
        assert!(fila.titulo.contains("Hoy es 2026-12-22"));
    }

    #[test]
    fn la_vista_previa_colapsa_saltos_y_espacios_a_una_linea() {
        let f = con(&[("k", "uno\n\ndos   tres\tcuatro")]);
        let fila = &responder("", &f, fijo(), "", 10)[0];
        assert_eq!(fila.titulo, "k  uno dos tres cuatro");
        // El id, en cambio, conserva el texto tal cual para copiarlo.
        assert_eq!(fila.id, "uno\n\ndos   tres\tcuatro");
    }

    #[test]
    fn la_vista_previa_recorta_a_sesenta_con_puntos_suspensivos() {
        let largo = "a".repeat(200);
        let f = con(&[("k", largo.as_str())]);
        let fila = &responder("", &f, fijo(), "", 10)[0];
        let vista = fila.titulo.strip_prefix("k  ").unwrap();
        assert_eq!(vista.chars().count(), 60);
        assert!(vista.ends_with('…'));
        assert_eq!(fila.id.chars().count(), 200, "el id no se recorta");
    }

    #[test]
    fn un_texto_de_justo_sesenta_no_se_recorta() {
        let justo = "b".repeat(60);
        let f = con(&[("k", justo.as_str())]);
        let fila = &responder("", &f, fijo(), "", 10)[0];
        assert_eq!(fila.titulo.strip_prefix("k  ").unwrap(), justo);
    }

    #[test]
    fn la_vista_previa_no_parte_un_caracter_de_varios_bytes() {
        let largo = "ñ".repeat(100);
        let f = con(&[("k", largo.as_str())]);
        let fila = &responder("", &f, fijo(), "", 10)[0];
        let vista = fila.titulo.strip_prefix("k  ").unwrap();
        assert_eq!(vista.chars().count(), 60);
        assert!(vista.starts_with("ññ") && vista.ends_with('…'));
    }

    // --- `desde_ruta`: con un archivo real ----------------------------------

    /// Ruta temporal única que se borra al soltarla, falle o no la prueba.
    struct Temporal(std::path::PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            Self(std::env::temp_dir().join(format!(
                "vasak-prism-snippets-{}-{nombre}",
                std::process::id()
            )))
        }

        fn con_texto(nombre: &str, texto: &str) -> Self {
            let t = Self::nueva(nombre);
            std::fs::write(&t.0, texto).unwrap();
            t
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn un_archivo_que_no_existe_no_da_fragmentos() {
        let t = Temporal::nueva("inexistente");
        assert!(desde_ruta(&t.0).lista().is_empty());
    }

    #[test]
    fn una_ruta_que_es_un_directorio_no_da_fragmentos() {
        let t = Temporal::nueva("directorio");
        std::fs::create_dir(&t.0).unwrap();
        assert!(desde_ruta(&t.0).lista().is_empty());
    }

    #[test]
    fn un_archivo_con_json_roto_no_da_fragmentos() {
        let t = Temporal::con_texto("json-roto", "{");
        assert!(desde_ruta(&t.0).lista().is_empty());
    }

    #[test]
    fn un_archivo_valido_aplica_los_fragmentos() {
        let t = Temporal::con_texto(
            "valido",
            r#"{"launcher":{"snippets":{"dir":"Calle 1","mal":5}}}"#,
        );
        let f = desde_ruta(&t.0);
        assert_eq!(disparadores(&f), ["dir"]);
        assert_eq!(f.lista()[0].plantilla, "Calle 1");
    }

    // --- Los marcadores `{portapapeles}` y `{cursor}` ------------------------

    #[test]
    fn portapapeles_expande_al_contenido_que_se_le_pasa() {
        assert_eq!(
            expandir("hola {portapapeles}", fijo(), "mundo"),
            "hola mundo"
        );
    }

    #[test]
    fn portapapeles_vacio_expande_a_nada() {
        assert_eq!(expandir("{portapapeles}", fijo(), ""), "");
    }

    #[test]
    fn la_fila_lleva_el_portapapeles_en_el_id() {
        let f = con(&[("pega", "ver {portapapeles}")]);
        let filas = responder("pega", &f, fijo(), "copiado", 10);
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "ver copiado");
    }

    /// Prueba de caracterización, no de un fix: blinda que el contenido del
    /// portapapeles se inserta literal y no se vuelve a expandir. Un portapapeles
    /// con `{fecha}` adentro no puede resolverse ni entrar en bucle.
    #[test]
    fn el_contenido_del_portapapeles_no_se_vuelve_a_expandir() {
        assert_eq!(expandir("{portapapeles}", fijo(), "{fecha}"), "{fecha}");
        assert_eq!(
            expandir("{portapapeles}", fijo(), "{portapapeles}"),
            "{portapapeles}"
        );
        let f = con(&[("pega", "{portapapeles}")]);
        let filas = responder("pega", &f, fijo(), "{fecha}", 10);
        assert_eq!(filas[0].id, "{fecha}");
    }

    #[test]
    fn usa_portapapeles_detecta_el_marcador_real() {
        assert!(usa_portapapeles("{portapapeles}"));
        assert!(usa_portapapeles("hola {fecha} {portapapeles}"));
        assert!(usa_portapapeles("{portapapeles} y {portapapeles}"));
    }

    #[test]
    fn usa_portapapeles_ignora_el_marcador_escapado() {
        // `{{portapapeles}}` expande al literal `{portapapeles}`: no lee nada.
        assert!(!usa_portapapeles("{{portapapeles}}"));
        assert!(!usa_portapapeles("texto {{portapapeles}} más texto"));
        // Escapado seguido de uno real: sólo el real cuenta.
        assert!(usa_portapapeles("{{portapapeles}} {portapapeles}"));
    }

    #[test]
    fn usa_portapapeles_ignora_lo_que_no_es_el_marcador() {
        for plantilla in [
            "",
            "texto plano",
            "{portapapeles",
            "portapapeles}",
            "{portapapelesx}",
            "{papelera}",
            "{fecha} {hora}",
        ] {
            assert!(!usa_portapapeles(plantilla), "con «{plantilla}»");
        }
    }

    #[test]
    fn usa_portapapeles_coincide_con_lo_que_expandir_realmente_inserta() {
        // Si el gate dice que no, `expandir` no puede dejar pasar el contenido.
        for plantilla in ["{{portapapeles}}", "{portapapeles", "{portapapelesx}"] {
            assert!(!usa_portapapeles(plantilla));
            assert!(
                !expandir(plantilla, fijo(), "SECRETO").contains("SECRETO"),
                "con «{plantilla}»"
            );
        }
        assert!(usa_portapapeles("{portapapeles}"));
        assert!(expandir("{portapapeles}", fijo(), "SECRETO").contains("SECRETO"));
    }

    #[test]
    fn cursor_se_quita_sin_dejar_el_marcador_literal() {
        assert_eq!(expandir("a {cursor} b", fijo(), ""), "a  b");
    }
}
