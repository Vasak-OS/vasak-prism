//! El pegado del resultado en la ventana que tenía el foco (#84).
//!
//! `copiar` deja el resultado en el portapapeles y quien usa el sistema lo pega
//! a mano. Esto automatiza ese último paso: tras esconder la barra, inyecta un
//! Ctrl+V sintético en la ventana que el compositor volvió a enfocar, para que
//! el emoji, el cálculo o el fragmento aparezcan donde se estaba escribiendo.
//!
//! # Es un extra sobre el copiar, nunca lo reemplaza
//!
//! El texto SIEMPRE se copia primero (`comandos::copiar_texto`, en la ejecución
//! de la fila). El pegado va encima y puede no pasar —el toggle apagado, ningún
//! ayudante instalado, el Ctrl+V que no cae—, y en todos esos casos el peor
//! resultado es «no se auto-pegó, pero quedó copiado», que es el comportamiento
//! de siempre. El dato no se pierde nunca.
//!
//! # Por qué Ctrl+V y no tipear el texto
//!
//! El texto ya está en el portapapeles, así que inyectar Ctrl+V lo reusa y
//! comparte el camino con el auto-pegado del clipboard (vasak-desktop#346).
//! Tipear el literal con `wtype <texto>` trae líos de keymap y de Unicode con
//! los emojis —el caso primario— que el portapapeles no tiene.
//!
//! # La terminal es una limitación conocida, no un bug
//!
//! Una terminal pega con Ctrl+Shift+V, no con Ctrl+V: ahí el Ctrl+V sintético no
//! pega, y la fila queda sólo copiada (se pega a mano, como hasta ahora). Es una
//! limitación documentada del toggle, no una falla.
//!
//! # El pegado viene apagado (opt-in)
//!
//! Inyecta entrada sintética y necesita un ayudante externo que puede no estar
//! instalado, así que de fábrica está apagado y hay que prenderlo a mano con la
//! clave `launcher.pasteOnFocus` de `vasak.conf`. Con el toggle apagado o sin
//! ayudante, el fallback es el comportamiento de siempre: sólo copiar.
//!
//! # Nada de registrar el texto
//!
//! Un fragmento puede llevar algo privado, así que acá no se loggea el contenido
//! —ni en el camino bueno ni en el de error—. El portapapeles ya lo tiene; el
//! diario no tiene por qué.

use std::process::{Command, Stdio};
use std::time::Duration;

/// Cuánto se espera, tras esconder la barra, antes de inyectar el Ctrl+V.
///
/// El compositor le devuelve el foco a la ventana previa de forma asíncrona
/// cuando la superficie de capa se esconde; sin este margen el Ctrl+V podría
/// salir mientras el foco todavía está volviendo. Es corto a propósito: el peor
/// caso de quedarse corto es que el pegado no caiga —y el texto siga copiado,
/// que es el fallback de siempre—, nunca perder el dato ni trabar la interfaz.
/// Por eso no es un número grande «seguro».
const ASENTAMIENTO: Duration = Duration::from_millis(60);

/// De fábrica el pegado en foco está apagado (opt-in).
const POR_DEFECTO: bool = false;

/// La clave de `vasak.conf`, bajo `launcher`. En inglés, como el resto del
/// archivo.
const CLAVE: &str = "pasteOnFocus";

/// Los ayudantes de inyección de teclas de Wayland que sabemos manejar.
///
/// `wtype` usa el protocolo de teclado virtual; `ydotool` usa `uinput` a través
/// de su demonio. Se prueba `wtype` primero por no necesitar un demonio ni
/// permisos de `uinput`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ayudante {
    Wtype,
    Ydotool,
}

