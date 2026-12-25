//! Las acciones de sistema curadas: energía y sesión, como resultados.
//!
//! Escribís «apagar» —o «shutdown»— y la fila apaga el equipo. Antes de esto
//! sólo se podían disparar por el prefijo de shell (`> systemctl poweroff`), que
//! es filoso y hay que saberlo de memoria. Acá son comandos de primera clase,
//! buscables por su nombre, como una aplicación.
//!
//! # Qué ejecuta, y cómo
//!
//! Nada de binarios crudos con lo que se escribió: la lista es **cerrada** —estas
//! siete y ninguna más— y cada una se despacha por el mismo camino que usa el
//! resto de VasakOS. La energía y el bloqueo van por **logind** en el bus del
//! sistema (`org.freedesktop.login1`), que es quien pasa por polkit y decide si
//! el dueño de la sesión puede: lo mismo que hace `vasak-desktop`. El cierre de
//! sesión baja la sesión gráfica con `uwsm` —la jerarquía de systemd del
//! usuario—, con `TerminateUser` de logind de respaldo, igual que él. Vaciar la
//! papelera toca sólo la papelera del usuario, en el disco, sin shell.
//!
//! Lo que llega de la interfaz es un identificador, no una orden: `desde_id` lo
//! convierte en una de las siete variantes o lo rechaza. Un identificador que no
//! está en la tabla no ejecuta nada, así que ninguna cadena arbitraria llega a
//! un método del bus ni a una ruta del disco.

use std::path::Path;

use crate::catalogo::aplicacion::{Origen, Resultado};
use crate::catalogo::puntaje;

/// Cuánto vale una acción frente a una aplicación.
///
/// Menos que una aplicación, y a propósito por **debajo** de lo que la
/// configuración se permite (0,9): varias de estas acciones son destructivas
/// —«apagar», «reiniciar»— y están preseleccionadas en la fila 0, así que un
/// empate con una aplicación que se llama parecido («Apagar pantalla») no puede
/// dejar la acción arriba y apagar el equipo con un Enter. Con 0,85 el nombre
/// exacto de una acción puntúa 85 y su prefijo 76,5: le gana a una coincidencia
/// floja de aplicación, pero pierde contra el nombre de una aplicación que
/// coincide igual de bien. Es el objetivo del issue: las acciones puntúan por
/// debajo de las aplicaciones.
const PESO: f64 = 0.85;

/// Cuánto vale encontrarla por una palabra y no por su nombre.
///
/// Por debajo del nombre, como en la configuración: una palabra es para que la
/// acción **aparezca** cuando no se la nombra igual («dormir» para suspender),
/// no para que le gane a la que se nombró.
const PESO_DE_LA_PALABRA: f64 = 0.75;

/// Una acción del sistema. La lista es cerrada: estas siete y ninguna más.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Bloquear,
    CerrarSesion,
    Suspender,
    Hibernar,
    Reiniciar,
    Apagar,
    VaciarPapelera,
}

/// Cómo se lleva a cabo una acción. Lo que decide esto es puro —no toca el bus
/// ni el disco—, así que se puede comprobar que «apagar» va a `PowerOff` y
/// «bloquear» a `Lock` sin un sistema vivo detrás.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Despacho {
    /// Un método del Manager de logind, con `interactive = true`: así polkit
    /// puede pedir autorización si hace falta, como en `vasak-desktop`.
    /// (`PowerOff`, `Reboot`, `Suspend`, `Hibernate`.)
    Manager(&'static str),
    /// Un método de la sesión gráfica del usuario (`Session.Lock`).
    Sesion(&'static str),
    /// Cerrar la sesión: `uwsm stop`, con `TerminateUser` de logind de respaldo.
    CerrarSesion,
    /// Vaciar la papelera del usuario.
    Papelera,
}

/// Una fila de la tabla curada: la acción, su identificador estable, el ícono
/// del tema y con qué texto se la encuentra en cada idioma.
struct Def {
    accion: Accion,
    /// El identificador que viaja a la interfaz y vuelve para ejecutarse. ASCII
    /// en minúsculas y guiones, como los de la configuración.
    id: &'static str,
    icono: &'static str,
    nombre_es: &'static str,
    nombre_en: &'static str,
    palabras_es: &'static [&'static str],
    palabras_en: &'static [&'static str],
}

