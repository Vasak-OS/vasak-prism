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
//! (`uuid`, `sha256`, `b64d`, `ts`, `json`, `pass`…). Así `=2+2` y `=3 m a cm`
//! siguen siendo la cuenta y la conversión de siempre: `calculo::resolver`
//! prueba esto primero, y si el verbo no es de acá sigue su camino.
//!
//! # Por qué la lógica va suelta
//!
//! Cada utilidad es una función pura —`uuid_v4`, `sha256_hex`, `base64_decode`,
//! `epoch_a_fecha`, `json_procesar`, `generar_password`— separada del despacho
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

    // La contraseña no se registra en ningún lado: sólo va a la fila que la
    // copia.
    copiable(
        generar_password(longitud, &clases),
        "lanzador.copiar",
        None,
        ICONO_OK,
    )
}