impl Ayudante {
    /// El binario que se busca en el PATH. Es un nombre fijo del código, nunca
    /// algo que venga de la consulta ni de la configuración: lo que se spawnea
    /// no se arma con datos de afuera.
    const fn binario(self) -> &'static str {
        match self {
            Ayudante::Wtype => "wtype",
            Ayudante::Ydotool => "ydotool",
        }
    }

    /// El primer ayudante instalado, o `None` —y entonces se cae a sólo copiar.
    pub fn detectar() -> Option<Ayudante> {
        Self::detectar_en(&ruta_del_entorno())
    }

    /// Lo mismo recibiendo el PATH, para poder probarlo sin depender de lo que
    /// haya instalado en la máquina que corre las pruebas.
    pub fn detectar_en(path: &std::ffi::OsStr) -> Option<Ayudante> {
        [Ayudante::Wtype, Ayudante::Ydotool]
            .into_iter()
            .find(|ayudante| en_path(path, ayudante.binario()))
    }

    /// Arma el comando que manda Ctrl+V, sin spawnearlo.
    ///
    /// Separado de la inyección —como `comandos::comando_copiar`— para poder
    /// comprobar el programa y los argumentos sin disparar ninguna tecla. El
    /// texto a pegar NO viaja acá: ya está en el portapapeles, y esto sólo manda
    /// la combinación que lo pega. Los argumentos son constantes del código, no
    /// se interpola nada de afuera, y no hay shell de por medio.
    pub fn comando_pegar(self) -> Command {
        let mut comando = Command::new(self.binario());
        match self {
            // Mantener Ctrl, apretar y soltar `v`, soltar Ctrl. `-k` aprieta y
            // suelta una tecla por su nombre de keysym.
            Ayudante::Wtype => {
                comando.args(["-M", "ctrl", "-k", "v", "-m", "ctrl"]);
            }
            // Por keycodes del kernel: Ctrl izquierdo (29) y `v` (47), cada uno
            // con `:1` apretar y `:0` soltar, anidados como el Ctrl+V de arriba.
            Ayudante::Ydotool => {
                comando.args(["key", "29:1", "47:1", "47:0", "29:0"]);
            }
        }
        comando
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        comando
    }

    /// Inyecta el Ctrl+V, en otro hilo y tras el asentamiento.
    ///
    /// Fire-and-forget: el comando de Tauri vuelve enseguida y la interfaz no se
    /// traba. Si el ayudante falla —no está su demonio, no hay foco— el texto ya
    /// quedó en el portapapeles, así que el error no se reporta ni se loggea (y
    /// menos el contenido).
    ///
    /// Vuelve a mirar la generación recién después del asentamiento, justo antes
    /// de spawnear: una reapertura durante esos milisegundos sube la vigente y el
    /// foco ya no es el de antes, así que el pegado no cae en la ventana reabierta
    /// (#108). Angosta la carrera entre comprobar y spawnear al propio spawn, no
    /// la cierra; el peor caso que queda es el de siempre —no se pega, el texto ya
    /// está copiado—. `generacion` es la de la apertura en que se eligió la fila.
    pub fn inyectar(self, generacion: u64) {
        let mut comando = self.comando_pegar();
        std::thread::spawn(move || {
            std::thread::sleep(ASENTAMIENTO);
            if !sigue_vigente(generacion) {
                return;
            }
            if let Ok(mut hijo) = comando.spawn() {
                let _ = hijo.wait();
            }
        });
    }
}

/// Qué ayudante usar para pegar, o `None` si no hay que pegar.
///
/// Reúne las condiciones del opt-in en un solo lugar testeable, la puerta de
/// seguridad de la feature: con el toggle apagado no se pega aunque haya
/// ayudante; sin ayudante no se pega aunque esté prendido; y si la barra se
/// descartó —Escape o un clic en otra ventana— tampoco, porque el foco ya no es
/// el de antes y el pegado caería en la ventana equivocada (#84, hallazgo de
/// revisión). En todos los casos el texto ya quedó copiado —el fallback de
/// siempre—, así que no pegar nunca pierde el dato. Que el comando
/// `pegar_en_foco` sea un cascarón sobre esto deja cubierto por pruebas el único
/// punto que decide inyectar entrada sintética.
///
/// La última condición cierra el hueco de #108: el pegado va atado a la
/// generación de la apertura en que se eligió la fila (`generacion_del_pegado`),
/// y sólo cae si esa generación sigue siendo la vigente (`generacion_vigente`).
/// Una reapertura con la copia en vuelo sube la vigente, así que el pegado de la
/// interacción anterior deja de serlo —aunque esa reapertura haya limpiado la
/// marca de descarte—. Es el par en Rust del `pasteGen` de la interfaz.
pub fn ayudante_para_pegar(
    activado: bool,
    descartado: bool,
    generacion_del_pegado: u64,
    generacion_vigente: u64,
    ayudante: Option<Ayudante>,
) -> Option<Ayudante> {
    if activado && !descartado && generacion_del_pegado == generacion_vigente {
        ayudante
    } else {
        None
    }
}