/// La tabla. Una sola lista: el nombre que se muestra, las palabras con las que
/// se busca y la acción que se despacha viven juntos, así agregar una acción es
/// una fila y no tres listas que se tienen que mantener de acuerdo.
const TABLA: &[Def] = &[
    Def {
        accion: Accion::Bloquear,
        id: "bloquear",
        icono: "system-lock-screen",
        nombre_es: "Bloquear la pantalla",
        nombre_en: "Lock screen",
        palabras_es: &["bloquear", "candado", "pantalla"],
        palabras_en: &["lock", "screen"],
    },
    Def {
        accion: Accion::CerrarSesion,
        id: "cerrar-sesion",
        icono: "system-log-out",
        nombre_es: "Cerrar sesión",
        nombre_en: "Log out",
        palabras_es: &["salir", "desloguear", "logout"],
        palabras_en: &["sign out", "exit", "session"],
    },
    Def {
        accion: Accion::Suspender,
        id: "suspender",
        icono: "system-suspend",
        nombre_es: "Suspender",
        nombre_en: "Suspend",
        palabras_es: &["dormir", "reposo"],
        palabras_en: &["sleep"],
    },
    Def {
        accion: Accion::Hibernar,
        id: "hibernar",
        icono: "system-hibernate",
        nombre_es: "Hibernar",
        nombre_en: "Hibernate",
        palabras_es: &["hibernación"],
        palabras_en: &[],
    },
    Def {
        accion: Accion::Reiniciar,
        id: "reiniciar",
        icono: "system-reboot",
        nombre_es: "Reiniciar",
        nombre_en: "Restart",
        palabras_es: &["reboot"],
        palabras_en: &["reboot"],
    },
    Def {
        accion: Accion::Apagar,
        id: "apagar",
        icono: "system-shutdown",
        nombre_es: "Apagar",
        nombre_en: "Shut down",
        palabras_es: &["apagar equipo", "poweroff"],
        palabras_en: &["power off", "shutdown"],
    },
    Def {
        accion: Accion::VaciarPapelera,
        id: "vaciar-papelera",
        icono: "user-trash",
        nombre_es: "Vaciar la papelera",
        nombre_en: "Empty trash",
        palabras_es: &["basura", "papelera", "borrar basura"],
        palabras_en: &["empty bin", "garbage", "bin"],
    },
];

impl Accion {
    /// Su fila en la tabla.
    fn def(self) -> &'static Def {
        // La tabla es chica y constante; buscar por variante evita una segunda
        // lista que se desincronice con la primera.
        TABLA
            .iter()
            .find(|def| def.accion == self)
            .expect("toda variante está en la tabla")
    }

    /// El identificador estable de la acción.
    pub fn id(self) -> &'static str {
        self.def().id
    }

    /// La acción con ese identificador, o `None` si no es ninguna de las siete.
    ///
    /// Es el cerrojo: lo que llega de la interfaz se convierte acá en una
    /// variante conocida o no se ejecuta. Ninguna cadena arbitraria pasa de este
    /// punto hacia un método del bus o una ruta del disco.
    pub fn desde_id(id: &str) -> Option<Accion> {
        TABLA.iter().find(|def| def.id == id).map(|def| def.accion)
    }

    /// Cómo se lleva a cabo. Puro: no toca el bus ni el disco.
    pub fn despacho(self) -> Despacho {
        match self {
            // `interactive = true`, como `vasak-desktop`: si polkit necesita
            // autorización la pide, y para el dueño de una sesión local activa
            // no la necesita.
            Accion::Suspender => Despacho::Manager("Suspend"),
            Accion::Hibernar => Despacho::Manager("Hibernate"),
            Accion::Reiniciar => Despacho::Manager("Reboot"),
            Accion::Apagar => Despacho::Manager("PowerOff"),
            // El mismo camino que `vasak-desktop`: `Session.Lock` sobre la
            // sesión gráfica, y logind emite la señal que escucha el bloqueador
            // de siempre. Un solo camino para bloquear en todo el sistema.
            Accion::Bloquear => Despacho::Sesion("Lock"),
            Accion::CerrarSesion => Despacho::CerrarSesion,
            Accion::VaciarPapelera => Despacho::Papelera,
        }
    }

    /// El nombre en el idioma de la sesión.
    fn nombre(self, idioma: &str) -> &'static str {
        let def = self.def();
        if idioma.starts_with("en") {
            def.nombre_en
        } else {
            def.nombre_es
        }
    }
}

