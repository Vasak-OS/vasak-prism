//! Utilidades de desarrollo en el modo `=`.
//!
//! Lo mismo que la cuenta —una respuesta exacta a lo escrito, arriba de todo, y
//! Enter la copia—, pero para lo que un programador teclea todo el día y termina
//! yendo a buscar a una página: un UUID, el hash de un texto, pasar algo a
//! base64 y volver, el epoch de ahora, validar un JSON, una contraseña.
//!
//! # Cómo se dispara
//!
//! Sólo con `=` adelante, y sólo si lo primero es un **verbo** conocido
//! (`uuid`, `sha256`, `b64d`, `url`, `ts`, `json`, `pass`…). Así `=2+2` y `=3 m a cm`
//! siguen siendo la cuenta y la conversión de siempre: `calculo::resolver`
//! prueba esto primero, y si el verbo no es de acá sigue su camino.
//!
//! # Por qué la lógica va suelta
//!
//! Cada utilidad es una función pura —`uuid_v4`, `sha256_hex`, `base64_decode`,
//! `url_encode`, `epoch_a_fecha`, `json_procesar`, `generar_password`— separada del despacho
//! (`responder`). Es lo que deja probar un vector conocido de hash o el ida y
//! vuelta de base64 sin armar un `Resultado` ni mirar un icono. El azar
//! —`uuid_v4`, `generar_password`— sale de un RNG criptográfico del sistema
//! (`OsRng`), nunca de un PRNG sembrado, y el valor generado no se registra.

use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use rand::Rng;
use sha2::Digest;

use crate::catalogo::aplicacion::{Origen, Resultado};

/// Una utilidad es la respuesta exacta a lo que se escribió, así que va arriba
/// de cualquier aplicación. Cien es el techo de los puntajes de texto.
const PUNTAJE: f64 = 1000.0;

/// El icono de lo que se copia, por nombre del tema como todo lo demás.
const ICONO_OK: &str = "edit-copy";

/// El de una entrada que no se pudo interpretar (JSON o base64 roto).
const ICONO_ERROR: &str = "dialog-error";

/// La fila que contesta una utilidad, o `None` si lo escrito no era una.
///
/// `consulta` llega **sin** el `=` (lo sacó `calculo::resolver`). Si el primer
/// token no es un verbo de acá devuelve `None` y la consulta sigue su camino.
pub fn responder(consulta: &str) -> Option<Resultado> {
    let consulta = consulta.trim();
    let (verbo, arg) = match consulta.split_once(char::is_whitespace) {
        Some((verbo, arg)) => (verbo, arg.trim()),
        None => (consulta, ""),
    };

    match verbo.to_ascii_lowercase().as_str() {
        "uuid" => Some(copiable(uuid_v4(), "lanzador.copiar", None, ICONO_OK)),
        "sha256" => fila_hash(arg, hex_de::<sha2::Sha256>),
        "sha1" => fila_hash(arg, hex_de::<sha1::Sha1>),
        "md5" => fila_hash(arg, hex_de::<md5::Md5>),
        "base64" | "b64" => fila_base64_codificar(arg),
        "base64d" | "b64d" => Some(fila_base64_decodificar(arg)),
        "url" | "urlencode" => fila_url_codificar(arg),
        "urld" | "urldecode" => Some(fila_url_decodificar(arg)),
        "ts" | "timestamp" => Some(fila_timestamp(arg)),
        "json" => fila_json(arg),
        "pass" | "password" => Some(fila_password(arg)),
        _ => None,
    }
}

// --- Lógica pura -----------------------------------------------------------

/// Un UUID versión 4 (aleatorio), en minúsculas y con guiones.
pub fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// El hash de `texto` en hexadecimal, para el algoritmo `D`.
///
/// Genérico sobre el `Digest` de RustCrypto: los tres —SHA-256, SHA-1, MD5—
/// comparten la misma interfaz, así que la función es una sola y el verbo elige
/// el tipo.
pub fn hex_de<D: Digest>(texto: &str) -> String {
    let mut hasher = D::new();
    hasher.update(texto.as_bytes());
    a_hex(hasher.finalize().as_slice())
}

/// Atajos con nombre, para que las pruebas no tengan que nombrar el tipo.
pub fn sha256_hex(texto: &str) -> String {
    hex_de::<sha2::Sha256>(texto)
}
pub fn sha1_hex(texto: &str) -> String {
    hex_de::<sha1::Sha1>(texto)
}
pub fn md5_hex(texto: &str) -> String {
    hex_de::<md5::Md5>(texto)
}