/// Si `generacion` sigue siendo la de la apertura vigente de la ventana (#108).
///
/// El recheck que `inyectar` hace tras el asentamiento: una reapertura en esos
/// milisegundos sube la vigente y el foco ya no es el de antes, así que no se
/// pega. Separado del hilo —que sólo aporta el asentamiento y el spawn— para
/// dejar la decisión cubierta por pruebas, como `comando_pegar` dejó cubierto el
/// armado del comando y `ayudante_para_pegar` la puerta del opt-in.
fn sigue_vigente(generacion: u64) -> bool {
    crate::ventana::generacion() == generacion
}

/// El PATH del entorno, o vacío si no está.
fn ruta_del_entorno() -> std::ffi::OsString {
    std::env::var_os("PATH").unwrap_or_default()
}

/// Si `binario` existe como archivo en alguno de los directorios del `path`.
fn en_path(path: &std::ffi::OsStr, binario: &str) -> bool {
    std::env::split_paths(path).any(|dir| dir.join(binario).is_file())
}

/// Si el pegado en la ventana enfocada está activado.
///
/// Se lee de `vasak.conf` una vez al arrancar, como los prefijos; un cambio
/// desde Ajustes vale en la sesión siguiente. Opt-in: ver la cabecera del
/// módulo.
pub fn leer<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    use tauri_plugin_config_manager::ConfigManagerExt;

    let Ok(ruta) = app.config_manager().config_path() else {
        return POR_DEFECTO;
    };
    desde_ruta(&ruta)
}

/// Lee, parsea y resuelve el toggle de un `vasak.conf`.
///
/// Separado de `leer` para poder probarlo con un archivo real sin un
/// `AppHandle`. Un archivo que falta, ilegible o con JSON roto cae al valor de
/// fábrica: no tenerlo es lo normal, no una configuración mal hecha.
fn desde_ruta(ruta: &std::path::Path) -> bool {
    let texto = match std::fs::read_to_string(ruta) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return POR_DEFECTO,
        Err(e) => {
            eprintln!(
                "[vasak-prism] no pude leer {} ({e}): el pegado en foco queda de fábrica",
                ruta.display()
            );
            return POR_DEFECTO;
        }
    };

    match serde_json::from_str::<serde_json::Value>(&texto) {
        Ok(conf) => desde_vasak_conf(&conf),
        Err(e) => {
            eprintln!(
                "[vasak-prism] vasak.conf no es JSON válido ({e}): el pegado en foco queda de fábrica"
            );
            POR_DEFECTO
        }
    }
}