/// Cuánto se parece la consulta a una acción: el mejor de su nombre y sus
/// palabras, en los **dos** idiomas.
///
/// Se busca en español y en inglés siempre, no sólo en el idioma de la sesión:
/// «lock» tiene que encontrar «Bloquear la pantalla» aunque la sesión esté en
/// español, y «apagar» tiene que encontrar «Shut down» aunque esté en inglés.
/// Lo único que depende del idioma es el nombre que se muestra.
fn parecido(def: &Def, consulta: &str) -> f64 {
    let por_el_nombre = puntaje::puntaje(consulta, def.nombre_es)
        .max(puntaje::puntaje(consulta, def.nombre_en))
        * PESO;

    let por_una_palabra = def
        .palabras_es
        .iter()
        .chain(def.palabras_en)
        .map(|palabra| puntaje::puntaje(consulta, palabra) * PESO_DE_LA_PALABRA)
        .fold(0.0_f64, f64::max);

    // El mejor de los dos, no la suma: una acción que coincide por el nombre
    // **y** por una palabra no es más relevante que una que coincide igual de
    // bien por el nombre solo.
    por_el_nombre.max(por_una_palabra)
}

/// Las acciones que coinciden con lo escrito, ya ordenadas y recortadas.
pub fn buscar(idioma: &str, consulta: &str, limite: usize) -> Vec<Resultado> {
    let consulta = consulta.trim();
    if consulta.is_empty() {
        return Vec::new();
    }

    let mut filas: Vec<Resultado> = TABLA
        .iter()
        .filter_map(|def| {
            let suyo = parecido(def, consulta);
            (suyo > 0.0).then(|| Resultado {
                // El `id` es el identificador estable, que es lo que vuelve para
                // ejecutarse: la interfaz lo manda tal cual.
                id: def.accion.id().to_string(),
                accion: None,
                titulo: def.accion.nombre(idioma).to_string(),
                subtitulo: Some("lanzador.accionDeSistema".to_string()),
                subtitulo_dato: None,
                icono: Some(def.icono.to_string()),
                puntaje: suyo,
                origen: Origen::Sistema,
            })
        })
        .collect();

    filas.sort_by(|a, b| {
        b.puntaje
            .partial_cmp(&a.puntaje)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.titulo.cmp(&b.titulo))
    });
    filas.truncate(limite);
    filas
}

/// Lleva a cabo la acción con ese identificador.
///
/// Es el único punto de ejecución. Rechaza cualquier identificador que no sea
/// una de las siete acciones curadas antes de tocar nada.
pub fn ejecutar(id: &str) -> Result<(), String> {
    let accion =
        Accion::desde_id(id).ok_or_else(|| "lanzador.accionSistemaInvalida".to_string())?;
    match accion.despacho() {
        Despacho::Manager(metodo) => logind_manager(metodo),
        Despacho::Sesion(metodo) => logind_sesion(metodo),
        Despacho::CerrarSesion => cerrar_sesion(),
        Despacho::Papelera => vaciar_papelera(),
    }
}

const LOGIND: &str = "org.freedesktop.login1";
const MANAGER_PATH: &str = "/org/freedesktop/login1";
const MANAGER_IFACE: &str = "org.freedesktop.login1.Manager";
/// La sesión gráfica del usuario, la del escritorio. `auto` es la sesión del
/// proceso si la tiene y, si no, la sesión gráfica del usuario: la misma que
/// resuelve `vasak-desktop` al pedir el bloqueo.
const SESSION_PATH: &str = "/org/freedesktop/login1/session/auto";
const SESSION_IFACE: &str = "org.freedesktop.login1.Session";

/// El bus del sistema, bloqueante: igual que el servicio de instancia única usa
/// el de sesión. Una acción no espera a nadie, así que no hace falta un runtime.
fn bus_sistema() -> Result<zbus::blocking::Connection, String> {
    zbus::blocking::Connection::system().map_err(|e| format!("no hay bus del sistema: {e}"))
}

/// Un método del Manager de logind (`PowerOff`, `Reboot`, `Suspend`,
/// `Hibernate`), con `interactive = true`. El nombre del método es constante,
/// nunca lo que se escribió.
fn logind_manager(metodo: &str) -> Result<(), String> {
    let conexion = bus_sistema()?;
    conexion
        .call_method(
            Some(LOGIND),
            MANAGER_PATH,
            Some(MANAGER_IFACE),
            metodo,
            &(true,),
        )
        .map(|_| ())
        .map_err(|e| format!("logind no pudo {metodo}: {e}"))
}

