//! Zonas horarias en el modo `=`.
//!
//! Dos preguntas, la misma que uno le haría a otra persona: «¿qué hora es ahora
//! en Tokio?» y «si son las 3 de la tarde en Tokio, ¿qué hora es en Londres?».
//! Se escriben como se dicen —«=ahora en tokyo», «=3pm tokyo a londres»,
//! «=15:00 UTC a EST»— y la respuesta está arriba de todo, con Enter copiando la
//! hora al portapapeles, igual que una cuenta.
//!
//! # Nada espera nada
//!
//! Las reglas de cambio de hora de cada zona —el horario de verano incluido— van
//! embebidas en `chrono-tz`, así que una conversión se resuelve en memoria sin
//! tocar la red ni el disco. Es lo que separa esto de la moneda: una zona no
//! cambia de un día para el otro, y lo que cambia —cuándo empieza el horario de
//! verano— ya está en la tabla.
//!
//! # La zona local sale del sistema
//!
//! Cuando la consulta no nombra una de las dos zonas, la que falta es la del
//! sistema: la misma que usa el reloj del escritorio. No hay una preferencia de
//! «zona de casa» que configurar —sería una cosa más que mantener y otro lugar
//! donde equivocarse—; si el sistema está bien puesto, esto está bien puesto.
//!
//! # Por qué el reloj entra por argumento
//!
//! `resolver` recibe el instante y la zona local en vez de leerlos: es lo que
//! hace que la conversión se pueda probar —el horario de verano de una fecha de
//! julio, el día que cambia al cruzar el meridiano— sin depender de qué hora es
//! cuando corren las pruebas.

use chrono::{DateTime, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

use crate::catalogo::aplicacion::{Origen, Resultado};

/// Igual que una cuenta: es la respuesta exacta a lo que se escribió.
const PUNTAJE: f64 = 1000.0;

/// El icono, por nombre del tema como todos los demás.
const ICONO: &str = "clock";

/// Las palabras que unen «3pm tokyo **a** londres» o «ahora **en** tokyo».
///
/// Las mismas que en las unidades: no hace falta «=» acá porque la hora no se
/// escribe pegada al enlace como sí pasa con la moneda.
const ENLACES: &[&str] = &["a", "en", "to", "in"];

/// Qué hora se pidió.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hora {
    /// «ahora» / «now»: el instante actual.
    Ahora,
    /// Una hora de reloj: «3pm», «15:00».
    Reloj(NaiveTime),
}

/// A qué zona se muestra el resultado, para rotularlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destino {
    /// Una zona que se nombró: se muestra su nombre.
    Zona(String),
    /// La zona del sistema, cuando la consulta no nombró el destino.
    Local,
}

/// Una consulta de hora ya resuelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resuelta {
    /// La hora en el destino, «HH:MM» en 24 horas.
    pub hora: String,
    /// Cuántos días tiene el destino respecto del origen: 0 el mismo día, +1 el
    /// siguiente, -1 el anterior. Sin esto, «las 02:00» de Tokio vistas desde
    /// acá parecen de hoy cuando son de mañana, que es la mitad de la respuesta.
    pub dia: i64,
    /// A qué zona corresponde la hora, para el rótulo.
    pub destino: Destino,
}

/// Cada zona que se puede nombrar, con cómo se escribe y cómo se muestra.
struct Zona {
    /// Las formas en que se la puede escribir, en minúsculas. Ciudad, país y
    /// abreviatura: lo que uno pondría, no la notación IANA.
    alias: &'static [&'static str],
    /// Cómo se muestra en el rótulo.
    nombre: &'static str,
    tz: Tz,
}

/// Las zonas que se reconocen por nombre.
///
/// Una lista a mano y no las cientos de IANA: así «real» o «lima» no se leen
/// como zonas por accidente, y los nombres son los de acá —«Buenos Aires»,
/// «pesos» no, pero sí «nueva york»— no los de la base de datos. Lo que no esté
/// en la lista todavía se puede escribir en notación IANA (`Asia/Tokyo`), que es
/// la salida de escape para cualquier zona del mundo.
const ZONAS: &[Zona] = &[
    Zona {
        alias: &["utc", "gmt", "zulu"],
        nombre: "UTC",
        tz: Tz::UTC,
    },
    Zona {
        alias: &["buenos aires", "argentina", "baires", "bsas", "caba"],
        nombre: "Buenos Aires",
        tz: Tz::America__Argentina__Buenos_Aires,
    },
    Zona {
        alias: &["montevideo", "uruguay"],
        nombre: "Montevideo",
        tz: Tz::America__Montevideo,
    },
    Zona {
        alias: &["santiago", "chile"],
        nombre: "Santiago",
        tz: Tz::America__Santiago,
    },
    Zona {
        alias: &["sao paulo", "san pablo", "brasil", "brasilia", "brazil"],
        nombre: "São Paulo",
        tz: Tz::America__Sao_Paulo,
    },
    Zona {
        alias: &["lima", "peru"],
        nombre: "Lima",
        tz: Tz::America__Lima,
    },
    Zona {
        alias: &["bogota", "colombia"],
        nombre: "Bogotá",
        tz: Tz::America__Bogota,
    },
    Zona {
        alias: &["mexico", "cdmx", "ciudad de mexico"],
        nombre: "Ciudad de México",
        tz: Tz::America__Mexico_City,
    },
    Zona {
        alias: &["nueva york", "new york", "ny", "nyc", "est", "edt"],
        nombre: "Nueva York",
        tz: Tz::America__New_York,
    },
    Zona {
        alias: &["los angeles", "california", "pst", "pdt"],
        nombre: "Los Ángeles",
        tz: Tz::America__Los_Angeles,
    },
    Zona {
        alias: &["chicago", "cst", "cdt"],
        nombre: "Chicago",
        tz: Tz::America__Chicago,
    },
    Zona {
        alias: &["madrid", "espana", "españa", "spain"],
        nombre: "Madrid",
        tz: Tz::Europe__Madrid,
    },
    Zona {
        alias: &["londres", "london", "uk", "reino unido"],
        nombre: "Londres",
        tz: Tz::Europe__London,
    },
    Zona {
        alias: &["paris", "francia", "france"],
        nombre: "París",
        tz: Tz::Europe__Paris,
    },
    Zona {
        alias: &["berlin", "alemania", "germany"],
        nombre: "Berlín",
        tz: Tz::Europe__Berlin,
    },
    Zona {
        alias: &["roma", "rome", "italia", "italy"],
        nombre: "Roma",
        tz: Tz::Europe__Rome,
    },
    Zona {
        alias: &["lisboa", "lisbon", "portugal"],
        nombre: "Lisboa",
        tz: Tz::Europe__Lisbon,
    },
    Zona {
        alias: &["moscu", "moscú", "moscow", "rusia", "russia"],
        nombre: "Moscú",
        tz: Tz::Europe__Moscow,
    },
    Zona {
        alias: &["tokio", "tokyo", "japon", "japón", "japan", "jst"],
        nombre: "Tokio",
        tz: Tz::Asia__Tokyo,
    },
    Zona {
        alias: &["pekin", "pekín", "beijing", "shanghai", "shanghái", "china"],
        nombre: "Pekín",
        tz: Tz::Asia__Shanghai,
    },
    Zona {
        alias: &["hong kong", "hongkong"],
        nombre: "Hong Kong",
        tz: Tz::Asia__Hong_Kong,
    },
    Zona {
        alias: &["india", "delhi", "nueva delhi", "mumbai", "ist"],
        nombre: "India",
        tz: Tz::Asia__Kolkata,
    },
    Zona {
        alias: &["dubai", "dubái", "emiratos"],
        nombre: "Dubái",
        tz: Tz::Asia__Dubai,
    },
    Zona {
        alias: &["singapur", "singapore"],
        nombre: "Singapur",
        tz: Tz::Asia__Singapore,
    },
    Zona {
        alias: &["sidney", "sydney", "australia"],
        nombre: "Sídney",
        tz: Tz::Australia__Sydney,
    },
];

