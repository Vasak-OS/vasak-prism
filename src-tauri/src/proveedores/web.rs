//! Buscar en la web sin abrir antes el navegador.
//!
//! Con `?` adelante va al buscador por omisión, y con un *bang* al sitio que
//! diga: `!w` a Wikipedia, `!aur` al AUR. La idea es de DuckDuckGo y se copia a
//! propósito — quien ya los usa no tiene que aprender nada.
//!
//! # De dónde salen los buscadores
//!
//! Son **configuración del usuario**, no una lista fija (#81): se definen en
//! `vasak.conf`, bajo `launcher.web`, y quien los edita es la ventana de Ajustes,
//! no un panel de este programa. El lanzador sólo los lee, una vez al arrancar,
//! como hace con los prefijos (#85) y los fragmentos: un cambio desde Ajustes
//! vale en la sesión siguiente. Sin la clave están los de fábrica —los mismos
//! bangs que estaban clavados antes de #81—, así una instalación sin configurar
//! se porta exactamente como siempre.
//!
//! Hasta #81 estaban clavados en este archivo. El comentario de entonces decía
//! que no se podían delegar porque el plugin de configuración por debajo de la
//! 2.6.0 borraba de `vasak.conf` las claves que no conocía; esa versión quedó
//! atrás —prism ya usa la 2.13, que conserva las claves ajenas— y con ella el
//! impedimento.
//!
//! # El marcador de la URL
//!
//! Cada buscador lleva una URL con un marcador `%s` donde va la consulta ya
//! codificada: `https://example.com/buscar?q=%s`. Es la convención de los
//! motores de búsqueda personalizados de siempre (el navegador, `rofi`, los
//! quicklinks de Raycast), así que quien arma uno no tiene que aprender una
//! sintaxis nueva. Si la URL no trae `%s` —como las de fábrica, que terminan en
//! `?q=`—, la consulta se pega al final: es lo que hacía el código viejo y deja
//! válida una URL base sin marcador.
//!
//! # Qué pasa con una configuración mala
//!
//! Como los fragmentos y no como los prefijos: cada buscador es independiente
//! —uno no vuelve inalcanzable a otro—, así que una entrada mala se saltea y las
//! buenas siguen valiendo, con el salteo registrado en el diario. Lo único que no
//! puede quedar vacío es la lista entera: un lanzador sin ningún buscador no
//! podría contestar `?` (decisión 2 del taller: nunca roto), así que una lista
//! que quedó sin nada —la clave `searchers` ausente, mal formada o con todas las
//! entradas malas— cae a los de fábrica.

use serde_json::Value;

use crate::catalogo::aplicacion::{Origen, Resultado};

const ICONO: &str = "internet-web-browser";

/// El marcador que, en la URL de un buscador, se reemplaza por la consulta ya
/// codificada. Si la URL no lo lleva, la consulta se pega al final.
const MARCADOR: &str = "%s";

/// El bang del buscador que atiende lo escrito sin bang, de fábrica.
///
/// DuckDuckGo, como el `POR_OMISION` clavado de antes de #81: hay un bang `ddg`
/// para el mismo sitio, así que lo escrito sin bang y `!ddg` van al mismo lado.
const DEFECTO_DE_FABRICA: &str = "ddg";

/// Un buscador web: el bang con que se lo invoca, cómo se lo nombra en la lista y
/// la URL con el marcador `%s` donde va la consulta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buscador {
    /// Sin el `!`. Es la clave con que se lo busca y la que se completa al
    /// tantear un bang a medias.
    pub bang: String,
    /// Cómo se lo llama en la lista (el subtítulo de la fila).
    pub nombre: String,
    /// La dirección, con `%s` donde va la consulta; sin `%s`, la consulta se pega
    /// al final.
    pub url: String,
}

/// Los buscadores del usuario, leídos de `vasak.conf`, con cuál atiende lo
/// escrito sin bang.
///
/// La lista va ordenada por bang para que las sugerencias sean estables: un
/// objeto JSON no promete orden, y sin ordenar la misma configuración podría
/// mostrarlas en cualquier orden entre arranques. `por_defecto` nombra siempre un
/// bang que existe en la lista: lo garantiza la construcción, así `por_omision`
/// no puede fallar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buscadores {
    lista: Vec<Buscador>,
    por_defecto: String,
}

impl Default for Buscadores {
    fn default() -> Self {
        Self::por_defecto()
    }
}

impl Buscadores {
    /// Los de fábrica: los mismos bangs que estaban clavados antes de #81, para
    /// que una instalación sin la clave se porte exactamente como siempre. Las
    /// URL terminan en `?q=` y no llevan `%s`: la consulta se pega al final, que
    /// es lo que hacía el código viejo.
    pub fn por_defecto() -> Self {
        Self {
            lista: lista_de_fabrica(),
            por_defecto: DEFECTO_DE_FABRICA.to_string(),
        }
    }

    /// Los buscadores tal cual quedan, ordenados por bang.
    pub fn lista(&self) -> &[Buscador] {
        &self.lista
    }