/// Un método de la sesión gráfica (`Lock`), sin argumentos.
fn logind_sesion(metodo: &str) -> Result<(), String> {
    let conexion = bus_sistema()?;
    conexion
        .call_method(Some(LOGIND), SESSION_PATH, Some(SESSION_IFACE), metodo, &())
        .map(|_| ())
        .map_err(|e| format!("logind no pudo {metodo} la sesión: {e}"))
}

/// Cierra la sesión por el camino de siempre en VasakOS.
///
/// `uwsm stop` baja `graphical-session.target` y sus demonios en orden, igual
/// que `vasak-desktop`. Se **espera** su resultado —esto corre en un hilo de
/// bloqueo (ver `comandos::ejecutar_fila`, que despacha a `Sistema::ejecutar`),
/// no en el de la interfaz—:
/// si `uwsm` existe pero termina mal, no sirvió, y entonces se recae en logind
/// en vez de dar por cerrada una sesión que sigue abierta. Si `uwsm` logra
/// cerrar, lo normal es que se lleve este proceso antes de que `status()`
/// vuelva, y da igual. Si `uwsm` no está (p. ej. en desarrollo), también se
/// recae en logind.
fn cerrar_sesion() -> Result<(), String> {
    match std::process::Command::new("uwsm").arg("stop").status() {
        Ok(estado) if estado.success() => return Ok(()),
        // `uwsm` está pero falló: no cerró; se intenta logind.
        Ok(_) => {}
        // `uwsm` no está o no se pudo lanzar: se intenta logind.
        Err(_) => {}
    }

    let conexion = bus_sistema()?;
    let uid = unsafe { libc::getuid() };
    conexion
        .call_method(
            Some(LOGIND),
            MANAGER_PATH,
            Some(MANAGER_IFACE),
            "TerminateUser",
            &(uid,),
        )
        .map(|_| ())
        .map_err(|e| format!("logind no pudo cerrar la sesión: {e}"))
}

/// La papelera del usuario según el estándar: `$XDG_DATA_HOME/Trash`.
fn papelera() -> Option<std::path::PathBuf> {
    crate::rutas::base(dirs::data_dir()).map(|base| base.join("Trash"))
}

fn vaciar_papelera() -> Result<(), String> {
    match papelera() {
        Some(trash) => vaciar_papelera_en(&trash),
        None => Err("no se encontró la papelera del usuario".to_string()),
    }
}

/// Qué es una ruta, mirándola **sin seguir enlaces**.
///
/// La diferencia entre `Directorio` y `Enlace` es la que cuida que vaciar la
/// papelera no se escape: si `Trash`, `files` o `info` fueran un enlace a otro
/// árbol, recorrerlos borraría ese otro árbol. Un enlace nunca se atraviesa.
enum Clase {
    Directorio,
    Enlace,
    NoExiste,
    Otro,
    Error(std::io::Error),
}

fn clase(ruta: &Path) -> Clase {
    match std::fs::symlink_metadata(ruta) {
        Ok(meta) if meta.file_type().is_symlink() => Clase::Enlace,
        Ok(meta) if meta.is_dir() => Clase::Directorio,
        Ok(_) => Clase::Otro,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Clase::NoExiste,
        Err(e) => Clase::Error(e),
    }
}