/// La zona que se escribió, o nada si eso no es una zona.
///
/// Primero la tabla de nombres de acá; si no, la notación IANA, que es la
/// salida para cualquier zona que la tabla no tenga. El nombre que se muestra es
/// el de la tabla o, para una IANA cruda, ella misma.
fn zona(nombre: &str) -> Option<(Tz, String)> {
    let limpio = nombre.trim();
    let minuscula = limpio.to_lowercase();

    if let Some(z) = ZONAS
        .iter()
        .find(|z| z.alias.iter().any(|a| *a == minuscula))
    {
        return Some((z.tz, z.nombre.to_string()));
    }

    // `Asia/Tokyo`, `America/Argentina/Buenos_Aires`: lo que la tabla no nombra.
    limpio.parse::<Tz>().ok().map(|tz| (tz, limpio.to_string()))
}

/// Lee una hora de reloj de un solo token: «3pm», «3:30pm», «15:00», «15».
///
/// Sin am/pm se lee en 24 horas, que es como se escribe acá. Con am/pm se
/// respeta la vuelta de las 12: «12am» es medianoche y «12pm» es mediodía, que
/// es donde todo el mundo se equivoca.
fn reloj_token(token: &str) -> Option<NaiveTime> {
    let token = token.trim().to_lowercase();

    let (cuerpo, tarde) = if let Some(c) = token.strip_suffix("am") {
        (c, Some(false))
    } else if let Some(c) = token.strip_suffix("pm") {
        (c, Some(true))
    } else {
        (token.as_str(), None)
    };
    let cuerpo = cuerpo.trim();
    if cuerpo.is_empty() {
        return None;
    }

    let (hora, minuto) = match cuerpo.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None => (cuerpo.parse::<u32>().ok()?, 0),
    };
    if minuto >= 60 {
        return None;
    }

    let hora = match tarde {
        // pm: 12pm es mediodía, 1–11pm suman doce. «13pm» no existe.
        Some(true) => match hora {
            12 => 12,
            1..=11 => hora + 12,
            _ => return None,
        },
        // am: 12am es medianoche, 1–11am quedan igual.
        Some(false) => match hora {
            12 => 0,
            1..=11 => hora,
            _ => return None,
        },
        // Sin sufijo, 24 horas.
        None => hora,
    };

    NaiveTime::from_hms_opt(hora, minuto, 0)
}

/// Lee la hora del principio de la consulta y dice cuántos tokens ocupó.
///
/// «ahora»/«now», un nombre de hora redonda, o un token de reloj; y si no, dos
/// tokens para «3 pm», que es como mucha gente separa el am/pm.
fn leer_hora(tokens: &[&str]) -> Option<(Hora, usize)> {
    let primero = tokens.first()?.to_lowercase();

    match primero.as_str() {
        "ahora" | "now" => return Some((Hora::Ahora, 1)),
        "mediodia" | "mediodía" | "noon" => {
            return Some((Hora::Reloj(NaiveTime::from_hms_opt(12, 0, 0)?), 1))
        }
        "medianoche" | "midnight" => {
            return Some((Hora::Reloj(NaiveTime::from_hms_opt(0, 0, 0)?), 1))
        }
        _ => {}
    }

    // «3 pm»: la hora y el am/pm en dos tokens. Se prueba antes que el token
    // solo porque «3» ya es una hora válida de 24 horas —las tres de la
    // mañana— y sin esto «3 pm tokyo» leería «3» y dejaría «pm» tirado.
    if let Some(segundo) = tokens.get(1) {
        let segundo = segundo.to_lowercase();
        if (segundo == "am" || segundo == "pm") && reloj_token(&primero).is_some() {
            if let Some(t) = reloj_token(&format!("{primero}{segundo}")) {
                return Some((Hora::Reloj(t), 2));
            }
        }
    }

    if let Some(t) = reloj_token(&primero) {
        return Some((Hora::Reloj(t), 1));
    }

    None
}

