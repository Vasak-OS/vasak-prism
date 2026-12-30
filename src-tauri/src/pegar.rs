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
    pub fn inyectar(self) {
        let mut comando = self.comando_pegar();
        std::thread::spawn(move || {
            std::thread::sleep(ASENTAMIENTO);
            if let Ok(mut hijo) = comando.spawn() {
                let _ = hijo.wait();
            }
        });
    }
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