/// Vacía una papelera: borra lo que haya adentro de `files/` y su metadata en
/// `info/`, y nada más. Nunca se toca algo fuera de esos dos directorios de la
/// papelera del usuario, ni se atraviesa un enlace en la raíz o en ellos.
///
/// Un error no se traga: una papelera que no se pudo leer, o un elemento que no
/// se pudo borrar, se junta y se informa al final. Lo único que se ignora es que
/// algo no exista —una papelera vacía o a medio armar no es un error—.
///
/// Suelta —recibe la ruta— para poder comprobarla contra una papelera de prueba
/// sin apagar nada: es lo único de este módulo que escribe en el disco.
pub fn vaciar_papelera_en(trash: &Path) -> Result<(), String> {
    let mut errores: Vec<String> = Vec::new();

    // La raíz: si es un enlace no se vacía, porque hacerlo podría alcanzar otro
    // árbol. Si no existe, no hay nada que vaciar.
    match clase(trash) {
        Clase::NoExiste => return Ok(()),
        Clase::Enlace => {
            return Err(format!(
                "la papelera {} es un enlace; no se vacía por seguridad",
                trash.display()
            ))
        }
        Clase::Error(e) => {
            return Err(format!(
                "no se pudo leer la papelera {}: {e}",
                trash.display()
            ))
        }
        Clase::Directorio | Clase::Otro => {}
    }

    let files = trash.join("files");
    let info = trash.join("info");

    // `info/` tiene que ser un directorio de verdad para borrar la metadata; un
    // enlace no se toca. Que no exista es normal (una papelera puede no traerla).
    let info_real = match clase(&info) {
        Clase::Directorio => true,
        Clase::NoExiste | Clase::Otro => false,
        Clase::Enlace => {
            errores.push(format!(
                "{} es un enlace; no se vacía por seguridad",
                info.display()
            ));
            false
        }
        Clase::Error(e) => {
            errores.push(format!("no se pudo leer {}: {e}", info.display()));
            false
        }
    };

    // `files/` igual: sólo un directorio real se recorre.
    match clase(&files) {
        Clase::Directorio => match std::fs::read_dir(&files) {
            Ok(entradas) => {
                for entrada in entradas {
                    match entrada {
                        Ok(entrada) => {
                            vaciar_un_elemento(&entrada.path(), &info, info_real, &mut errores)
                        }
                        Err(e) => {
                            errores.push(format!("no se pudo listar {}: {e}", files.display()))
                        }
                    }
                }
            }
            Err(e) => errores.push(format!("no se pudo leer {}: {e}", files.display())),
        },
        Clase::NoExiste | Clase::Otro => {}
        Clase::Enlace => errores.push(format!(
            "{} es un enlace; no se vacía por seguridad",
            files.display()
        )),
        Clase::Error(e) => errores.push(format!("no se pudo leer {}: {e}", files.display())),
    }

    if errores.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "no se pudo vaciar del todo la papelera: {}",
            errores.join("; ")
        ))
    }
}