    /// El bang que atiende lo escrito sin bang.
    pub fn bang_por_defecto(&self) -> &str {
        &self.por_defecto
    }

    /// El buscador cuyo bang coincide, sin distinguir mayúsculas ASCII — igual
    /// que los prefijos y las letras que acotan.
    fn buscador(&self, bang: &str) -> Option<&Buscador> {
        self.lista
            .iter()
            .find(|b| b.bang.eq_ignore_ascii_case(bang))
    }

    /// El buscador por omisión: el que nombra `por_defecto`. Existe siempre —lo
    /// garantiza la construcción—, pero el `unwrap_or` al primero deja el código
    /// sin un `expect` que se pueda disparar si esa garantía se rompiera.
    fn por_omision(&self) -> &Buscador {
        self.buscador(&self.por_defecto).unwrap_or(&self.lista[0])
    }

    /// Arma los buscadores desde el documento de `vasak.conf` ya parseado.
    ///
    /// Lee la sección `launcher.web`. Si falta, son los de fábrica **sin error**:
    /// no tenerla es lo normal. Si existe pero no es un objeto, también —una
    /// configuración mal hecha no deja al lanzador sin buscar—. De la sección se
    /// toman dos cosas: `searchers` (un objeto bang → `{name, url}`) y `default`
    /// (qué bang atiende lo escrito sin bang).
    ///
    /// `searchers` **reemplaza** la lista de fábrica, no la completa: el usuario
    /// cura su propia lista, y mezclar los de fábrica dejaría bangs que no puede
    /// sacar. Si `searchers` falta, la lista es la de fábrica, lo que permite el
    /// caso común de sólo elegir el buscador por defecto sin redefinir los demás.
    /// Si `searchers` está pero queda sin ninguna entrada válida, cae a la de
    /// fábrica: la lista no puede quedar vacía.
    pub fn desde_vasak_conf(conf: &Value) -> Self {
        let Some(web) = conf.get("launcher").and_then(|l| l.get("web")) else {
            return Self::por_defecto();
        };

        let Some(web) = web.as_object() else {
            eprintln!(
                "[vasak-prism] «launcher.web» no es un objeto: uso los buscadores de fábrica"
            );
            return Self::por_defecto();
        };

        let lista = match web.get("searchers") {
            Some(searchers) => {
                let leidos = lista_desde_objeto(searchers);
                if leidos.is_empty() {
                    // Sin ninguna entrada válida la lista quedaría vacía y `?` no
                    // tendría a quién preguntar: de fábrica.
                    lista_de_fabrica()
                } else {
                    leidos
                }
            }
            None => lista_de_fabrica(),
        };

        let por_defecto = resolver_defecto(web.get("default"), &lista);
        Self { lista, por_defecto }
    }
}

/// La lista de buscadores de fábrica, ordenada por bang como la que sale de la
/// configuración, para que las sugerencias tengan un orden y uno solo.
fn lista_de_fabrica() -> Vec<Buscador> {
    const FABRICA: &[(&str, &str, &str)] = &[
        ("g", "Google", "https://www.google.com/search?q="),
        ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q="),
        (
            "w",
            "Wikipedia",
            "https://es.wikipedia.org/w/index.php?search=",
        ),
        (
            "wen",
            "Wikipedia (en)",
            "https://en.wikipedia.org/w/index.php?search=",
        ),
        ("aur", "AUR", "https://aur.archlinux.org/packages?K="),
        (
            "arch",
            "Arch Wiki",
            "https://wiki.archlinux.org/index.php?search=",
        ),
        ("gh", "GitHub", "https://github.com/search?q="),
        ("crates", "crates.io", "https://crates.io/search?q="),
        ("docs", "docs.rs", "https://docs.rs/releases/search?query="),
        ("npm", "npm", "https://www.npmjs.com/search?q="),
        (
            "yt",
            "YouTube",
            "https://www.youtube.com/results?search_query=",
        ),
        ("mdn", "MDN", "https://developer.mozilla.org/search?q="),
    ];

    let mut lista: Vec<Buscador> = FABRICA
        .iter()
        .map(|(bang, nombre, url)| Buscador {
            bang: (*bang).to_string(),
            nombre: (*nombre).to_string(),
            url: (*url).to_string(),
        })
        .collect();
    lista.sort_by(|a, b| a.bang.cmp(&b.bang));
    lista
}