/// Bytes a hexadecimal en minúsculas.
fn a_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut salida = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(salida, "{byte:02x}");
    }
    salida
}

/// `texto` codificado en base64 estándar (con relleno `=`).
pub fn base64_encode(texto: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(texto.as_bytes())
}

/// El texto detrás de un base64 estándar, o `Err` si no es base64 válido o lo
/// que decodifica no es texto UTF-8.
pub fn base64_decode(codificado: &str) -> Result<String, String> {
    use base64::Engine;
    // Se quitan los espacios internos que a veces trae un base64 pegado de otro
    // lado: el estándar no los lleva, y el motor estricto los rechazaría.
    let limpio: String = codificado.split_whitespace().collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(limpio.as_bytes())
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Los caracteres que **no** se codifican en una URL: letras y dígitos ASCII más
/// los «sin reservar» de RFC 3986 (`-`, `.`, `_`, `~`). Todo lo demás —espacios,
/// acentos, `/`, `?`, `&`…— va como `%XX`. Es el criterio de codificar un
/// *componente*, el que deja meter un texto cualquiera dentro de una URL.
const SIN_CODIFICAR: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// `texto` codificado para una URL (percent-encoding de componente).
pub fn url_encode(texto: &str) -> String {
    percent_encoding::utf8_percent_encode(texto, SIN_CODIFICAR).to_string()
}

/// El texto detrás de un percent-encoding, o `Err` si lo que decodifica no es
/// UTF-8. Las secuencias `%XX` mal formadas se dejan tal cual —como hace la
/// mayoría de los decodificadores de URL—: no son un error, sólo texto literal.
pub fn url_decode(codificado: &str) -> Result<String, String> {
    percent_encoding::percent_decode_str(codificado)
        .decode_utf8()
        .map(|cow| cow.into_owned())
        .map_err(|e| e.to_string())
}

/// El epoch (segundos) de ahora, en UTC.
pub fn ahora_epoch() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Un epoch (segundos) a fecha legible en UTC, o `None` si el número se va de
/// rango representable.
pub fn epoch_a_fecha(segundos: i64) -> Option<String> {
    chrono::DateTime::<chrono::Utc>::from_timestamp(segundos, 0)
        .map(|f| f.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

/// Una fecha a epoch (segundos). Acepta RFC 3339 (`2023-11-14T22:13:20Z`,
/// con desfase incluido), `Y-m-d H:M:S` y `Y-m-d` —estos dos entendidos como
/// UTC—. `None` si no parsea con ninguno.
///
/// El sufijo ` UTC` que agrega `epoch_a_fecha` se saca antes de parsear: así
/// mostrar un epoch como fecha, copiarlo y volver a pegarlo en `=ts` cierra el
/// círculo en vez de caer en «no es una fecha».
pub fn fecha_a_epoch(texto: &str) -> Option<i64> {
    let texto = texto.trim();
    let texto = texto.strip_suffix(" UTC").unwrap_or(texto).trim_end();

    if let Ok(con_zona) = chrono::DateTime::parse_from_rfc3339(texto) {
        return Some(con_zona.timestamp());
    }
    if let Ok(sin_zona) = chrono::NaiveDateTime::parse_from_str(texto, "%Y-%m-%d %H:%M:%S") {
        return Some(sin_zona.and_utc().timestamp());
    }
    if let Ok(dia) = chrono::NaiveDate::parse_from_str(texto, "%Y-%m-%d") {
        return Some(dia.and_hms_opt(0, 0, 0)?.and_utc().timestamp());
    }
    None
}

/// Un JSON a `(compacto, bonito)`, o `Err` con el mensaje del parseo si no es
/// JSON válido. El compacto es la forma normalizada en una línea —lo que se
/// muestra— y el bonito lo que se copia, con sangría de dos espacios.
pub fn json_procesar(texto: &str) -> Result<(String, String), String> {
    let valor: serde_json::Value = serde_json::from_str(texto).map_err(|e| e.to_string())?;
    let compacto = serde_json::to_string(&valor).map_err(|e| e.to_string())?;
    let bonito = serde_json::to_string_pretty(&valor).map_err(|e| e.to_string())?;
    Ok((compacto, bonito))
}

/// Qué clases de caracteres entran en una contraseña.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clases {
    pub minusculas: bool,
    pub mayusculas: bool,
    pub digitos: bool,
    pub simbolos: bool,
}

const MINUSCULAS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const MAYUSCULAS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITOS: &[u8] = b"0123456789";
// Un juego de símbolos sin comillas, barra ni espacio: los que más molestan al
// pegar una contraseña en una shell o un archivo de configuración.
const SIMBOLOS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

impl Clases {
    /// Las cuatro clases, que es lo de fábrica.
    pub fn todas() -> Self {
        Clases {
            minusculas: true,
            mayusculas: true,
            digitos: true,
            simbolos: true,
        }
    }

    /// Las clases pedidas por una especificación de letras: `l` minúsculas,
    /// `u` mayúsculas, `d` dígitos, `s` símbolos (sin distinguir mayúsculas).
    /// Si no nombra ninguna válida, caen las cuatro: pedir mal no deja sin nada.
    pub fn desde_spec(spec: &str) -> Self {
        let mut clases = Clases {
            minusculas: false,
            mayusculas: false,
            digitos: false,
            simbolos: false,
        };
        for letra in spec.chars() {
            match letra.to_ascii_lowercase() {
                'l' => clases.minusculas = true,
                'u' => clases.mayusculas = true,
                'd' => clases.digitos = true,
                's' => clases.simbolos = true,
                _ => {}
            }
        }
        if clases.grupos().is_empty() {
            Clases::todas()
        } else {
            clases
        }
    }

    /// Los juegos de caracteres de las clases activas.
    fn grupos(&self) -> Vec<&'static [u8]> {
        let mut grupos = Vec::new();
        if self.minusculas {
            grupos.push(MINUSCULAS);
        }
        if self.mayusculas {
            grupos.push(MAYUSCULAS);
        }
        if self.digitos {
            grupos.push(DIGITOS);
        }
        if self.simbolos {
            grupos.push(SIMBOLOS);
        }
        grupos
    }
}

/// Una contraseña de `longitud` caracteres de las clases pedidas, con al menos
/// uno de cada clase cuando el largo lo permite.
///
/// El azar sale de `OsRng`, que lee del sistema y es criptográficamente seguro;
/// no de un PRNG sembrado. Garantizar una de cada clase evita la contraseña que
/// «podía tener símbolos» y por azar no tiene ninguno.
pub fn generar_password(longitud: usize, clases: &Clases) -> String {
    let grupos = clases.grupos();
    if longitud == 0 || grupos.is_empty() {
        return String::new();
    }

    let mut rng = OsRng;
    let mut salida: Vec<u8> = Vec::with_capacity(longitud);

    // Uno de cada clase primero, hasta donde entre.
    for grupo in &grupos {
        if salida.len() == longitud {
            break;
        }
        salida.push(grupo[rng.gen_range(0..grupo.len())]);
    }

    // El resto, de cualquiera de las clases activas juntas.
    let todos: Vec<u8> = grupos.iter().flat_map(|g| g.iter().copied()).collect();
    while salida.len() < longitud {
        salida.push(todos[rng.gen_range(0..todos.len())]);
    }

    // Se mezcla: si no, los primeros caracteres serían siempre en el orden de
    // las clases, un patrón que no hace falta regalar.
    salida.shuffle(&mut rng);

    // Los juegos son ASCII, así que esto no puede fallar.
    String::from_utf8(salida).unwrap_or_default()
}

// --- Despacho a filas ------------------------------------------------------

/// Una fila que al elegirla copia `id`, con `titulo` arriba. La comparten todas
/// las utilidades: la respuesta exacta a lo que se escribió, y Enter la copia.
fn copiable(
    titulo: String,
    subtitulo: &str,
    subtitulo_dato: Option<String>,
    icono: &str,
) -> Resultado {
    Resultado {
        id: titulo.clone(),
        accion: None,
        titulo,
        subtitulo: Some(subtitulo.to_string()),
        subtitulo_dato,
        icono: Some(icono.to_string()),
        puntaje: PUNTAJE,
        // Reusa el origen de la cuenta: el front ya sabe que al elegirlo copia
        // el `id`. No hace falta un origen nuevo ni tocar la interfaz.
        origen: Origen::Calculo,
    }
}

/// Como `copiable`, pero copia algo distinto de lo que muestra (una fecha cuyo
/// epoch se copia, o al revés).
fn copiable_con_id(
    titulo: String,
    id: String,
    subtitulo: &str,
    subtitulo_dato: Option<String>,
    icono: &str,
) -> Resultado {
    Resultado {
        id,
        accion: None,
        titulo,
        subtitulo: Some(subtitulo.to_string()),
        subtitulo_dato,
        icono: Some(icono.to_string()),
        puntaje: PUNTAJE,
        origen: Origen::Calculo,
    }
}

/// La fila de un hash, o `None` si no hay texto que hashear: `=sha256 ` a secas
/// no contesta y la consulta sigue su camino.
fn fila_hash(arg: &str, hash: fn(&str) -> String) -> Option<Resultado> {
    if arg.is_empty() {
        return None;
    }
    Some(copiable(hash(arg), "lanzador.copiar", None, ICONO_OK))
}

fn fila_base64_codificar(arg: &str) -> Option<Resultado> {
    if arg.is_empty() {
        return None;
    }
    Some(copiable(
        base64_encode(arg),
        "lanzador.copiar",
        None,
        ICONO_OK,
    ))
}

fn fila_base64_decodificar(arg: &str) -> Resultado {
    match base64_decode(arg) {
        Ok(texto) => copiable(texto, "lanzador.copiar", None, ICONO_OK),
        // El error muestra la fila como inválida, pero copia el texto que se
        // escribió —no un mensaje en inglés—: es lo útil para corregirlo.
        Err(_) => copiable_con_id(
            arg.to_string(),
            arg.to_string(),
            "lanzador.base64Invalido",
            None,
            ICONO_ERROR,
        ),
    }
}

fn fila_url_codificar(arg: &str) -> Option<Resultado> {
    if arg.is_empty() {
        return None;
    }
    Some(copiable(url_encode(arg), "lanzador.copiar", None, ICONO_OK))
}

fn fila_url_decodificar(arg: &str) -> Resultado {
    match url_decode(arg) {
        Ok(texto) => copiable(texto, "lanzador.copiar", None, ICONO_OK),
        // Como el base64 roto: se marca inválida pero copia lo que se escribió
        // para poder corregirlo.
        Err(_) => copiable_con_id(
            arg.to_string(),
            arg.to_string(),
            "lanzador.urlInvalido",
            None,
            ICONO_ERROR,
        ),
    }
}

/// La fila del timestamp: sin argumento, el epoch de ahora; con un número, la
/// fecha de ese epoch; con una fecha, su epoch.
fn fila_timestamp(arg: &str) -> Resultado {
    if arg.is_empty() {
        let epoch = ahora_epoch();
        let fecha = epoch_a_fecha(epoch).unwrap_or_default();
        return copiable(
            epoch.to_string(),
            "lanzador.copiarDato",
            Some(fecha),
            ICONO_OK,
        );
    }

    // Un número es un epoch: se muestra su fecha y se copia la fecha.
    if let Ok(epoch) = arg.parse::<i64>() {
        if let Some(fecha) = epoch_a_fecha(epoch) {
            return copiable_con_id(
                fecha.clone(),
                fecha,
                "lanzador.copiarDato",
                Some(arg.to_string()),
                ICONO_OK,
            );
        }
    }

    // Si no, una fecha: se copia su epoch.
    if let Some(epoch) = fecha_a_epoch(arg) {
        let fecha = epoch_a_fecha(epoch).unwrap_or_default();
        return copiable_con_id(
            epoch.to_string(),
            epoch.to_string(),
            "lanzador.copiarDato",
            Some(fecha),
            ICONO_OK,
        );
    }

    // Ni epoch ni fecha reconocible: se muestra inválida sin copiar nada raro.
    copiable(arg.to_string(), "lanzador.tsInvalido", None, ICONO_ERROR)
}

/// La fila de un JSON: formateado si es válido, o el error si no.
fn fila_json(arg: &str) -> Option<Resultado> {
    if arg.is_empty() {
        return None;
    }
    Some(match json_procesar(arg) {
        Ok((compacto, bonito)) => {
            copiable_con_id(compacto, bonito, "lanzador.jsonValido", None, ICONO_OK)
        }
        // Inválido: se muestra lo que se escribió y el error en el subtítulo
        // («JSON inválido: …»), y Enter copia el texto de vuelta para corregirlo.
        Err(error) => copiable(
            arg.to_string(),
            "lanzador.jsonInvalido",
            Some(error),
            ICONO_ERROR,
        ),
    })
}

/// La fila de una contraseña. El argumento, en cualquier orden: un número es el
/// largo, el resto son las clases (`lud`, `s`…).
fn fila_password(arg: &str) -> Resultado {
    let mut longitud = 20usize;
    let mut spec: Option<&str> = None;
    for token in arg.split_whitespace() {
        if let Ok(n) = token.parse::<usize>() {
            longitud = n;
        } else {
            spec = Some(token);
        }
    }
    // Un tope para que un número enorme no pida una cadena absurda, y un piso de
    // uno: pedir cero caracteres no es pedir una contraseña.
    let longitud = longitud.clamp(1, 256);
    let clases = spec.map_or_else(Clases::todas, Clases::desde_spec);

    // Si el largo no alcanza para una de cada clase pedida, se marca la fila
    // inválida en vez de entregar en silencio una contraseña a la que le faltan
    // clases: `=pass 2 luds` no puede llevar las cuatro. El dispatcher es el que
    // decide esto; `generar_password` sigue siendo un bloque puro sin opinión.
    // Como las demás filas de error (base64/URL/JSON), lo que se copia es lo que
    // se escribió (`arg`), no el largo ya acotado, para poder corregirlo en el
    // lugar.
    let clases_pedidas = clases.grupos().len();
    if longitud < clases_pedidas {
        return copiable_con_id(
            longitud.to_string(),
            arg.to_string(),
            "lanzador.claveCorta",
            Some(clases_pedidas.to_string()),
            ICONO_ERROR,
        );
    }

    // La contraseña no se registra en ningún lado: sólo va a la fila que la
    // copia.
    copiable(
        generar_password(longitud, &clases),
        "lanzador.copiar",
        None,
        ICONO_OK,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn es_hex(texto: &str) -> bool {
        texto.chars().all(|c| c.is_ascii_hexdigit())
    }

    // --- Hashes ---

    #[test]
    fn sha256_de_abc_es_el_vector_conocido() {
        assert_eq!(
            sha256_hex("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn md5_de_abc_es_el_vector_conocido() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn sha1_de_abc_es_el_vector_conocido() {
        assert_eq!(sha1_hex("abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn el_hash_del_texto_vacio_esta_definido() {
        assert_eq!(
            sha256_hex(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(sha1_hex(""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    }

    #[test]
    fn el_hash_por_el_despacho_copia_el_hex_y_sin_texto_no_contesta() {
        let fila = responder("sha256 abc").expect("es un hash");
        assert_eq!(fila.titulo, sha256_hex("abc"));
        assert_eq!(fila.id, fila.titulo);
        assert!(responder("sha256").is_none());
        assert!(responder("md5   ").is_none());
    }

    // --- base64 ---

    #[test]
    fn base64_de_hola_es_el_vector_conocido() {
        assert_eq!(base64_encode("hola"), "aG9sYQ==");
    }

    #[test]
    fn base64_ida_y_vuelta_conserva_utf8_y_simbolos() {
        for texto in ["ñandú → €", "a/b+c=d?&%", "日本語 🚀", "línea1\nlínea2\t!"] {
            assert_eq!(base64_decode(&base64_encode(texto)).as_deref(), Ok(texto));
        }
    }

    #[test]
    fn base64_invalido_da_error() {
        assert!(base64_decode("***no es base64***").is_err());
        // Base64 válido cuyo contenido no es UTF-8.
        assert!(base64_decode("/w==").is_err());
    }

    #[test]
    fn los_alias_b64_y_b64d_contestan_igual_que_base64() {
        assert_eq!(responder("b64 hola").unwrap().titulo, "aG9sYQ==");
        assert_eq!(responder("base64 hola").unwrap().titulo, "aG9sYQ==");
        assert_eq!(responder("b64d aG9sYQ==").unwrap().titulo, "hola");
        assert_eq!(responder("base64d aG9sYQ==").unwrap().titulo, "hola");
    }

    #[test]
    fn un_base64_roto_por_el_despacho_marca_la_fila_invalida() {
        let fila = responder("b64d ***").expect("contesta igual");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.base64Invalido"));
        assert_eq!(fila.id, "***");
    }

    // --- URL ---

    #[test]
    fn url_encode_codifica_reservados_y_deja_los_no_reservados() {
        assert_eq!(url_encode("hola mundo"), "hola%20mundo");
        assert_eq!(url_encode("a/b"), "a%2Fb");
        assert_eq!(url_encode("a&b=c?d"), "a%26b%3Dc%3Fd");
        assert_eq!(url_encode("-._~"), "-._~");
        assert_eq!(url_encode("AZaz09"), "AZaz09");
        assert_eq!(url_encode("año"), "a%C3%B1o");
    }

    #[test]
    fn url_ida_y_vuelta_conserva_el_texto() {
        for texto in [
            "hola mundo",
            "canción ñandú",
            "a/b?c=d&e=f#g",
            "100% seguro + más",
            "日本語 🦀",
            "-._~",
        ] {
            assert_eq!(url_decode(&url_encode(texto)), Ok(texto.to_string()));
        }
    }

    #[test]
    fn url_decode_de_bytes_que_no_son_utf8_da_error() {
        assert!(url_decode("%FF").is_err());
        assert!(url_decode("%ff").is_err());
    }

    #[test]
    fn url_decode_deja_pasar_literal_un_porcentaje_mal_formado() {
        assert_eq!(url_decode("%zz"), Ok("%zz".to_string()));
        assert_eq!(url_decode("100%"), Ok("100%".to_string()));
    }

    #[test]
    fn el_despacho_de_url_codifica_y_urld_decodifica() {
        assert_eq!(responder("url hola mundo").unwrap().titulo, "hola%20mundo");
        assert_eq!(
            responder("urlencode hola mundo").unwrap().titulo,
            "hola%20mundo"
        );
        assert_eq!(responder("urld hola%20mundo").unwrap().titulo, "hola mundo");
        assert_eq!(
            responder("urldecode hola%20mundo").unwrap().titulo,
            "hola mundo"
        );
        let ida = responder("url canción ñ").unwrap().titulo;
        assert_eq!(
            responder(&format!("urld {ida}")).unwrap().titulo,
            "canción ñ"
        );
    }

    #[test]
    fn url_sin_argumento_no_contesta() {
        assert!(responder("url").is_none());
        assert!(responder("urlencode").is_none());
    }

    #[test]
    fn un_urld_con_bytes_invalidos_marca_la_fila_invalida_y_copia_lo_escrito() {
        let fila = responder("urld %FF").expect("urld siempre contesta");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.urlInvalido"));
        assert_eq!(fila.id, "%FF");
        assert_eq!(fila.titulo, "%FF");
    }

    // --- UUID ---

    #[test]
    fn el_uuid_tiene_forma_version_4_y_variante_correctas() {
        let uuid = uuid_v4();
        let grupos: Vec<&str> = uuid.split('-').collect();
        let largos: Vec<usize> = grupos.iter().map(|g| g.len()).collect();
        assert_eq!(largos, [8, 4, 4, 4, 12], "forma 8-4-4-4-12");
        assert!(grupos.iter().all(|g| es_hex(g)), "sólo hex");
        assert!(grupos[2].starts_with('4'), "versión 4");
        let variante = grupos[3].chars().next().unwrap();
        assert!("89ab".contains(variante), "variante RFC 4122");
    }

    #[test]
    fn dos_uuid_seguidos_son_distintos() {
        assert_ne!(uuid_v4(), uuid_v4());
    }

    // --- Timestamp ---

    #[test]
    fn el_epoch_cero_es_el_primero_de_enero_de_1970() {
        assert_eq!(epoch_a_fecha(0).as_deref(), Some("1970-01-01 00:00:00 UTC"));
    }

    #[test]
    fn epoch_y_fecha_van_y_vuelven() {
        for n in [0, 1, 86_399, 1_700_000_000, 4_102_444_800, -86_400] {
            let fecha = epoch_a_fecha(n).unwrap();
            assert_eq!(fecha_a_epoch(&fecha), Some(n), "fecha: {fecha}");
        }
    }

    #[test]
    fn una_fecha_rfc3339_se_lee_como_epoch() {
        assert_eq!(fecha_a_epoch("2023-11-14T22:13:20Z"), Some(1_700_000_000));
        // Con desfase: la misma instante, dos horas al este.
        assert_eq!(
            fecha_a_epoch("2023-11-15T00:13:20+02:00"),
            Some(1_700_000_000)
        );
        // Sólo el día: medianoche UTC.
        assert_eq!(fecha_a_epoch("1970-01-02"), Some(86_400));
    }

    #[test]
    fn una_fecha_basura_no_da_epoch() {
        assert_eq!(fecha_a_epoch("no es una fecha"), None);
        assert_eq!(fecha_a_epoch("2023-13-45"), None);
        assert_eq!(fecha_a_epoch(""), None);
    }

    #[test]
    fn un_epoch_fuera_de_rango_no_da_fecha() {
        assert_eq!(epoch_a_fecha(i64::MAX), None);
        assert_eq!(epoch_a_fecha(i64::MIN), None);
    }

    #[test]
    fn el_epoch_de_ahora_es_razonable() {
        // Posterior a 2023-11-14: si devolviera 0 o un valor fijo, falla.
        assert!(ahora_epoch() > 1_700_000_000);
    }

    #[test]
    fn ts_por_el_despacho_cubre_ahora_epoch_y_fecha() {
        let ahora = responder("ts").unwrap();
        assert!(ahora.titulo.parse::<i64>().unwrap() > 1_700_000_000);

        let fecha = responder("ts 1700000000").unwrap();
        assert_eq!(fecha.titulo, "2023-11-14 22:13:20 UTC");
        assert_eq!(fecha.id, "2023-11-14 22:13:20 UTC");

        let epoch = responder("ts 2023-11-14T22:13:20Z").unwrap();
        assert_eq!(epoch.titulo, "1700000000");
        assert_eq!(epoch.id, "1700000000");

        // Lo que se copia de una fila se puede pegar de vuelta.
        let vuelta = responder("ts 2023-11-14 22:13:20 UTC").unwrap();
        assert_eq!(vuelta.titulo, "1700000000");

        let basura = responder("ts blah").unwrap();
        assert_eq!(basura.subtitulo.as_deref(), Some("lanzador.tsInvalido"));
    }

    // --- JSON ---

    #[test]
    fn un_json_valido_da_compacto_en_una_linea_y_bonito_con_sangria() {
        let (compacto, bonito) = json_procesar(r#"{ "a" : 1, "b": [true, null] }"#).unwrap();
        assert_eq!(compacto, r#"{"a":1,"b":[true,null]}"#);
        assert!(!compacto.contains('\n'));
        assert!(bonito.contains('\n'));
        assert!(bonito.contains("\n  \"a\": 1"), "sangría de dos: {bonito}");
        assert_eq!(json_procesar(r#"{"a":1}"#).unwrap().0, r#"{"a":1}"#);
    }

    #[test]
    fn un_json_invalido_da_error() {
        assert!(json_procesar("{bad").is_err());
        assert!(json_procesar("").is_err());
    }

    #[test]
    fn json_por_el_despacho_muestra_compacto_y_copia_el_bonito() {
        let fila = responder(r#"json {"a":1}"#).unwrap();
        assert_eq!(fila.titulo, r#"{"a":1}"#);
        assert!(fila.id.contains('\n'));
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.jsonValido"));
        assert!(responder("json").is_none());
    }

    #[test]
    fn json_invalido_por_el_despacho_lleva_el_subtitulo_de_error() {
        let fila = responder("json {bad").expect("contesta igual");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.jsonInvalido"));
        assert!(fila.subtitulo_dato.is_some(), "lleva el mensaje del parseo");
        assert_eq!(fila.id, "{bad");
    }

    // --- Contraseñas ---

    #[test]
    fn la_password_tiene_el_largo_pedido() {
        for n in [1, 4, 20, 64, 256] {
            assert_eq!(generar_password(n, &Clases::todas()).chars().count(), n);
        }
    }

    #[test]
    fn la_password_usa_solo_las_clases_pedidas() {
        let digitos = generar_password(100, &Clases::desde_spec("d"));
        assert!(digitos.chars().all(|c| c.is_ascii_digit()), "sólo dígitos");

        let letras = generar_password(100, &Clases::desde_spec("lu"));
        assert!(
            letras.chars().all(|c| c.is_ascii_alphabetic()),
            "sólo letras"
        );
        assert!(letras.chars().any(|c| c.is_ascii_lowercase()));
        assert!(letras.chars().any(|c| c.is_ascii_uppercase()));

        let simbolos = generar_password(100, &Clases::desde_spec("S"));
        assert!(
            simbolos.bytes().all(|b| SIMBOLOS.contains(&b)),
            "sólo símbolos"
        );
    }

    #[test]
    fn con_todas_las_clases_aparece_al_menos_una_de_cada_una() {
        for _ in 0..200 {
            let p = generar_password(4, &Clases::todas());
            assert!(p.chars().any(|c| c.is_ascii_lowercase()), "falta minúscula");
            assert!(p.chars().any(|c| c.is_ascii_uppercase()), "falta mayúscula");
            assert!(p.chars().any(|c| c.is_ascii_digit()), "falta dígito");
            assert!(p.bytes().any(|b| SIMBOLOS.contains(&b)), "falta símbolo");
        }
    }

    #[test]
    fn una_spec_vacia_o_sin_letras_validas_cae_a_las_cuatro_clases() {
        assert_eq!(Clases::desde_spec(""), Clases::todas());
        assert_eq!(Clases::desde_spec("xyz9"), Clases::todas());
        let solo_digitos = Clases::desde_spec("d");
        assert!(solo_digitos.digitos);
        assert!(!solo_digitos.minusculas && !solo_digitos.mayusculas && !solo_digitos.simbolos);
    }

    #[test]
    fn dos_passwords_seguidas_son_distintas() {
        let c = Clases::todas();
        assert_ne!(generar_password(32, &c), generar_password(32, &c));
    }

    #[test]
    fn pass_por_el_despacho_usa_el_largo_de_fabrica_y_acota_los_extremos() {
        assert_eq!(responder("pass").unwrap().titulo.chars().count(), 20);
        assert_eq!(responder("pass 12").unwrap().titulo.chars().count(), 12);
        // 0 se acota a 1, que no alcanza para las cuatro clases por defecto: la
        // fila es de error (`claveCorta`), no una contraseña incompleta.
        let cero = responder("pass 0").unwrap();
        assert_eq!(cero.subtitulo.as_deref(), Some("lanzador.claveCorta"));
        assert_eq!(cero.titulo, "1");
        // Lo que se copia es lo escrito, no el largo acotado.
        assert_eq!(cero.id, "0");
        assert_eq!(responder("pass 9999").unwrap().titulo.chars().count(), 256);
        let digitos = responder("password 8 d").unwrap().titulo;
        assert_eq!(digitos.chars().count(), 8);
        assert!(digitos.chars().all(|c| c.is_ascii_digit()));
        // Las clases pueden ir antes del largo.
        assert!(responder("pass d 8")
            .unwrap()
            .titulo
            .chars()
            .all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn una_password_mas_corta_que_las_clases_pedidas_se_rechaza() {
        let fila = responder("pass 2 luds").unwrap();
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.claveCorta"));
        assert_eq!(fila.subtitulo_dato, Some("4".to_string()));
        assert_eq!(fila.titulo, "2");
        assert_eq!(fila.id, "2 luds");
    }

    #[test]
    fn una_password_justa_para_las_clases_pedidas_es_valida() {
        let fila = responder("pass 4 luds").unwrap();
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.copiar"));
        assert_eq!(fila.titulo.chars().count(), 4);
        assert!(fila.titulo.chars().any(|c| c.is_ascii_lowercase()));
        assert!(fila.titulo.chars().any(|c| c.is_ascii_uppercase()));
        assert!(fila.titulo.chars().any(|c| c.is_ascii_digit()));
        assert!(fila.titulo.chars().any(|c| !c.is_ascii_alphanumeric()));

        let uno = responder("pass 1 d").unwrap();
        assert_eq!(uno.subtitulo.as_deref(), Some("lanzador.copiar"));
        assert_eq!(uno.titulo.chars().count(), 1);
        assert!(uno.titulo.chars().all(|c| c.is_ascii_digit()));
    }

    // --- Despacho ---

    #[test]
    fn el_despacho_de_uuid_copia_el_valor_con_origen_calculo() {
        let fila = responder("uuid").expect("uuid es un verbo");
        assert_eq!(fila.origen, Origen::Calculo);
        assert_eq!(fila.titulo, fila.id);
        assert_eq!(fila.titulo.len(), 36);
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.copiar"));
    }

    #[test]
    fn un_verbo_desconocido_no_contesta() {
        assert!(responder("noexiste").is_none());
        assert!(responder("noexiste abc").is_none());
        assert!(responder("").is_none());
    }

    #[test]
    fn el_verbo_no_distingue_mayusculas() {
        assert!(responder("UUID").is_some());
        assert_eq!(responder("SHA256 abc").unwrap().titulo, sha256_hex("abc"));
    }
}