/// Borra un elemento de `files/` y, **sólo si se pudo**, su `.trashinfo` en
/// `info/`. Si el contenido no se pudo borrar, la metadata queda: es lo que
/// permite restaurarlo, y borrarla lo volvería contenido huérfano.
fn vaciar_un_elemento(ruta: &Path, info: &Path, info_real: bool, errores: &mut Vec<String>) {
    // `symlink_metadata` no sigue el enlace: un enlace guardado adentro de la
    // papelera se borra como enlace, nunca su destino.
    let quitado = match std::fs::symlink_metadata(ruta) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(ruta),
        Ok(_) => std::fs::remove_file(ruta),
        Err(e) => Err(e),
    };

    if let Err(e) = quitado {
        errores.push(format!("{}: {e}", ruta.display()));
        return;
    }

    // Recién ahora la metadata, y sólo si `info/` es un directorio real.
    if !info_real {
        return;
    }
    let Some(nombre) = ruta.file_name() else {
        return;
    };
    let mut archivo = nombre.to_os_string();
    archivo.push(".trashinfo");
    let meta = info.join(archivo);

    if let Err(e) = std::fs::remove_file(&meta) {
        // Que no exista es normal: no toda entrada trae su `.trashinfo`.
        if e.kind() != std::io::ErrorKind::NotFound {
            errores.push(format!("{}: {e}", meta.display()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const IDS: [&str; 7] = [
        "bloquear",
        "cerrar-sesion",
        "suspender",
        "hibernar",
        "reiniciar",
        "apagar",
        "vaciar-papelera",
    ];

    fn ids_de(filas: &[Resultado]) -> Vec<&str> {
        filas.iter().map(|f| f.id.as_str()).collect()
    }

    #[test]
    fn la_lista_curada_tiene_las_siete_acciones_con_sus_ids() {
        let ids: Vec<&str> = TABLA.iter().map(|d| d.id).collect();
        assert_eq!(ids, IDS);
    }

    #[test]
    fn los_ids_son_ascii_en_minusculas_y_guiones() {
        for def in TABLA {
            assert!(
                def.id.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{}",
                def.id
            );
        }
    }

    #[test]
    fn el_id_y_desde_id_son_de_ida_y_vuelta() {
        for def in TABLA {
            assert_eq!(Accion::desde_id(def.id), Some(def.accion));
            assert_eq!(def.accion.id(), def.id);
        }
    }

    #[test]
    fn un_id_que_no_esta_en_la_lista_no_es_ninguna_accion() {
        for id in [
            "",
            "Apagar",
            "apagar ",
            "poweroff",
            "rm -rf /",
            "apagar; reboot",
            "../apagar",
            "vaciar_papelera",
        ] {
            assert_eq!(Accion::desde_id(id), None, "{id:?}");
        }
    }

    #[test]
    fn ejecutar_rechaza_un_id_desconocido_sin_tocar_nada() {
        assert_eq!(
            ejecutar("rm -rf /"),
            Err("lanzador.accionSistemaInvalida".to_string())
        );
    }

    #[test]
    fn cada_accion_se_despacha_a_su_metodo() {
        assert_eq!(Accion::Apagar.despacho(), Despacho::Manager("PowerOff"));
        assert_eq!(Accion::Reiniciar.despacho(), Despacho::Manager("Reboot"));
        assert_eq!(Accion::Suspender.despacho(), Despacho::Manager("Suspend"));
        assert_eq!(Accion::Hibernar.despacho(), Despacho::Manager("Hibernate"));
        assert_eq!(Accion::Bloquear.despacho(), Despacho::Sesion("Lock"));
        assert_eq!(Accion::CerrarSesion.despacho(), Despacho::CerrarSesion);
        assert_eq!(Accion::VaciarPapelera.despacho(), Despacho::Papelera);
    }

    #[test]
    fn buscar_por_el_nombre_encuentra_la_accion() {
        for (consulta, id) in [
            ("apagar", "apagar"),
            ("shutdown", "apagar"),
            ("reiniciar", "reiniciar"),
            ("reboot", "reiniciar"),
            ("bloquear", "bloquear"),
            ("lock", "bloquear"),
            ("suspender", "suspender"),
            ("hibernar", "hibernar"),
            ("cerrar sesión", "cerrar-sesion"),
            ("log out", "cerrar-sesion"),
            ("vaciar papelera", "vaciar-papelera"),
            ("empty trash", "vaciar-papelera"),
        ] {
            let filas = buscar("es", consulta, 10);
            assert!(
                ids_de(&filas).contains(&id),
                "{consulta:?} en es: {:?}",
                ids_de(&filas)
            );
            let filas = buscar("en", consulta, 10);
            assert!(
                ids_de(&filas).contains(&id),
                "{consulta:?} en en: {:?}",
                ids_de(&filas)
            );
        }
    }

    #[test]
    fn la_primera_es_la_que_se_nombro() {
        assert_eq!(buscar("es", "apagar", 10)[0].id, "apagar");
        assert_eq!(buscar("en", "shut down", 10)[0].id, "apagar");
        assert_eq!(buscar("es", "reiniciar", 10)[0].id, "reiniciar");
    }

    #[test]
    fn el_titulo_sale_en_el_idioma_de_la_sesion() {
        let es = buscar("es", "lock", 10);
        let en = buscar("en", "apagar", 10);
        assert_eq!(
            es.iter().find(|f| f.id == "bloquear").unwrap().titulo,
            "Bloquear la pantalla"
        );
        assert_eq!(
            en.iter().find(|f| f.id == "apagar").unwrap().titulo,
            "Shut down"
        );
        let en_lock = buscar("en", "lock", 10);
        assert_eq!(
            en_lock.iter().find(|f| f.id == "bloquear").unwrap().titulo,
            "Lock screen"
        );
    }

    #[test]
    fn una_consulta_vacia_no_trae_nada() {
        assert!(buscar("es", "", 10).is_empty());
        assert!(buscar("es", "   ", 10).is_empty());
    }

    #[test]
    fn lo_que_no_coincide_no_trae_nada() {
        assert!(buscar("es", "zzzqqq", 10).is_empty());
    }

    #[test]
    fn las_filas_son_del_origen_sistema_y_llevan_el_id_estable() {
        let filas = buscar("es", "apagar", 10);
        assert!(!filas.is_empty());
        for fila in &filas {
            assert_eq!(fila.origen, Origen::Sistema);
            assert!(Accion::desde_id(&fila.id).is_some());
            assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.accionDeSistema"));
        }
    }

    #[test]
    fn el_limite_recorta_los_resultados() {
        assert!(buscar("es", "s", 10).len() > 1);
        assert_eq!(buscar("es", "s", 1).len(), 1);
    }

    #[test]
    fn el_origen_sistema_serializa_en_minusculas() {
        assert_eq!(
            serde_json::to_string(&Origen::Sistema).unwrap(),
            "\"sistema\""
        );
    }

    // ---- vaciar la papelera ----

    fn tmp(nombre: &str) -> PathBuf {
        let ruta =
            std::env::temp_dir().join(format!("prism-sistema-{}-{nombre}", std::process::id()));
        let _ = fs::remove_dir_all(&ruta);
        fs::create_dir_all(&ruta).unwrap();
        ruta
    }

    fn papelera_con_cosas(raiz: &Path) -> PathBuf {
        let trash = raiz.join("Trash");
        fs::create_dir_all(trash.join("files/carpeta/hondo")).unwrap();
        fs::create_dir_all(trash.join("info")).unwrap();
        fs::write(trash.join("files/a.txt"), "a").unwrap();
        fs::write(trash.join("files/carpeta/hondo/b.txt"), "b").unwrap();
        fs::write(trash.join("info/a.txt.trashinfo"), "i").unwrap();
        fs::write(trash.join("info/carpeta.trashinfo"), "i").unwrap();
        trash
    }

    fn cuenta(dir: &Path) -> usize {
        fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn vaciar_la_papelera_deja_files_e_info_vacios_pero_en_pie() {
        let raiz = tmp("vacia");
        let trash = papelera_con_cosas(&raiz);
        assert_eq!(vaciar_papelera_en(&trash), Ok(()));
        assert!(trash.join("files").is_dir());
        assert!(trash.join("info").is_dir());
        assert_eq!(cuenta(&trash.join("files")), 0);
        assert_eq!(cuenta(&trash.join("info")), 0);
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn vaciar_la_papelera_no_toca_nada_afuera_de_files_e_info() {
        let raiz = tmp("afuera");
        let trash = papelera_con_cosas(&raiz);
        fs::write(raiz.join("fuera.txt"), "x").unwrap();
        fs::create_dir_all(raiz.join("otra")).unwrap();
        fs::write(raiz.join("otra/dentro.txt"), "x").unwrap();
        fs::write(trash.join("directorysizes"), "x").unwrap();
        fs::create_dir_all(trash.join("expunged")).unwrap();
        fs::write(trash.join("expunged/e"), "x").unwrap();

        vaciar_papelera_en(&trash).unwrap();

        assert!(raiz.join("fuera.txt").is_file());
        assert!(raiz.join("otra/dentro.txt").is_file());
        assert!(trash.join("directorysizes").is_file());
        assert!(trash.join("expunged/e").is_file());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_enlace_dentro_de_la_papelera_se_borra_sin_tocar_su_destino() {
        let raiz = tmp("enlace");
        let trash = papelera_con_cosas(&raiz);
        let destino = raiz.join("destino");
        fs::create_dir_all(&destino).unwrap();
        fs::write(destino.join("importante.txt"), "x").unwrap();
        let archivo = raiz.join("suelto.txt");
        fs::write(&archivo, "x").unwrap();
        std::os::unix::fs::symlink(&destino, trash.join("files/al-dir")).unwrap();
        std::os::unix::fs::symlink(&archivo, trash.join("files/al-archivo")).unwrap();

        vaciar_papelera_en(&trash).unwrap();

        assert_eq!(cuenta(&trash.join("files")), 0);
        assert!(destino.join("importante.txt").is_file());
        assert!(archivo.is_file());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn una_papelera_que_no_existe_no_es_un_error() {
        let raiz = tmp("inexistente");
        assert_eq!(vaciar_papelera_en(&raiz.join("no-hay")), Ok(()));
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn si_falta_info_se_vacia_files_igual() {
        let raiz = tmp("medio");
        let trash = raiz.join("Trash");
        fs::create_dir_all(trash.join("files")).unwrap();
        fs::write(trash.join("files/a"), "a").unwrap();
        assert_eq!(vaciar_papelera_en(&trash), Ok(()));
        assert_eq!(cuenta(&trash.join("files")), 0);
        assert!(!trash.join("info").exists());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_metadata_se_borra_emparejada_por_nombre() {
        let raiz = tmp("pareja");
        let trash = raiz.join("Trash");
        fs::create_dir_all(trash.join("files")).unwrap();
        fs::create_dir_all(trash.join("info")).unwrap();
        fs::write(trash.join("files/a"), "a").unwrap();
        fs::write(trash.join("info/a.trashinfo"), "i").unwrap();
        // Metadata huérfana: no corresponde a nada de files/, no se vacía por su cuenta.
        fs::write(trash.join("info/huerfano.trashinfo"), "i").unwrap();

        assert_eq!(vaciar_papelera_en(&trash), Ok(()));

        assert_eq!(cuenta(&trash.join("files")), 0);
        assert!(!trash.join("info/a.trashinfo").exists());
        assert!(trash.join("info/huerfano.trashinfo").exists());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn una_papelera_que_es_un_enlace_se_rechaza_y_su_destino_queda_intacto() {
        let raiz = tmp("raiz-enlace");
        let real = papelera_con_cosas(&raiz);
        let enlace = raiz.join("Trash-enlace");
        std::os::unix::fs::symlink(&real, &enlace).unwrap();

        let r = vaciar_papelera_en(&enlace);

        assert!(r.is_err(), "{r:?}");
        assert!(real.join("files/a.txt").is_file());
        assert!(real.join("files/carpeta/hondo/b.txt").is_file());
        assert!(real.join("info/a.txt.trashinfo").is_file());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_files_que_es_un_enlace_no_se_recorre_y_se_informa() {
        let raiz = tmp("files-enlace");
        let trash = raiz.join("Trash");
        fs::create_dir_all(&trash).unwrap();
        let afuera = raiz.join("afuera");
        fs::create_dir_all(&afuera).unwrap();
        fs::write(afuera.join("importante.txt"), "x").unwrap();
        std::os::unix::fs::symlink(&afuera, trash.join("files")).unwrap();

        let r = vaciar_papelera_en(&trash);

        assert!(r.is_err(), "{r:?}");
        assert!(afuera.join("importante.txt").is_file());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_info_que_es_un_enlace_no_se_toca_y_se_informa() {
        let raiz = tmp("info-enlace");
        let trash = raiz.join("Trash");
        fs::create_dir_all(trash.join("files")).unwrap();
        fs::write(trash.join("files/a"), "a").unwrap();
        let afuera = raiz.join("afuera");
        fs::create_dir_all(&afuera).unwrap();
        fs::write(afuera.join("a.trashinfo"), "x").unwrap();
        std::os::unix::fs::symlink(&afuera, trash.join("info")).unwrap();

        let r = vaciar_papelera_en(&trash);

        assert!(r.is_err(), "{r:?}");
        assert!(afuera.join("a.trashinfo").is_file());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn si_un_elemento_no_se_pudo_borrar_su_metadata_queda() {
        use std::os::unix::fs::PermissionsExt;
        let raiz = tmp("no-borra");
        let trash = raiz.join("Trash");
        fs::create_dir_all(trash.join("files/x")).unwrap();
        fs::create_dir_all(trash.join("info")).unwrap();
        fs::write(trash.join("files/x/dentro"), "d").unwrap();
        fs::write(trash.join("files/y"), "y").unwrap();
        fs::write(trash.join("info/x.trashinfo"), "i").unwrap();
        fs::write(trash.join("info/y.trashinfo"), "i").unwrap();
        // Un directorio de sólo lectura no deja borrar lo que tiene adentro.
        fs::set_permissions(trash.join("files/x"), fs::Permissions::from_mode(0o500)).unwrap();

        // Con permisos de superusuario el borrado igual funciona: no hay forma
        // confiable de simular el fallo, y se deja sin comprobar.
        let se_puede_simular = fs::remove_file(trash.join("files/x/dentro")).is_err();
        if se_puede_simular {
            let r = vaciar_papelera_en(&trash);
            assert!(r.is_err(), "{r:?}");
            assert!(trash.join("info/x.trashinfo").exists());
            // Lo que sí se borró, se llevó su metadata.
            assert!(!trash.join("files/y").exists());
            assert!(!trash.join("info/y.trashinfo").exists());
        }

        fs::set_permissions(trash.join("files/x"), fs::Permissions::from_mode(0o700)).unwrap();
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_error_distinto_de_no_existe_al_leer_la_papelera_se_informa() {
        let raiz = tmp("ilegible");
        // Un archivo en el medio del camino da ENOTDIR, no NotFound.
        fs::write(raiz.join("archivo"), "x").unwrap();
        let r = vaciar_papelera_en(&raiz.join("archivo/Trash"));
        assert!(r.is_err(), "{r:?}");
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_accion_puntua_85_por_el_nombre_exacto_y_menos_por_el_prefijo() {
        let exacto = buscar("es", "apagar", 10);
        let apagar = exacto.iter().find(|f| f.id == "apagar").unwrap();
        assert!((apagar.puntaje - 85.0).abs() < 1e-9, "{}", apagar.puntaje);

        let prefijo = buscar("es", "apag", 10);
        let apagar = prefijo.iter().find(|f| f.id == "apagar").unwrap();
        assert!(apagar.puntaje < 85.0, "{}", apagar.puntaje);
        assert!((apagar.puntaje - 76.5).abs() < 1e-9, "{}", apagar.puntaje);
    }
}
