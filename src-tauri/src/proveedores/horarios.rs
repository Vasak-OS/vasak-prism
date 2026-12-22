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
    limpio
        .parse::<Tz>()
        .ok()
        .map(|tz| (tz, limpio.to_string()))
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
            let (tz_origen, _) = zona(&resto.join(" "))?;
            (hora, tz_origen, zona_local, Destino::Local)
        }
    };

    let (momento_destino, dia) = match hora {
        Hora::Ahora => {
            let destino = ahora.with_timezone(&tz_destino);
            let dia = (destino.date_naive() - hoy_en(ahora, zona_local)).num_days();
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
/// Toma el reloj y la zona local de quien llama —el sistema— y delega todo lo que
/// se puede equivocar en `resolver`, que los recibe por argumento.
pub fn fila(consulta: &str, forzada: bool) -> Option<Resultado> {
    let local = zona_del_sistema();
    let resuelta = resolver(consulta, forzada, Utc::now(), local)?;
    Some(en_fila(resuelta))
}

/// La zona IANA del sistema, o UTC si no se puede averiguar.
///
/// `iana-time-zone` lee `TZ` o el enlace de `/etc/localtime`, lo mismo que mira
/// el reloj del escritorio. Si falla —una instalación rara sin zona puesta— UTC
/// es el menor mal: una hora conocida y sin horario de verano.
fn zona_del_sistema() -> Tz {
    iana_time_zone::get_timezone()
        .ok()
        .and_then(|nombre| nombre.parse::<Tz>().ok())
        .unwrap_or(Tz::UTC)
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