/// Arma la lista desde el objeto `launcher.web.searchers`.
///
/// Cada entrada es `bang` → `{ "name": …, "url": … }`. El bang es la clave
/// (recortada); `url` es obligatoria —un buscador sin dirección no abre nada— y
/// lleva el marcador `%s` o se pega al final; `name` es opcional y, si falta,
/// toma el bang. Una entrada con el bang vacío, con un espacio adentro —el bang
/// se separa de la consulta por el primer espacio, así que uno con espacio no se
/// podría escribir—, sin ser un objeto o sin `url` se saltea, y las demás quedan.
fn lista_desde_objeto(searchers: &Value) -> Vec<Buscador> {
    let Some(objeto) = searchers.as_object() else {
        eprintln!(
            "[vasak-prism] «launcher.web.searchers» no es un objeto de buscadores: lo ignoro"
        );
        return Vec::new();
    };

    let mut lista = Vec::with_capacity(objeto.len());
    for (bang, valor) in objeto {
        let bang = bang.trim();
        if bang.is_empty() {
            eprintln!("[vasak-prism] un buscador con el bang vacío: lo salteo");
            continue;
        }
        if bang.chars().any(char::is_whitespace) {
            eprintln!("[vasak-prism] el bang «{bang}» tiene un espacio y no se podría escribir: lo salteo");
            continue;
        }
        // Dos bangs que sólo difieren en mayúsculas chocan: `buscador` y el
        // `default` resuelven sin distinguir mayúsculas, así que el segundo
        // quedaría inalcanzable —toda búsqueda caería en el primero—. Se saltea
        // el que llega después (el orden es estable: la lista viene ordenada).
        if lista
            .iter()
            .any(|b: &Buscador| b.bang.eq_ignore_ascii_case(bang))
        {
            eprintln!(
                "[vasak-prism] el bang «{bang}» choca con otro ya cargado sin distinguir mayúsculas: lo salteo"
            );
            continue;
        }
        let Some(campos) = valor.as_object() else {
            eprintln!("[vasak-prism] el buscador «{bang}» no es un objeto: lo salteo");
            continue;
        };
        let Some(url) = campos.get("url").and_then(|u| u.as_str()).map(str::trim) else {
            eprintln!("[vasak-prism] el buscador «{bang}» no tiene una «url»: lo salteo");
            continue;
        };
        if url.is_empty() {
            eprintln!("[vasak-prism] el buscador «{bang}» tiene la «url» vacía: lo salteo");
            continue;
        }
        // Tiene que ser una URL http(s): la fila termina en `xdg-open`, y una
        // `url` con otro esquema —`file:`, `javascript:`, `data:`— abriría algo
        // que no es una búsqueda web. Un valor malformado que pase esto no es más
        // que una búsqueda que no abre; lo que esta guarda corta es el esquema, no
        // la sintaxis. Si el buscador malo era el único, saltearlo deja la lista
        // vacía y vuelve a valer la caída a fábrica.
        let esquema_http = {
            let bajo = url.to_ascii_lowercase();
            bajo.starts_with("http://") || bajo.starts_with("https://")
        };
        if !esquema_http {
            eprintln!(
                "[vasak-prism] el buscador «{bang}» tiene una «url» que no es http(s): lo salteo"
            );
            continue;
        }
        let nombre = campos
            .get("name")
            .and_then(|n| n.as_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .unwrap_or(bang);
        lista.push(Buscador {
            bang: bang.to_string(),
            nombre: nombre.to_string(),
            url: url.to_string(),
        });
    }

    lista.sort_by(|a, b| a.bang.cmp(&b.bang));
    lista
}

/// Decide qué bang atiende lo escrito sin bang.
///
/// Si `default` está y nombra un buscador que existe, ese —con el bang tal cual
/// quedó en la lista, para que la búsqueda posterior sea exacta—. Si no está, no
/// es texto, o nombra uno que no existe, cae a `ddg` si está en la lista y, si no,
/// al primero: la lista nunca está vacía, así que siempre hay a quién caer.
fn resolver_defecto(valor: Option<&Value>, lista: &[Buscador]) -> String {
    if let Some(valor) = valor {
        match valor.as_str() {
            Some(bang) => {
                let bang = bang.trim();
                if let Some(existente) = lista.iter().find(|b| b.bang.eq_ignore_ascii_case(bang)) {
                    return existente.bang.clone();
                }
                eprintln!(
                    "[vasak-prism] el buscador por defecto «{bang}» no está en la lista: uso otro"
                );
            }
            None => eprintln!("[vasak-prism] «launcher.web.default» no es un bang: uso otro"),
        }
    }

    lista
        .iter()
        .find(|b| b.bang.eq_ignore_ascii_case(DEFECTO_DE_FABRICA))
        .map(|b| b.bang.clone())
        .unwrap_or_else(|| lista[0].bang.clone())
}

/// Codifica para meter en una URL.
///
/// A mano y no con una biblioteca: son veinte líneas y la alternativa es una
/// dependencia más en el arranque de un lanzador. Lo que no se toca es lo que
/// el estándar llama «sin reservar»; todo lo demás va en porcentaje, que es lo
/// seguro. Sin esto, buscar `a & b` corta la consulta en el `&` y el sitio
/// recibe otra cosa. El espacio va como `%20` y no como `+`: `+` significa
/// espacio sólo en la parte de la consulta de una URL, y como el marcador `%s`
/// puede ir también en la ruta —`…/wiki/%s`—, donde `+` es un `+` literal, se usa
/// `%20`, que vale espacio en las dos partes y lo aceptan los buscadores igual.
pub fn codificar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());

    for byte in texto.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                salida.push(*byte as char)
            }
            b' ' => salida.push_str("%20"),
            otro => salida.push_str(&format!("%{otro:02X}")),
        }
    }

    salida
}