/// La fecha de hoy en una zona, a partir del instante actual.
fn hoy_en(ahora: DateTime<Utc>, zona: Tz) -> chrono::NaiveDate {
    ahora.with_timezone(&zona).date_naive()
}

/// Arma el instante de una hora de reloj en una zona, el día `fecha`.
///
/// El horario de verano abre dos agujeros: la madrugada en que el reloj salta
/// —esa hora no existe— y la madrugada en que se atrasa —esa hora pasa dos
/// veces—. Se toma la primera ocurrencia; para la hora que no existe no hay
/// ninguna y la consulta no da fila, que es mejor que inventar una.
fn instante(fecha: chrono::NaiveDate, hora: NaiveTime, zona: Tz) -> Option<DateTime<Tz>> {
    zona.from_local_datetime(&fecha.and_time(hora)).earliest()
}

/// «HH:MM» en 24 horas.
fn formatear(hora: &DateTime<Tz>) -> String {
    format!("{:02}:{:02}", hora.hour(), hora.minute())
}

/// Resuelve una consulta de zona horaria.
///
/// `None` en cuanto algo no encaja —no hay hora, no se reconoce una zona—: no es
/// una consulta de hora y tiene que seguir su camino. La zona sin forzar sólo
/// contesta si se nombró una zona; «ahora» a secas pide el `=`, porque sin él
/// sería una palabra que alguien podría estar buscando.
pub fn resolver(
    consulta: &str,
    forzada: bool,
    ahora: DateTime<Utc>,
    zona_local: Tz,
) -> Option<Resuelta> {
    let tokens: Vec<&str> = consulta.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    // El enlace parte la consulta: lo de la derecha es el destino. Se busca
    // desde el final, igual que en las unidades y la moneda.
    let corte = tokens
        .iter()
        .rposition(|t| ENLACES.contains(&t.to_lowercase().as_str()));

    let (hora, origen, tz_destino, rotulo) = if let Some(corte) = corte {
        // «3pm tokyo a londres» / «ahora en tokyo».
        let derecha = &tokens[corte + 1..];
        if derecha.is_empty() {
            return None;
        }
        let (tz_destino, nombre_destino) = zona(&derecha.join(" "))?;

        let izquierda = &tokens[..corte];
        let (hora, consumidos) = leer_hora(izquierda)?;

        // Lo que queda entre la hora y el enlace es la zona de origen; si no hay
        // nada, el origen es la zona del sistema.
        let origen_tokens = &izquierda[consumidos..];
        let tz_origen = if origen_tokens.is_empty() {
            zona_local
        } else {
            zona(&origen_tokens.join(" "))?.0
        };

        (hora, tz_origen, tz_destino, Destino::Zona(nombre_destino))
    } else {
        // Sin enlace: «3pm tokyo» (esa hora de Tokio, acá) o «=ahora».
        let (hora, consumidos) = leer_hora(&tokens)?;
        let resto = &tokens[consumidos..];

        if resto.is_empty() {
            // Una hora sola sin zona no es una conversión. «ahora» sí, pero sólo
            // forzada: sin el `=` es una palabra que podría estar buscándose.
            if hora == Hora::Ahora && forzada {
                (hora, zona_local, zona_local, Destino::Local)
            } else {
                return None;
            }
        } else {
            let (tz_nombrado, nombre) = zona(&resto.join(" "))?;
            // «ahora tokyo»: el instante no depende del origen, así que la zona
            // nombrada es el **destino** —qué hora es ahí ahora—. «3pm tokyo» es
            // distinto: esa hora es de Tokio y se muestra en la zona local.
            match hora {
                Hora::Ahora => (hora, zona_local, tz_nombrado, Destino::Zona(nombre)),
                Hora::Reloj(_) => (hora, tz_nombrado, zona_local, Destino::Local),
            }
        }
    };

    let (momento_destino, dia) = match hora {
        Hora::Ahora => {
            let destino = ahora.with_timezone(&tz_destino);
            // El día de diferencia es respecto del origen, igual que para una
            // hora de reloj. Con el origen sin nombrar —el caso de siempre— el
            // origen es la zona local, así que esto no cambia «ahora en tokyo».
            let dia = (destino.date_naive() - hoy_en(ahora, origen)).num_days();
            (destino, dia)
        }
        Hora::Reloj(reloj) => {
            let hoy_origen = hoy_en(ahora, origen);
            let momento_origen = instante(hoy_origen, reloj, origen)?;
            let destino = momento_origen.with_timezone(&tz_destino);
            let dia = (destino.date_naive() - hoy_origen).num_days();
            (destino, dia)
        }
    };

    Some(Resuelta {
        hora: formatear(&momento_destino),
        dia,
        destino: rotulo,
    })
}

/// La consulta de hora como una fila de la lista.
///
/// Toma el reloj y la zona local del sistema y delega todo lo que se puede
/// equivocar en `fila_con`, que los recibe por argumento.
pub fn fila(consulta: &str, forzada: bool) -> Option<Resultado> {
    fila_con(consulta, forzada, Utc::now(), zona_del_sistema())
}

/// Como `fila`, con el reloj y la zona local por argumento.
///
/// La zona local es `Option` para poder probar el caso en que el sistema no
/// tiene zona puesta: entonces es `None`, la consulta no contesta y sigue su
/// camino, en vez de mostrar la hora de UTC rotulada como «hora local».
fn fila_con(
    consulta: &str,
    forzada: bool,
    ahora: DateTime<Utc>,
    zona_local: Option<Tz>,
) -> Option<Resultado> {
    let resuelta = resolver(consulta, forzada, ahora, zona_local?)?;
    Some(en_fila(resuelta))
}