/// Resuelve el toggle desde el documento ya parseado.
///
/// Lee `launcher.pasteOnFocus`. Ausente —lo normal— o de un tipo que no es
/// booleano se queda con el valor de fábrica: una clave mal puesta no prende una
/// inyección de entrada por accidente.
pub fn desde_vasak_conf(conf: &serde_json::Value) -> bool {
    conf.get("launcher")
        .and_then(|launcher| launcher.get(CLAVE))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(POR_DEFECTO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::ffi::OsString;
    use std::path::PathBuf;

    /// Un directorio temporal propio de la prueba, vacío al empezar y borrado al
    /// soltarse. El nombre lleva el pid y la etiqueta: dos pruebas en paralelo
    /// no se pisan.
    struct DirTemporal(PathBuf);

    impl DirTemporal {
        fn nuevo(etiqueta: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "vasak-prism-pegar-{}-{etiqueta}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("no se pudo crear el dir temporal");
            DirTemporal(dir)
        }

        /// Un archivo vacío con ese nombre, como un binario instalado.
        fn con_binario(self, nombre: &str) -> Self {
            std::fs::write(self.0.join(nombre), b"").expect("no se pudo crear el archivo");
            self
        }

        fn path(&self) -> OsString {
            self.0.clone().into_os_string()
        }
    }

    impl Drop for DirTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn args_de(comando: &Command) -> Vec<String> {
        comando
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn comando_pegar_de_wtype_manda_ctrl_v_y_no_lleva_texto() {
        let comando = Ayudante::Wtype.comando_pegar();
        assert_eq!(comando.get_program(), "wtype");
        // Mantener ctrl, apretar `v`, soltar ctrl: el texto va por el
        // portapapeles, no por argumento.
        assert_eq!(args_de(&comando), ["-M", "ctrl", "-k", "v", "-m", "ctrl"]);
    }

    #[test]
    fn comando_pegar_de_ydotool_manda_ctrl_v_por_keycodes() {
        let comando = Ayudante::Ydotool.comando_pegar();
        assert_eq!(comando.get_program(), "ydotool");
        assert_eq!(args_de(&comando), ["key", "29:1", "47:1", "47:0", "29:0"]);
    }

    #[test]
    fn detectar_encuentra_wtype_cuando_es_el_unico() {
        let dir = DirTemporal::nuevo("solo-wtype").con_binario("wtype");
        assert_eq!(Ayudante::detectar_en(&dir.path()), Some(Ayudante::Wtype));
    }

    #[test]
    fn detectar_encuentra_ydotool_cuando_es_el_unico() {
        let dir = DirTemporal::nuevo("solo-ydotool").con_binario("ydotool");
        assert_eq!(Ayudante::detectar_en(&dir.path()), Some(Ayudante::Ydotool));
    }

    #[test]
    fn detectar_prefiere_wtype_si_estan_los_dos() {
        let dir = DirTemporal::nuevo("ambos")
            .con_binario("ydotool")
            .con_binario("wtype");
        assert_eq!(Ayudante::detectar_en(&dir.path()), Some(Ayudante::Wtype));
    }

    #[test]
    fn detectar_sin_ayudante_devuelve_none_y_se_cae_a_solo_copiar() {
        let dir = DirTemporal::nuevo("ninguno").con_binario("otra-cosa");
        assert_eq!(Ayudante::detectar_en(&dir.path()), None);
        assert_eq!(Ayudante::detectar_en(std::ffi::OsStr::new("")), None);
    }

    #[test]
    fn detectar_recorre_todos_los_directorios_del_path() {
        let vacio = DirTemporal::nuevo("path-vacio");
        let con = DirTemporal::nuevo("path-con").con_binario("ydotool");
        let path = std::env::join_paths([vacio.0.clone(), con.0.clone()]).unwrap();
        assert_eq!(Ayudante::detectar_en(&path), Some(Ayudante::Ydotool));
    }

    #[test]
    fn la_puerta_no_pega_con_el_toggle_apagado_aunque_haya_ayudante() {
        assert_eq!(
            ayudante_para_pegar(false, false, 1, 1, Some(Ayudante::Wtype)),
            None
        );
        assert_eq!(
            ayudante_para_pegar(false, false, 1, 1, Some(Ayudante::Ydotool)),
            None
        );
    }

    #[test]
    fn la_puerta_no_pega_sin_ayudante_aunque_el_toggle_este_prendido() {
        assert_eq!(ayudante_para_pegar(true, false, 1, 1, None), None);
    }

    #[test]
    fn la_puerta_no_pega_con_el_toggle_apagado_y_sin_ayudante() {
        assert_eq!(ayudante_para_pegar(false, false, 1, 1, None), None);
    }

    #[test]
    fn la_puerta_deja_pasar_al_ayudante_con_el_toggle_prendido() {
        assert_eq!(
            ayudante_para_pegar(true, false, 1, 1, Some(Ayudante::Wtype)),
            Some(Ayudante::Wtype)
        );
        assert_eq!(
            ayudante_para_pegar(true, false, 1, 1, Some(Ayudante::Ydotool)),
            Some(Ayudante::Ydotool)
        );
    }

    #[test]
    fn la_puerta_no_pega_si_la_barra_se_descarto_aunque_haya_ayudante_y_toggle() {
        assert_eq!(
            ayudante_para_pegar(true, true, 1, 1, Some(Ayudante::Wtype)),
            None
        );
        assert_eq!(
            ayudante_para_pegar(true, true, 1, 1, Some(Ayudante::Ydotool)),
            None
        );
    }

    #[test]
    fn la_puerta_pega_si_la_barra_no_se_descarto() {
        assert_eq!(
            ayudante_para_pegar(true, false, 1, 1, Some(Ayudante::Wtype)),
            Some(Ayudante::Wtype)
        );
    }

    #[test]
    fn la_puerta_no_pega_un_pegado_de_una_apertura_anterior_tras_reabrir() {
        // #108: descartar y reabrir con la copia en vuelo sube la generación
        // vigente (1 -> 2) y limpia la marca de descarte; el pegado encolado en la
        // interacción previa no debe caer en la ventana que quede enfocada.
        assert_eq!(
            ayudante_para_pegar(true, false, 1, 2, Some(Ayudante::Wtype)),
            None
        );
        assert_eq!(
            ayudante_para_pegar(true, false, 1, 2, Some(Ayudante::Ydotool)),
            None
        );
    }

    #[test]
    fn la_puerta_pega_si_la_generacion_del_pegado_es_la_vigente() {
        assert_eq!(
            ayudante_para_pegar(true, false, 2, 2, Some(Ayudante::Wtype)),
            Some(Ayudante::Wtype)
        );
        assert_eq!(
            ayudante_para_pegar(true, false, 2, 2, Some(Ayudante::Ydotool)),
            Some(Ayudante::Ydotool)
        );
    }

    #[test]
    fn la_puerta_no_pega_con_una_generacion_que_no_es_la_vigente_aunque_sea_mayor() {
        assert_eq!(
            ayudante_para_pegar(true, false, 3, 2, Some(Ayudante::Wtype)),
            None
        );
    }

    #[test]
    fn la_generacion_vigente_no_salva_a_un_pegado_descartado_o_apagado() {
        assert_eq!(
            ayudante_para_pegar(true, true, 2, 2, Some(Ayudante::Wtype)),
            None
        );
        assert_eq!(
            ayudante_para_pegar(false, false, 2, 2, Some(Ayudante::Wtype)),
            None
        );
    }

    #[test]
    fn el_pegado_viene_apagado_sin_la_seccion_launcher() {
        assert!(!desde_vasak_conf(&json!({})));
        assert!(!desde_vasak_conf(&json!({"otra": {"pasteOnFocus": true}})));
    }

    #[test]
    fn el_pegado_viene_apagado_sin_la_clave() {
        assert!(!desde_vasak_conf(&json!({"launcher": {}})));
        assert!(!desde_vasak_conf(&json!({"launcher": {"otra": true}})));
    }

    #[test]
    fn una_clave_que_no_es_booleana_no_prende_el_pegado() {
        for malo in [
            json!(1),
            json!("true"),
            json!(null),
            json!([true]),
            json!({}),
        ] {
            assert!(
                !desde_vasak_conf(&json!({"launcher": {"pasteOnFocus": malo}})),
                "{malo} no tenía que prender el pegado"
            );
        }
    }

    #[test]
    fn el_pegado_apagado_a_mano_queda_apagado() {
        assert!(!desde_vasak_conf(
            &json!({"launcher": {"pasteOnFocus": false}})
        ));
    }

    #[test]
    fn el_pegado_se_prende_solo_con_true() {
        assert!(desde_vasak_conf(
            &json!({"launcher": {"pasteOnFocus": true}})
        ));
    }

    #[test]
    fn desde_ruta_con_archivo_inexistente_es_el_valor_de_fabrica() {
        let dir = DirTemporal::nuevo("ruta-falta");
        assert!(!desde_ruta(&dir.0.join("no-existe.conf")));
    }

    #[test]
    fn desde_ruta_con_json_roto_es_el_valor_de_fabrica() {
        let dir = DirTemporal::nuevo("ruta-roto");
        let ruta = dir.0.join("vasak.conf");
        std::fs::write(&ruta, "{ esto no es json").unwrap();
        assert!(!desde_ruta(&ruta));
    }

    #[test]
    fn desde_ruta_con_un_archivo_ilegible_es_el_valor_de_fabrica() {
        // Un directorio donde se espera el archivo: existe pero no se puede leer
        // como texto, que no es el «no existe» normal.
        let dir = DirTemporal::nuevo("ruta-ilegible");
        assert!(!desde_ruta(&dir.0));
    }

    #[test]
    fn desde_ruta_lee_el_toggle_prendido_del_archivo() {
        let dir = DirTemporal::nuevo("ruta-true");
        let ruta = dir.0.join("vasak.conf");
        std::fs::write(&ruta, r#"{"launcher":{"pasteOnFocus":true}}"#).unwrap();
        assert!(desde_ruta(&ruta));
    }

    #[test]
    fn desde_ruta_lee_el_toggle_apagado_del_archivo() {
        let dir = DirTemporal::nuevo("ruta-false");
        let ruta = dir.0.join("vasak.conf");
        std::fs::write(&ruta, r#"{"launcher":{"pasteOnFocus":false}}"#).unwrap();
        assert!(!desde_ruta(&ruta));
    }

    #[test]
    fn sigue_vigente_solo_con_la_generacion_de_la_apertura_vigente() {
        let vigente = crate::ventana::generacion();
        assert!(sigue_vigente(vigente));
        assert!(!sigue_vigente(vigente.wrapping_add(1)));
    }
}