/// Mete la consulta codificada en la URL del buscador.
///
/// Donde haya `%s` —todas sus apariciones—, y si no, al final. Lo segundo deja
/// válida una URL base sin marcador, como las de fábrica (`…?q=`), que es lo que
/// hacía el código antes de #81.
fn armar_url(plantilla: &str, termino: &str) -> String {
    let codificado = codificar(termino);
    if plantilla.contains(MARCADOR) {
        plantilla.replace(MARCADOR, &codificado)
    } else {
        format!("{plantilla}{codificado}")
    }
}

/// La fila para buscar en la web, si la consulta la pide.
pub fn buscar(buscadores: &Buscadores, consulta: &str) -> Vec<Resultado> {
    let consulta = consulta.trim();

    // Un bang: `!w algo`. El bang solo, sin nada detrás, no busca nada —pero se
    // ofrece igual, así se ve la lista escribiendo `?!`.
    if let Some(resto) = consulta.strip_prefix('!') {
        let (nombre, termino) = match resto.split_once(char::is_whitespace) {
            Some((nombre, termino)) => (nombre, termino.trim()),
            None => (resto, ""),
        };

        return match buscadores.buscador(nombre) {
            Some(buscador) if !termino.is_empty() => vec![fila(buscador, termino)],
            // Un bang que no existe o sin término: se ofrecen los que hay, para
            // no dejar la lista vacía justo cuando alguien está tanteando.
            _ => sugerencias(buscadores, nombre),
        };
    }

    if consulta.is_empty() {
        return sugerencias(buscadores, "");
    }

    vec![fila(buscadores.por_omision(), consulta)]
}

fn fila(buscador: &Buscador, termino: &str) -> Resultado {
    Resultado {
        // La dirección completa: es lo que se abre.
        id: armar_url(&buscador.url, termino),
        accion: None,
        titulo: termino.to_string(),
        subtitulo: Some("lanzador.buscarEn".to_string()),
        subtitulo_dato: Some(buscador.nombre.clone()),
        icono: Some(ICONO.to_string()),
        puntaje: super::puntaje_de_prefijo(100.0),
        origen: Origen::Web,
    }
}

/// Los buscadores que hay, para cuando todavía no se escribió un bang entero.
fn sugerencias(buscadores: &Buscadores, empezado: &str) -> Vec<Resultado> {
    let empezado = empezado.to_lowercase();

    buscadores
        .lista
        .iter()
        .filter(|buscador| buscador.bang.to_lowercase().starts_with(&empezado))
        .map(|buscador| Resultado {
            // Sin término no hay nada que abrir: al elegirlo se completa el
            // bang en el campo, que es lo que hace quien lo estaba tanteando.
            id: format!("!{} ", buscador.bang),
            accion: None,
            titulo: format!("!{}", buscador.bang),
            subtitulo: Some("lanzador.buscarEn".to_string()),
            subtitulo_dato: Some(buscador.nombre.clone()),
            icono: Some(ICONO.to_string()),
            puntaje: super::puntaje_de_prefijo(50.0),
            origen: Origen::Completar,
        })
        .collect()
}

/// Lee los buscadores de `vasak.conf`; cae a los de fábrica si el archivo falta,
/// no se puede leer o no es JSON válido.
///
/// La ruta la da el plugin de configuración, el mismo lugar del que la toman los
/// prefijos y las demás aplicaciones. Se lee una vez, al arrancar: un cambio
/// desde Ajustes vale en la sesión siguiente del lanzador.
pub fn leer<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Buscadores {
    use tauri_plugin_config_manager::ConfigManagerExt;

    let Ok(ruta) = app.config_manager().config_path() else {
        return Buscadores::por_defecto();
    };
    desde_ruta(&ruta)
}