/// La zona IANA del sistema, o nada si no se puede averiguar.
///
/// `iana-time-zone` lee la zona del sistema —el enlace de `/etc/localtime` y
/// sus respaldos—, la misma que mira el reloj del escritorio. Si no se puede
/// determinar se devuelve `None` y la consulta no contesta: mostrar la hora de
/// UTC bajo el rótulo «hora local» sería una respuesta equivocada disfrazada de
/// buena, justo lo que el resto del proveedor evita. Una consulta que nombra las
/// dos zonas tampoco necesita la local, pero sin ella se deja pasar igual: el
/// caso es una instalación sin zona puesta, raro y mejor callado que a medias.
fn zona_del_sistema() -> Option<Tz> {
    iana_time_zone::get_timezone()
        .ok()
        .and_then(|nombre| nombre.parse::<Tz>().ok())
}

/// Arma la fila a partir de lo resuelto. Aparte para poder probarla sin reloj.
fn en_fila(resuelta: Resuelta) -> Resultado {
    // El día relativo va en el título, pegado a la hora: «02:00 (+1)» es mañana,
    // «23:00 (-1)» es ayer. Lo que se copia es la hora sola, que es lo que se
    // pega en un campo.
    let titulo = match resuelta.dia {
        0 => resuelta.hora.clone(),
        d if d > 0 => format!("{} (+{d})", resuelta.hora),
        d => format!("{} ({d})", resuelta.hora),
    };

    let (subtitulo, subtitulo_dato) = match resuelta.destino {
        Destino::Zona(nombre) => (Some("lanzador.horaEn".to_string()), Some(nombre)),
        Destino::Local => (Some("lanzador.horaLocal".to_string()), None),
    };

    Resultado {
        id: resuelta.hora,
        accion: None,
        titulo,
        subtitulo,
        subtitulo_dato,
        icono: Some(ICONO.to_string()),
        puntaje: PUNTAJE,
        origen: Origen::Calculo,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogo::aplicacion::Origen;

    /// Un instante fijo en UTC: las pruebas no dependen del reloj real.
    fn utc(anio: i32, mes: u32, dia: u32, hora: u32, minuto: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(anio, mes, dia, hora, minuto, 0)
            .unwrap()
    }

    /// Mediodía UTC de un día de verano del hemisferio norte (Londres en BST,
    /// Nueva York en EDT).
    fn verano() -> DateTime<Utc> {
        utc(2026, 7, 15, 12, 0)
    }

    /// Mediodía UTC de un día de invierno del hemisferio norte (Londres en GMT,
    /// Nueva York en EST).
    fn invierno() -> DateTime<Utc> {
        utc(2026, 1, 15, 12, 0)
    }

    /// Resuelve contra la zona local UTC, que hace las cuentas fáciles de leer.
    fn r(consulta: &str, forzada: bool, ahora: DateTime<Utc>) -> Option<Resuelta> {
        resolver(consulta, forzada, ahora, Tz::UTC)
    }

    fn hora_de(consulta: &str, ahora: DateTime<Utc>) -> (String, i64) {
        let resuelta = r(consulta, false, ahora)
            .unwrap_or_else(|| panic!("«{consulta}» debería ser una consulta de hora"));
        (resuelta.hora, resuelta.dia)
    }

    fn zona_de(nombre: &str) -> Option<(Tz, String)> {
        zona(nombre)
    }

    // ---- Zonas ----------------------------------------------------------

    #[test]
    fn una_ciudad_se_reconoce_con_su_nombre_para_mostrar() {
        assert_eq!(
            zona_de("tokyo"),
            Some((Tz::Asia__Tokyo, "Tokio".to_string()))
        );
        assert_eq!(
            zona_de("londres"),
            Some((Tz::Europe__London, "Londres".to_string()))
        );
    }

    #[test]
    fn un_pais_y_una_abreviatura_llevan_a_la_misma_zona_que_la_ciudad() {
        assert_eq!(zona_de("japon").unwrap().0, Tz::Asia__Tokyo);
        assert_eq!(zona_de("jst").unwrap().0, Tz::Asia__Tokyo);
        assert_eq!(zona_de("est").unwrap().0, Tz::America__New_York);
        assert_eq!(
            zona_de("argentina").unwrap().0,
            zona_de("baires").unwrap().0
        );
    }

    #[test]
    fn la_zona_no_distingue_mayusculas() {
        assert_eq!(zona_de("TOKYO").unwrap().0, Tz::Asia__Tokyo);
        assert_eq!(zona_de("Utc").unwrap().0, Tz::UTC);
        assert_eq!(zona_de("  Londres ").unwrap().0, Tz::Europe__London);
    }

    #[test]
    fn una_zona_de_varias_palabras_se_reconoce() {
        assert_eq!(zona_de("nueva york").unwrap().0, Tz::America__New_York);
        assert_eq!(zona_de("san pablo").unwrap().0, Tz::America__Sao_Paulo);
        assert_eq!(
            zona_de("buenos aires").unwrap().0,
            Tz::America__Argentina__Buenos_Aires
        );
    }

    #[test]
    fn la_notacion_iana_cruda_es_la_salida_de_escape() {
        assert_eq!(
            zona_de("Asia/Tokyo"),
            Some((Tz::Asia__Tokyo, "Asia/Tokyo".to_string()))
        );
        // Una zona que la tabla no nombra igual se puede escribir.
        assert_eq!(
            zona_de("Africa/Cairo"),
            Some((Tz::Africa__Cairo, "Africa/Cairo".to_string()))
        );
    }

    #[test]
    fn lo_que_no_es_una_zona_no_se_reconoce() {
        assert_eq!(zona_de("narnia"), None);
        assert_eq!(zona_de(""), None);
        assert_eq!(zona_de("Mars/Olympus"), None);
        // Palabras sueltas que podrían ser una moneda no se leen como zona.
        assert_eq!(zona_de("eur"), None);
        assert_eq!(zona_de("real"), None);
    }

    // ---- Lectura de la hora ----------------------------------------------

    fn reloj(h: u32, m: u32) -> Hora {
        Hora::Reloj(NaiveTime::from_hms_opt(h, m, 0).unwrap())
    }

    #[test]
    fn las_palabras_de_hora_se_leen_en_los_dos_idiomas() {
        assert_eq!(leer_hora(&["ahora"]), Some((Hora::Ahora, 1)));
        assert_eq!(leer_hora(&["NOW"]), Some((Hora::Ahora, 1)));
        assert_eq!(leer_hora(&["mediodia"]), Some((reloj(12, 0), 1)));
        assert_eq!(leer_hora(&["mediodía"]), Some((reloj(12, 0), 1)));
        assert_eq!(leer_hora(&["noon"]), Some((reloj(12, 0), 1)));
        assert_eq!(leer_hora(&["medianoche"]), Some((reloj(0, 0), 1)));
        assert_eq!(leer_hora(&["midnight"]), Some((reloj(0, 0), 1)));
    }

    #[test]
    fn un_token_de_reloj_se_lee_con_y_sin_am_pm() {
        assert_eq!(leer_hora(&["3pm"]), Some((reloj(15, 0), 1)));
        assert_eq!(leer_hora(&["9am"]), Some((reloj(9, 0), 1)));
        assert_eq!(leer_hora(&["3:30pm"]), Some((reloj(15, 30), 1)));
        assert_eq!(leer_hora(&["15:00"]), Some((reloj(15, 0), 1)));
        assert_eq!(leer_hora(&["15"]), Some((reloj(15, 0), 1)));
        assert_eq!(leer_hora(&["07:45"]), Some((reloj(7, 45), 1)));
    }

    #[test]
    fn las_doce_dan_la_vuelta_del_am_pm() {
        assert_eq!(leer_hora(&["12am"]), Some((reloj(0, 0), 1)));
        assert_eq!(leer_hora(&["12pm"]), Some((reloj(12, 0), 1)));
        assert_eq!(leer_hora(&["12:30am"]), Some((reloj(0, 30), 1)));
        assert_eq!(leer_hora(&["12:30pm"]), Some((reloj(12, 30), 1)));
        assert_eq!(leer_hora(&["1pm"]), Some((reloj(13, 0), 1)));
        assert_eq!(leer_hora(&["11pm"]), Some((reloj(23, 0), 1)));
    }

    #[test]
    fn una_hora_imposible_no_se_lee() {
        assert_eq!(leer_hora(&["13pm"]), None);
        assert_eq!(leer_hora(&["0am"]), None);
        assert_eq!(leer_hora(&["25:00"]), None);
        assert_eq!(leer_hora(&["12:60"]), None);
        assert_eq!(leer_hora(&["pm"]), None);
        assert_eq!(leer_hora(&["tokyo"]), None);
        assert_eq!(leer_hora(&[]), None);
    }

    #[test]
    fn la_hora_con_am_pm_separado_ocupa_dos_tokens() {
        assert_eq!(leer_hora(&["3", "pm", "tokyo"]), Some((reloj(15, 0), 2)));
        assert_eq!(leer_hora(&["9", "AM"]), Some((reloj(9, 0), 2)));
        // Sin el sufijo, el «3» son las tres de la mañana y ocupa un token.
        assert_eq!(leer_hora(&["3", "tokyo"]), Some((reloj(3, 0), 1)));
    }

    // ---- Qué es y qué no es una consulta de hora -------------------------

    #[test]
    fn lo_que_no_es_una_consulta_de_hora_sigue_su_camino() {
        assert_eq!(r("firefox", false, verano()), None);
        assert_eq!(r("2+2", false, verano()), None);
        assert_eq!(r("2+2", true, verano()), None);
        assert_eq!(r("", false, verano()), None);
        assert_eq!(r("   ", true, verano()), None);
        // Una moneda no es una zona.
        assert_eq!(r("100 usd a eur", false, verano()), None);
        // Una unidad no es una hora.
        assert_eq!(r("3 pulgadas a cm", false, verano()), None);
        assert_eq!(r("3 pulgadas a cm", true, verano()), None);
    }

    #[test]
    fn ahora_a_secas_solo_contesta_con_el_igual() {
        assert_eq!(r("ahora", false, verano()), None);
        assert_eq!(r("now", false, verano()), None);

        let resuelta = r("ahora", true, verano()).expect("=ahora contesta");
        assert_eq!(resuelta.hora, "12:00");
        assert_eq!(resuelta.dia, 0);
        assert_eq!(resuelta.destino, Destino::Local);
    }

    #[test]
    fn una_hora_sola_sin_zona_no_es_una_conversion() {
        assert_eq!(r("15:00", false, verano()), None);
        assert_eq!(r("15:00", true, verano()), None);
        assert_eq!(r("3pm", true, verano()), None);
        assert_eq!(r("mediodia", true, verano()), None);
    }

    #[test]
    fn nombrando_la_zona_contesta_sin_el_igual() {
        assert!(r("ahora en tokyo", false, verano()).is_some());
        assert_eq!(hora_de("ahora tokyo", verano()), ("21:00".to_string(), 0));
        assert!(r("3pm tokyo a londres", false, verano()).is_some());
        assert!(r("3pm tokyo", false, verano()).is_some());
    }

    #[test]
    fn ahora_con_una_zona_sin_enlace_es_la_hora_en_esa_zona() {
        for consulta in ["ahora tokyo", "now tokyo", "AHORA Tokyo"] {
            let resuelta = resolver(consulta, false, verano(), Tz::UTC)
                .unwrap_or_else(|| panic!("«{consulta}» debería contestar"));
            assert_eq!(resuelta.hora, "21:00", "{consulta}");
            assert_eq!(resuelta.dia, 0, "{consulta}");
            assert_eq!(resuelta.destino, Destino::Zona("Tokio".to_string()));
        }
        // Y con `=` da lo mismo.
        assert_eq!(r("ahora tokyo", true, verano()).unwrap().hora, "21:00");
    }

    #[test]
    fn una_hora_de_reloj_con_una_zona_sin_enlace_sigue_siendo_de_esa_zona() {
        // «3pm tokyo» es esa hora de Tokio mostrada acá, no la hora en Tokio.
        let resuelta = resolver("3pm tokyo", false, verano(), Tz::America__New_York).unwrap();
        assert_eq!(resuelta.hora, "02:00");
        assert_eq!(resuelta.destino, Destino::Local);
    }

    #[test]
    fn ahora_con_origen_explicito_cuenta_el_dia_desde_ese_origen() {
        // 20:00 UTC: Tokio ya es el 16 (05:00) y Londres sigue el 15 (21:00).
        let ahora = utc(2026, 7, 15, 20, 0);
        let resuelta = resolver("now tokyo to london", false, ahora, Tz::UTC).unwrap();
        assert_eq!(resuelta.hora, "21:00");
        assert_eq!(resuelta.dia, -1);
        assert_eq!(resuelta.destino, Destino::Zona("Londres".to_string()));
        // Con el origen sin nombrar el día sigue contando desde la zona local.
        assert_eq!(hora_de("ahora en tokyo", ahora), ("05:00".to_string(), 1));
    }

    #[test]
    fn una_zona_inexistente_no_da_fila() {
        assert_eq!(r("ahora en narnia", false, verano()), None);
        assert_eq!(r("3pm narnia a londres", false, verano()), None);
        assert_eq!(r("3pm tokyo a narnia", false, verano()), None);
        assert_eq!(r("3pm narnia", false, verano()), None);
        // El enlace sin destino.
        assert_eq!(r("ahora en", false, verano()), None);
        assert_eq!(r("3pm tokyo a", false, verano()), None);
    }

    #[test]
    fn una_hora_imposible_en_la_consulta_no_da_fila() {
        assert_eq!(r("13pm utc a tokyo", false, verano()), None);
        assert_eq!(r("25:00 utc a tokyo", false, verano()), None);
        assert_eq!(r("12:75 utc a tokyo", false, verano()), None);
    }

    // ---- Los enlaces ------------------------------------------------------

    #[test]
    fn los_cuatro_enlaces_dan_lo_mismo() {
        let esperado = hora_de("3pm tokyo a londres", verano());
        assert_eq!(hora_de("3pm tokyo to londres", verano()), esperado);
        assert_eq!(hora_de("3pm tokyo en londres", verano()), esperado);
        assert_eq!(hora_de("3pm tokyo in londres", verano()), esperado);
        assert_eq!(hora_de("3pm TOKYO A londres", verano()), esperado);

        let ahora = hora_de("ahora en tokyo", verano());
        assert_eq!(hora_de("now in tokyo", verano()), ahora);
        assert_eq!(hora_de("ahora a tokyo", verano()), ahora);
        assert_eq!(hora_de("now to tokyo", verano()), ahora);
    }

    // ---- Conversión, con horario de verano --------------------------------

    #[test]
    fn la_hora_actual_en_una_zona_se_convierte_desde_el_instante() {
        // 12:00 UTC: Tokio (+9) es 21:00, Buenos Aires (-3) es 09:00.
        assert_eq!(
            hora_de("ahora en tokyo", verano()),
            ("21:00".to_string(), 0)
        );
        assert_eq!(
            hora_de("ahora en buenos aires", verano()),
            ("09:00".to_string(), 0)
        );
        assert_eq!(hora_de("now in utc", verano()), ("12:00".to_string(), 0));
    }

    #[test]
    fn londres_cambia_de_hora_entre_verano_e_invierno() {
        assert_eq!(hora_de("ahora en londres", verano()).0, "13:00"); // BST
        assert_eq!(hora_de("ahora en londres", invierno()).0, "12:00"); // GMT
        assert_eq!(hora_de("now in london", verano()).0, "13:00");
    }

    #[test]
    fn nueva_york_cambia_de_hora_entre_verano_e_invierno() {
        assert_eq!(hora_de("ahora en nueva york", verano()).0, "08:00"); // EDT
        assert_eq!(hora_de("ahora en nueva york", invierno()).0, "07:00"); // EST
                                                                           // Tokio no tiene horario de verano: no se mueve.
        assert_eq!(hora_de("ahora en tokyo", verano()).0, "21:00");
        assert_eq!(hora_de("ahora en tokyo", invierno()).0, "21:00");
    }

    #[test]
    fn convertir_una_hora_entre_zonas_respeta_el_horario_de_verano() {
        // 15:00 en Tokio son las 06:00 UTC todo el año.
        assert_eq!(
            hora_de("3pm tokyo a londres", verano()),
            ("07:00".to_string(), 0)
        ); // BST
        assert_eq!(
            hora_de("3pm tokyo a londres", invierno()),
            ("06:00".to_string(), 0)
        ); // GMT
        assert_eq!(
            hora_de("3pm tokyo a nueva york", verano()),
            ("02:00".to_string(), 0)
        ); // EDT
        assert_eq!(
            hora_de("3pm tokyo a nueva york", invierno()),
            ("01:00".to_string(), 0)
        ); // EST
    }

    #[test]
    fn la_abreviatura_est_sigue_la_zona_y_no_un_offset_fijo() {
        // «est» es la zona de Nueva York: en julio rige EDT.
        assert_eq!(hora_de("15:00 UTC a EST", verano()).0, "11:00");
        assert_eq!(hora_de("15:00 UTC a EST", invierno()).0, "10:00");
    }

    #[test]
    fn la_hora_con_dos_tokens_da_lo_mismo_que_pegada() {
        assert_eq!(
            hora_de("3 pm tokyo a londres", verano()),
            hora_de("3pm tokyo a londres", verano())
        );
        assert_eq!(hora_de("3 pm tokyo a londres", verano()).0, "07:00");
        assert_eq!(
            hora_de("3:30 pm utc a tokyo", verano()),
            ("00:30".to_string(), 1)
        );
    }

    #[test]
    fn la_hora_con_minutos_y_las_horas_con_nombre_se_convierten() {
        assert_eq!(
            hora_de("3:30pm utc a tokyo", verano()),
            ("00:30".to_string(), 1)
        );
        assert_eq!(hora_de("mediodia tokyo a utc", verano()).0, "03:00");
        assert_eq!(hora_de("noon utc a tokyo", verano()).0, "21:00");
        assert_eq!(hora_de("medianoche utc a tokyo", verano()).0, "09:00");
        assert_eq!(hora_de("midnight utc a tokyo", verano()).0, "09:00");
        assert_eq!(hora_de("12am utc a tokyo", verano()).0, "09:00");
        assert_eq!(hora_de("12pm utc a tokyo", verano()).0, "21:00");
    }

    #[test]
    fn el_origen_sin_nombrar_es_la_zona_local() {
        // «3pm a tokyo» con el sistema en Londres: 15:00 BST son 14:00 UTC, 23:00 en Tokio.
        let resuelta = resolver("3pm a tokyo", false, verano(), Tz::Europe__London).unwrap();
        assert_eq!(resuelta.hora, "23:00");
        assert_eq!(resuelta.dia, 0);
        assert_eq!(resuelta.destino, Destino::Zona("Tokio".to_string()));
    }

    #[test]
    fn el_destino_sin_nombrar_es_la_zona_local() {
        // 15:00 en Tokio son las 06:00 UTC: con el sistema en Nueva York (EDT), 02:00.
        let resuelta = resolver("3pm tokyo", false, verano(), Tz::America__New_York).unwrap();
        assert_eq!(resuelta.hora, "02:00");
        assert_eq!(resuelta.dia, 0);
        assert_eq!(resuelta.destino, Destino::Local);

        // El mismo caso en invierno (EST) da otra hora.
        let invernal = resolver("3pm tokyo", false, invierno(), Tz::America__New_York).unwrap();
        assert_eq!(invernal.hora, "01:00");
    }

    #[test]
    fn ahora_forzado_es_la_hora_local() {
        let resuelta = resolver("ahora", true, verano(), Tz::Europe__London).unwrap();
        assert_eq!(resuelta.hora, "13:00");
        assert_eq!(resuelta.destino, Destino::Local);
    }

    #[test]
    fn la_notacion_iana_se_convierte_y_se_rotula_tal_cual() {
        let resuelta = r("ahora en Asia/Tokyo", false, verano()).unwrap();
        assert_eq!(resuelta.hora, "21:00");
        assert_eq!(resuelta.destino, Destino::Zona("Asia/Tokyo".to_string()));

        let resuelta = r("15:00 utc a America/New_York", false, verano()).unwrap();
        assert_eq!(resuelta.hora, "11:00");
        assert_eq!(
            resuelta.destino,
            Destino::Zona("America/New_York".to_string())
        );
    }

    #[test]
    fn el_nombre_del_destino_es_el_de_la_tabla() {
        let resuelta = r("ahora en nueva york", false, verano()).unwrap();
        assert_eq!(resuelta.destino, Destino::Zona("Nueva York".to_string()));
        let resuelta = r("ahora en san pablo", false, verano()).unwrap();
        assert_eq!(resuelta.hora, "09:00");
        assert_eq!(resuelta.destino, Destino::Zona("São Paulo".to_string()));
    }

    // ---- Cruce de medianoche ----------------------------------------------

    #[test]
    fn ahora_en_tokio_cae_al_dia_siguiente_cuando_cruza_la_medianoche() {
        // 20:00 UTC del 15: en Tokio ya son las 05:00 del 16.
        let ahora = utc(2026, 7, 15, 20, 0);
        assert_eq!(hora_de("ahora en tokyo", ahora), ("05:00".to_string(), 1));
        // Con la zona local en Buenos Aires (17:00 del 15) también es mañana.
        let r_ba = resolver(
            "ahora en tokyo",
            false,
            ahora,
            Tz::America__Argentina__Buenos_Aires,
        )
        .unwrap();
        assert_eq!((r_ba.hora.as_str(), r_ba.dia), ("05:00", 1));
    }

    #[test]
    fn ahora_en_nueva_york_cae_al_dia_anterior_cuando_cruza_la_medianoche() {
        // 02:00 UTC del 15: en Nueva York (EDT) son las 22:00 del 14.
        let ahora = utc(2026, 7, 15, 2, 0);
        assert_eq!(
            hora_de("ahora en nueva york", ahora),
            ("22:00".to_string(), -1)
        );
    }

    #[test]
    fn convertir_una_hora_puede_cruzar_el_dia_hacia_los_dos_lados() {
        // 9am en Tokio son las 00:00 UTC; en Nueva York es la noche anterior.
        assert_eq!(
            hora_de("9am tokyo a nueva york", verano()),
            ("20:00".to_string(), -1)
        );
        assert_eq!(
            hora_de("9am tokyo a nueva york", invierno()),
            ("19:00".to_string(), -1)
        );
        // 11pm en Nueva York (EDT) son las 03:00 UTC, 12:00 del día siguiente en Tokio.
        assert_eq!(
            hora_de("11pm nueva york a tokyo", verano()),
            ("12:00".to_string(), 1)
        );
        // Misma zona de origen y destino: nada cruza.
        assert_eq!(hora_de("9am utc a utc", verano()), ("09:00".to_string(), 0));
    }

    // ---- Huecos del cambio de hora ---------------------------------------

    #[test]
    fn la_hora_que_no_existe_por_el_salto_del_reloj_no_da_fila() {
        // 8 de marzo de 2026 en Nueva York: a las 02:00 el reloj salta a las 03:00.
        let ahora = utc(2026, 3, 8, 12, 0);
        assert_eq!(r("2:30am nueva york a utc", false, ahora), None);
        // Una hora vecina que sí existe resuelve.
        assert_eq!(hora_de("3:30am nueva york a utc", ahora).0, "07:30"); // ya EDT
    }

    #[test]
    fn la_hora_que_pasa_dos_veces_toma_la_primera() {
        // 1 de noviembre de 2026 en Nueva York: la 01:30 ocurre en EDT y luego en EST.
        let ahora = utc(2026, 11, 1, 12, 0);
        assert_eq!(hora_de("1:30am nueva york a utc", ahora).0, "05:30"); // EDT, la primera
    }

    // ---- Las filas --------------------------------------------------------

    fn resuelta(hora: &str, dia: i64, destino: Destino) -> Resuelta {
        Resuelta {
            hora: hora.to_string(),
            dia,
            destino,
        }
    }

    #[test]
    fn el_titulo_lleva_el_dia_de_diferencia_pegado_a_la_hora() {
        let manana = en_fila(resuelta("02:00", 1, Destino::Local));
        assert_eq!(manana.titulo, "02:00 (+1)");
        let ayer = en_fila(resuelta("23:00", -1, Destino::Local));
        assert_eq!(ayer.titulo, "23:00 (-1)");
        let hoy = en_fila(resuelta("11:00", 0, Destino::Local));
        assert_eq!(hoy.titulo, "11:00");
    }

    #[test]
    fn lo_que_se_copia_es_la_hora_sola() {
        assert_eq!(en_fila(resuelta("02:00", 1, Destino::Local)).id, "02:00");
        assert_eq!(en_fila(resuelta("23:00", -1, Destino::Local)).id, "23:00");
        assert_eq!(en_fila(resuelta("11:00", 0, Destino::Local)).id, "11:00");
    }

    #[test]
    fn el_subtitulo_de_una_zona_nombrada_lleva_su_nombre_como_dato() {
        let fila = en_fila(resuelta("21:00", 0, Destino::Zona("Tokio".to_string())));
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.horaEn"));
        assert_eq!(fila.subtitulo_dato.as_deref(), Some("Tokio"));
    }

    #[test]
    fn el_subtitulo_de_la_zona_local_no_lleva_dato() {
        let fila = en_fila(resuelta("21:00", 0, Destino::Local));
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.horaLocal"));
        assert_eq!(fila.subtitulo_dato, None);
    }

    #[test]
    fn la_fila_es_una_respuesta_exacta_con_el_icono_del_reloj() {
        let fila = en_fila(resuelta("21:00", 0, Destino::Local));
        assert_eq!(fila.icono.as_deref(), Some("clock"));
        assert_eq!(fila.puntaje, 1000.0);
        assert_eq!(fila.accion, None);
        assert!(matches!(fila.origen, Origen::Calculo));
    }

    #[test]
    fn sin_zona_de_sistema_la_consulta_no_contesta() {
        // Mostrar la hora de UTC rotulada como «hora local» sería una respuesta
        // equivocada: sin zona del sistema no se contesta, ni nombrando el destino.
        assert!(fila_con("ahora en tokyo", false, verano(), None).is_none());
        assert!(fila_con("3pm tokyo a londres", false, verano(), None).is_none());
        assert!(fila_con("ahora", true, verano(), None).is_none());
    }

    #[test]
    fn con_zona_de_sistema_la_consulta_contesta() {
        let fila = fila_con("ahora en tokyo", false, verano(), Some(Tz::UTC))
            .expect("con zona del sistema contesta");
        assert_eq!(fila.id, "21:00");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.horaEn"));
        assert_eq!(fila.subtitulo_dato.as_deref(), Some("Tokio"));
    }

    #[test]
    fn la_fila_del_sistema_contesta_con_una_hora_y_deja_pasar_lo_demas() {
        // Con el reloj real no se puede fijar la hora, pero sí la forma.
        let fila = fila("ahora en tokyo", false).expect("nombra una zona");
        assert_eq!(fila.id.len(), 5);
        assert_eq!(&fila.id[2..3], ":");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.horaEn"));

        assert!(super::fila("firefox", false).is_none());
        assert!(super::fila("ahora", false).is_none());
        assert!(super::fila("ahora", true).is_some());
    }

    #[test]
    fn el_modo_igual_del_lanzador_llega_hasta_la_hora() {
        let fila = crate::proveedores::calculo::resolver("=ahora en tokyo")
            .expect("el proveedor de cálculo atiende las zonas");
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.horaEn"));
        // Lo de siempre sigue funcionando al lado.
        assert!(crate::proveedores::calculo::resolver("=2+2").is_some());
    }

    // ---- Textos -----------------------------------------------------------

    #[test]
    fn las_claves_del_subtitulo_existen_en_los_dos_idiomas() {
        for (idioma, texto) in [
            ("es", include_str!("../../locales/es.yml")),
            ("en", include_str!("../../locales/en.yml")),
        ] {
            let valor: serde_yaml::Value = serde_yaml::from_str(texto).unwrap();
            let lanzador = valor
                .get("lanzador")
                .unwrap_or_else(|| panic!("{idioma}.yml no tiene el grupo lanzador"));
            for clave in ["horaEn", "horaLocal"] {
                let texto = lanzador
                    .get(clave)
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| panic!("{idioma}.yml no tiene lanzador.{clave}"));
                assert!(!texto.trim().is_empty(), "{idioma}: lanzador.{clave} vacío");
            }
            // El que lleva dato tiene su hueco `{0}`.
            let hora_en = lanzador.get("horaEn").unwrap().as_str().unwrap();
            assert!(hora_en.contains("{0}"), "{idioma}: horaEn sin {{0}}");
        }
    }
}
