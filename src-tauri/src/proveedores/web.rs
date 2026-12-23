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
        self.buscador(&self.por_defecto)
            .unwrap_or(&self.lista[0])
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
        ("w", "Wikipedia", "https://es.wikipedia.org/w/index.php?search="),
        ("wen", "Wikipedia (en)", "https://en.wikipedia.org/w/index.php?search="),
        ("aur", "AUR", "https://aur.archlinux.org/packages?K="),
        ("arch", "Arch Wiki", "https://wiki.archlinux.org/index.php?search="),
        ("gh", "GitHub", "https://github.com/search?q="),
        ("crates", "crates.io", "https://crates.io/search?q="),
        ("docs", "docs.rs", "https://docs.rs/releases/search?query="),
        ("npm", "npm", "https://www.npmjs.com/search?q="),
        ("yt", "YouTube", "https://www.youtube.com/results?search_query="),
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
        let Some(campos) = valor.as_object() else {
            eprintln!("[vasak-prism] el buscador «{bang}» no es un objeto: lo salteo");
            continue;
        };
        let Some(url) = campos.get("url").and_then(|u| u.as_str()) else {
            eprintln!("[vasak-prism] el buscador «{bang}» no tiene una «url»: lo salteo");
            continue;
        };
        if url.trim().is_empty() {
            eprintln!("[vasak-prism] el buscador «{bang}» tiene la «url» vacía: lo salteo");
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
        .find(|b| b.bang == DEFECTO_DE_FABRICA)
        .map(|b| b.bang.clone())
        .unwrap_or_else(|| lista[0].bang.clone())
}

/// Codifica para meter en una URL.
///
/// A mano y no con una biblioteca: son veinte líneas y la alternativa es una
/// dependencia más en el arranque de un lanzador. Lo que no se toca es lo que
/// el estándar llama «sin reservar»; todo lo demás va en porcentaje, que es lo
/// seguro. Sin esto, buscar `a & b` corta la consulta en el `&` y el sitio
/// recibe otra cosa. El espacio va como `+`, que es lo que esperan los
/// buscadores en la parte de la consulta: por eso el marcador `%s` se pensó para
/// ir en la consulta de la URL y no en la ruta.
pub fn codificar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());

    for byte in texto.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                salida.push(*byte as char)
            }
            b' ' => salida.push('+'),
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