/// Lee, parsea y arma los buscadores de un archivo `vasak.conf`.
///
/// Separado de `leer` para poder probarlo con un archivo de verdad sin un
/// `AppHandle`. Un archivo ilegible o con JSON roto se registra y cae a los de
/// fábrica; que el archivo falte no, porque no tenerlo es lo normal.
fn desde_ruta(ruta: &std::path::Path) -> Buscadores {
    let texto = match std::fs::read_to_string(ruta) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Buscadores::por_defecto(),
        Err(e) => {
            eprintln!(
                "[vasak-prism] no pude leer {} ({e}): uso los buscadores de fábrica",
                ruta.display()
            );
            return Buscadores::por_defecto();
        }
    };

    match serde_json::from_str::<Value>(&texto) {
        Ok(conf) => Buscadores::desde_vasak_conf(&conf),
        Err(e) => {
            eprintln!(
                "[vasak-prism] vasak.conf no es JSON válido ({e}): uso los buscadores de fábrica"
            );
            Buscadores::por_defecto()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn de_conf(web: Value) -> Buscadores {
        Buscadores::desde_vasak_conf(&json!({ "launcher": { "web": web } }))
    }

    fn bangs(b: &Buscadores) -> Vec<&str> {
        b.lista().iter().map(|x| x.bang.as_str()).collect()
    }

    fn titulos(filas: &[Resultado]) -> Vec<String> {
        filas.iter().map(|f| f.titulo.clone()).collect()
    }

    // --- codificar ---------------------------------------------------------

    #[test]
    fn codificar_deja_intactos_los_caracteres_sin_reservar() {
        assert_eq!(codificar("aZ09-_.~"), "aZ09-_.~");
    }

    #[test]
    fn codificar_escapa_los_reservados_y_el_espacio_va_como_mas() {
        assert_eq!(codificar("a b"), "a%20b");
        assert_eq!(codificar("a&b"), "a%26b");
        assert_eq!(codificar("1+1"), "1%2B1");
        assert_eq!(codificar("100%"), "100%25");
    }

    #[test]
    fn codificar_escapa_utf8_por_byte() {
        assert_eq!(codificar("ñ"), "%C3%B1");
        assert_eq!(codificar("á"), "%C3%A1");
    }

    // --- armar_url: el marcador %s ----------------------------------------

    #[test]
    fn el_marcador_se_reemplaza_en_medio_de_la_url() {
        assert_eq!(
            armar_url("https://e.com/s/%s/ver", "a b"),
            "https://e.com/s/a%20b/ver"
        );
    }

    #[test]
    fn el_marcador_se_reemplaza_al_final_sin_duplicar_la_consulta() {
        assert_eq!(
            armar_url("https://e.com/?q=%s", "x&y"),
            "https://e.com/?q=x%26y"
        );
    }

    #[test]
    fn todas_las_apariciones_del_marcador_se_reemplazan() {
        assert_eq!(
            armar_url("https://e.com/%s?q=%s", "ñu"),
            "https://e.com/%C3%B1u?q=%C3%B1u"
        );
    }

    #[test]
    fn sin_marcador_la_consulta_se_pega_al_final() {
        assert_eq!(
            armar_url("https://e.com/?q=", "a b"),
            "https://e.com/?q=a%20b"
        );
    }

    #[test]
    fn la_consulta_no_se_interpreta_como_marcador() {
        // Una consulta que contiene «%s» va codificada (%25s), no se re-expande.
        assert_eq!(
            armar_url("https://e.com/?q=%s", "%s"),
            "https://e.com/?q=%25s"
        );
    }

    // --- de fábrica --------------------------------------------------------

    #[test]
    fn de_fabrica_estan_los_doce_bangs_y_el_defecto_es_ddg() {
        let b = Buscadores::por_defecto();
        assert_eq!(b.lista().len(), 12);
        assert_eq!(b.bang_por_defecto(), "ddg");
        for bang in [
            "g", "ddg", "w", "wen", "aur", "arch", "gh", "crates", "docs", "npm", "yt", "mdn",
        ] {
            assert!(bangs(&b).contains(&bang), "falta el bang {bang}");
        }
    }

    #[test]
    fn la_lista_de_fabrica_va_ordenada_por_bang() {
        let b = Buscadores::por_defecto();
        let mut esperado = bangs(&b);
        esperado.sort();
        assert_eq!(bangs(&b), esperado);
    }

    #[test]
    fn sin_la_clave_launcher_web_son_los_de_fabrica() {
        assert_eq!(
            Buscadores::desde_vasak_conf(&json!({})),
            Buscadores::por_defecto()
        );
        assert_eq!(
            Buscadores::desde_vasak_conf(&json!({ "launcher": {} })),
            Buscadores::por_defecto()
        );
    }

    #[test]
    fn lo_escrito_sin_bang_va_a_duckduckgo_de_fabrica() {
        let filas = buscar(&Buscadores::por_defecto(), "gatos negros");
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "https://duckduckgo.com/?q=gatos%20negros");
        assert_eq!(filas[0].titulo, "gatos negros");
        assert!(matches!(filas[0].origen, Origen::Web));
    }

    #[test]
    fn un_bang_de_fabrica_manda_a_su_sitio() {
        let filas = buscar(&Buscadores::por_defecto(), "!w pingüino");
        assert_eq!(filas.len(), 1);
        assert_eq!(
            filas[0].id,
            "https://es.wikipedia.org/w/index.php?search=ping%C3%BCino"
        );
        assert_eq!(filas[0].subtitulo_dato.as_deref(), Some("Wikipedia"));
    }

    // --- bang definido por el usuario -------------------------------------

    #[test]
    fn un_bang_del_usuario_dispara_su_url_con_el_marcador_en_medio() {
        let b = de_conf(json!({
            "searchers": { "mapa": { "name": "Mapas", "url": "https://m.example/buscar/%s/vista" } }
        }));
        let filas = buscar(&b, "!mapa plaza mayor");
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "https://m.example/buscar/plaza%20mayor/vista");
        assert_eq!(filas[0].titulo, "plaza mayor");
        assert_eq!(filas[0].subtitulo_dato.as_deref(), Some("Mapas"));
        assert!(matches!(filas[0].origen, Origen::Web));
    }

    #[test]
    fn un_bang_del_usuario_sin_marcador_pega_la_consulta_al_final() {
        let b = de_conf(json!({ "searchers": { "x": { "url": "https://x.example/?q=" } } }));
        assert_eq!(buscar(&b, "!x a&b")[0].id, "https://x.example/?q=a%26b");
    }

    #[test]
    fn el_nombre_es_opcional_y_por_omision_es_el_bang() {
        let b = de_conf(json!({ "searchers": { "x": { "url": "https://x.example/%s" } } }));
        assert_eq!(
            buscar(&b, "!x hola")[0].subtitulo_dato.as_deref(),
            Some("x")
        );
        let b = de_conf(
            json!({ "searchers": { "x": { "name": "  ", "url": "https://x.example/%s" } } }),
        );
        assert_eq!(
            buscar(&b, "!x hola")[0].subtitulo_dato.as_deref(),
            Some("x")
        );
    }

    #[test]
    fn un_bang_inexistente_ofrece_sugerencias_para_completar() {
        let filas = buscar(&Buscadores::por_defecto(), "!zzz algo");
        assert!(filas.is_empty(), "ningún bang empieza con zzz");

        let b = de_conf(json!({ "searchers": { "mapa": { "url": "https://m/%s" } } }));
        let filas = buscar(&b, "!mapx algo");
        assert!(filas.is_empty());
        let filas = buscar(&b, "!ma algo");
        assert_eq!(filas.len(), 1);
        assert!(matches!(filas[0].origen, Origen::Completar));
        assert_eq!(filas[0].id, "!mapa ");
    }

    #[test]
    fn un_bang_viejo_que_el_usuario_no_listo_ya_no_existe() {
        // `searchers` reemplaza la lista: «!w» ya no dispara Wikipedia.
        let b = de_conf(json!({ "searchers": { "mapa": { "url": "https://m/%s" } } }));
        let filas = buscar(&b, "!w pingüino");
        assert!(filas.iter().all(|f| matches!(f.origen, Origen::Completar)));
        assert!(!filas.iter().any(|f| f.id.contains("wikipedia")));
    }

    // --- matching ----------------------------------------------------------

    #[test]
    fn el_bang_no_distingue_mayusculas() {
        let b = Buscadores::por_defecto();
        let filas = buscar(&b, "!GH vasak");
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "https://github.com/search?q=vasak");

        let b = de_conf(json!({ "searchers": { "Mapa": { "url": "https://m/%s" } } }));
        assert_eq!(buscar(&b, "!mapa x")[0].id, "https://m/x");
        assert_eq!(buscar(&b, "!MAPA x")[0].id, "https://m/x");
    }

    #[test]
    fn un_bang_a_medias_ofrece_los_que_empiezan_con_lo_tecleado() {
        let filas = buscar(&Buscadores::por_defecto(), "!w");
        // «w» entero es un bang, pero sin término se ofrecen las sugerencias.
        assert_eq!(titulos(&filas), vec!["!w", "!wen"]);
        assert!(filas.iter().all(|f| matches!(f.origen, Origen::Completar)));
    }

    #[test]
    fn un_bang_solo_sin_termino_ofrece_sugerencias_y_no_una_busqueda() {
        let filas = buscar(&Buscadores::por_defecto(), "!gh");
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].id, "!gh ");
        assert!(matches!(filas[0].origen, Origen::Completar));

        let filas = buscar(&Buscadores::por_defecto(), "!gh   ");
        assert_eq!(filas[0].id, "!gh ");
    }

    #[test]
    fn el_signo_solo_ofrece_todos_los_buscadores() {
        let filas = buscar(&Buscadores::por_defecto(), "!");
        assert_eq!(filas.len(), 12);
        assert!(filas.iter().all(|f| matches!(f.origen, Origen::Completar)));
    }

    #[test]
    fn la_consulta_vacia_ofrece_todos_los_buscadores() {
        assert_eq!(buscar(&Buscadores::por_defecto(), "").len(), 12);
        assert_eq!(buscar(&Buscadores::por_defecto(), "   ").len(), 12);
    }

    #[test]
    fn las_sugerencias_salen_en_orden_estable_por_bang() {
        let b = de_conf(json!({ "searchers": {
            "zeta": { "url": "https://z/%s" },
            "alfa": { "url": "https://a/%s" },
            "mu":   { "url": "https://m/%s" }
        }}));
        assert_eq!(titulos(&buscar(&b, "!")), vec!["!alfa", "!mu", "!zeta"]);
    }

    // --- buscador por defecto ---------------------------------------------

    #[test]
    fn default_elige_quien_atiende_lo_escrito_sin_bang() {
        let b = de_conf(json!({ "default": "g" }));
        assert_eq!(b.bang_por_defecto(), "g");
        assert_eq!(
            buscar(&b, "gatos")[0].id,
            "https://www.google.com/search?q=gatos"
        );
    }

    #[test]
    fn default_solo_mantiene_los_doce_de_fabrica() {
        let b = de_conf(json!({ "default": "yt" }));
        assert_eq!(b.lista().len(), 12);
        assert_eq!(b.bang_por_defecto(), "yt");
    }

    #[test]
    fn default_puede_ser_un_bang_propio() {
        let b = de_conf(json!({
            "default": "MAPA",
            "searchers": { "mapa": { "url": "https://m/%s" } }
        }));
        // Queda con el bang tal cual está en la lista.
        assert_eq!(b.bang_por_defecto(), "mapa");
        assert_eq!(buscar(&b, "hola")[0].id, "https://m/hola");
    }

    #[test]
    fn default_inexistente_cae_a_ddg() {
        let b = de_conf(json!({ "default": "noexiste" }));
        assert_eq!(b.bang_por_defecto(), "ddg");
    }

    #[test]
    fn default_que_no_es_texto_cae_a_ddg() {
        for malo in [
            json!(5),
            json!(null),
            json!(["g"]),
            json!({"a": 1}),
            json!(true),
        ] {
            let b = de_conf(json!({ "default": malo }));
            assert_eq!(b.bang_por_defecto(), "ddg");
        }
    }

    #[test]
    fn default_inexistente_sin_ddg_en_la_lista_cae_al_primero() {
        let b = de_conf(json!({
            "default": "noexiste",
            "searchers": { "zeta": { "url": "https://z/%s" }, "alfa": { "url": "https://a/%s" } }
        }));
        assert_eq!(b.bang_por_defecto(), "alfa");
        assert_eq!(buscar(&b, "hola")[0].id, "https://a/hola");
    }

    #[test]
    fn sin_default_y_con_ddg_en_la_lista_propia_se_usa_ddg() {
        let b = de_conf(json!({
            "searchers": { "alfa": { "url": "https://a/%s" }, "ddg": { "url": "https://d/%s" } }
        }));
        assert_eq!(b.bang_por_defecto(), "ddg");
    }

    // --- searchers: reemplaza o cae a fábrica ------------------------------

    #[test]
    fn searchers_reemplaza_la_lista_de_fabrica() {
        let b = de_conf(json!({ "searchers": { "mapa": { "url": "https://m/%s" } } }));
        assert_eq!(bangs(&b), vec!["mapa"]);
    }

    #[test]
    fn searchers_vacio_cae_a_los_de_fabrica() {
        let b = de_conf(json!({ "searchers": {} }));
        assert_eq!(b, Buscadores::por_defecto());
    }

    #[test]
    fn searchers_con_todas_las_entradas_malas_cae_a_los_de_fabrica() {
        let b = de_conf(json!({ "searchers": {
            "": { "url": "https://a/%s" },
            "con espacio": { "url": "https://b/%s" },
            "sinurl": { "name": "x" },
            "vacia": { "url": "  " },
            "noobjeto": 3
        }}));
        assert_eq!(b, Buscadores::por_defecto());
    }

    #[test]
    fn searchers_que_no_es_un_objeto_cae_a_los_de_fabrica() {
        for malo in [json!([]), json!("x"), json!(7), json!(null)] {
            let b = de_conf(json!({ "searchers": malo }));
            assert_eq!(b, Buscadores::por_defecto());
        }
    }

    #[test]
    fn launcher_web_que_no_es_un_objeto_cae_a_los_de_fabrica() {
        for malo in [json!("x"), json!(3), json!([]), json!(null), json!(true)] {
            let b = de_conf(malo);
            assert_eq!(b, Buscadores::por_defecto());
        }
    }

    // --- esquema, choque de mayúsculas y fallback a ddg --------------------

    #[test]
    fn codificar_no_deja_ningun_mas_donde_habia_un_espacio() {
        assert_eq!(codificar("a & b"), "a%20%26%20b");
        assert!(!codificar("hola mundo cruel").contains('+'));
    }

    #[test]
    fn un_buscador_con_esquema_que_no_es_http_se_saltea() {
        for malo in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hola",
            "ftp://x/%s",
            "//x.example/%s",
            "x.example/%s",
        ] {
            let b = de_conf(json!({ "searchers": {
                "malo": { "url": malo },
                "bueno": { "url": "https://ok/%s" }
            }}));
            assert_eq!(bangs(&b), vec!["bueno"], "no se salteó {malo}");
        }
    }

    #[test]
    fn http_y_https_quedan_sin_distinguir_mayusculas_ni_espacios() {
        let b = de_conf(json!({ "searchers": {
            "a": { "url": "http://a/%s" },
            "b": { "url": "HTTPS://b/%s" },
            "c": { "url": "  https://c/%s  " }
        }}));
        assert_eq!(bangs(&b), vec!["a", "b", "c"]);
    }

    #[test]
    fn la_url_se_guarda_recortada() {
        let b = de_conf(json!({ "searchers": { "c": { "url": "  https://c/%s \n" } } }));
        assert_eq!(b.lista()[0].url, "https://c/%s");
        assert_eq!(buscar(&b, "!c x")[0].id, "https://c/x");
    }

    #[test]
    fn si_el_unico_buscador_tiene_esquema_malo_cae_a_los_de_fabrica() {
        let b = de_conf(json!({ "searchers": { "m": { "url": "file:///etc/passwd" } } }));
        assert_eq!(b, Buscadores::por_defecto());
    }

    #[test]
    fn dos_bangs_que_difieren_en_mayusculas_dejan_uno_solo() {
        let b = de_conf(json!({ "searchers": {
            "G": { "name": "Primero", "url": "https://a/%s" },
            "g": { "name": "Segundo", "url": "https://b/%s" }
        }}));
        // Ordenados, «G» va antes que «g»: se queda el primero.
        assert_eq!(bangs(&b), vec!["G"]);
        for escrito in ["!g x", "!G x"] {
            let filas = buscar(&b, escrito);
            assert_eq!(filas.len(), 1);
            assert_eq!(filas[0].id, "https://a/x");
        }
        assert_eq!(buscar(&b, "x")[0].id, "https://a/x");
    }

    #[test]
    fn el_choque_de_mayusculas_no_afecta_a_los_demas_buscadores() {
        let b = de_conf(json!({ "searchers": {
            "G": { "url": "https://a/%s" },
            "g": { "url": "https://b/%s" },
            "otro": { "url": "https://o/%s" }
        }}));
        assert_eq!(bangs(&b), vec!["G", "otro"]);
    }

    #[test]
    fn sin_default_un_ddg_con_otras_mayusculas_es_el_defecto() {
        let b = de_conf(json!({ "searchers": {
            "alfa": { "url": "https://a/%s" },
            "ddG": { "url": "https://d/%s" }
        }}));
        assert_eq!(b.bang_por_defecto(), "ddG");
        assert_eq!(buscar(&b, "hola")[0].id, "https://d/hola");
    }

    // --- tolerancia a entradas malas ---------------------------------------

    #[test]
    fn las_entradas_malas_se_saltean_y_las_buenas_quedan() {
        let b = de_conf(json!({ "searchers": {
            "": { "url": "https://a/%s" },
            "con espacio": { "url": "https://b/%s" },
            "sinurl": { "name": "x" },
            "vacia": { "url": "" },
            "noobjeto": "texto",
            "bueno": { "name": "Bueno", "url": "https://ok/%s" },
            "otro": { "url": "https://otro/?q=" }
        }}));
        assert_eq!(bangs(&b), vec!["bueno", "otro"]);
        assert_eq!(buscar(&b, "!bueno x")[0].id, "https://ok/x");
        assert_eq!(buscar(&b, "!otro x")[0].id, "https://otro/?q=x");
    }

    #[test]
    fn el_bang_se_recorta_de_espacios_en_los_bordes() {
        let b = de_conf(json!({ "searchers": { "  mapa  ": { "url": "https://m/%s" } } }));
        assert_eq!(bangs(&b), vec!["mapa"]);
        assert_eq!(buscar(&b, "!mapa x")[0].id, "https://m/x");
    }

    #[test]
    fn la_lista_del_usuario_sale_ordenada_por_bang() {
        let b = de_conf(json!({ "searchers": {
            "zeta": { "url": "https://z/%s" },
            "alfa": { "url": "https://a/%s" },
            "mu":   { "url": "https://m/%s" }
        }}));
        assert_eq!(bangs(&b), vec!["alfa", "mu", "zeta"]);
    }

    // --- archivo real (desde_ruta) -----------------------------------------

    struct Temporal(std::path::PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            Self(
                std::env::temp_dir()
                    .join(format!("vasak-prism-web-{}-{nombre}", std::process::id())),
            )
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
    fn un_archivo_que_no_existe_deja_los_de_fabrica() {
        let t = Temporal::nueva("inexistente");
        assert_eq!(desde_ruta(&t.0), Buscadores::por_defecto());
    }

    #[test]
    fn una_ruta_que_es_un_directorio_deja_los_de_fabrica() {
        let t = Temporal::nueva("directorio");
        std::fs::create_dir(&t.0).unwrap();
        assert_eq!(desde_ruta(&t.0), Buscadores::por_defecto());
    }

    #[test]
    fn un_archivo_con_json_roto_deja_los_de_fabrica() {
        let t = Temporal::con_texto("json-roto", "{");
        assert_eq!(desde_ruta(&t.0), Buscadores::por_defecto());
    }

    #[test]
    fn un_archivo_con_launcher_web_que_no_es_objeto_deja_los_de_fabrica() {
        let t = Temporal::con_texto("web-no-objeto", r#"{"launcher":{"web":"hola"}}"#);
        assert_eq!(desde_ruta(&t.0), Buscadores::por_defecto());
    }

    #[test]
    fn un_archivo_sin_la_clave_deja_los_de_fabrica() {
        let t = Temporal::con_texto("sin-clave", r#"{"otra":1}"#);
        assert_eq!(desde_ruta(&t.0), Buscadores::por_defecto());
    }

    #[test]
    fn un_archivo_valido_aplica_buscadores_y_defecto() {
        let t = Temporal::con_texto(
            "valido",
            r#"{"launcher":{"web":{"default":"mapa","searchers":{"mapa":{"name":"Mapas","url":"https://m/%s/x"}}}}}"#,
        );
        let b = desde_ruta(&t.0);
        assert_eq!(bangs(&b), vec!["mapa"]);
        assert_eq!(buscar(&b, "a b")[0].id, "https://m/a%20b/x");
    }
}
