//! Cerrar un proceso, o liberar un puerto cerrando lo que lo escucha.
//!
//! Con el prefijo de procesos adelante —de fábrica `!`, configurable como los
//! demás (#85)—. Es, como la shell, una parte filosa del lanzador: elegir una
//! fila **mata un proceso**, así que va detrás de un prefijo explícito y la fila
//! lo dice con todas las letras. Nadie termina nada sin escribir el prefijo y
//! elegir el proceso de una lista.
//!
//! # Dos preguntas, un prefijo
//!
//! Lo que se escribe después del prefijo se interpreta así:
//!
//! - `!firefox` — los procesos cuyo nombre contiene «firefox».
//! - `!1234` — el proceso con PID 1234 (un número suelto es un PID, no un
//!   puerto: el puerto se marca aparte).
//! - `!:8080` — el proceso que escucha en el puerto 8080. El `:` es como se
//!   escribe un puerto en todos lados, y marcarlo evita la ambigüedad de un
//!   número que podría ser un PID o un puerto.
//!
//! # Qué se prueba y qué no
//!
//! Todo lo que decide **qué** se muestra es puro y se prueba: interpretar lo
//! escrito, derivar el nombre de un proceso de su `cmdline`, filtrar y ordenar
//! por la consulta, parsear una fila de `/proc/net/tcp` para sacar puerto e
//! inodo, y armar las filas. Lo que toca el sistema —recorrer `/proc`, mapear un
//! inodo a su PID, y mandar la señal— es un envoltorio fino encima de eso, y no
//! se prueba contra la máquina de verdad porque sería una prueba que depende de
//! qué haya corriendo.

use std::path::Path;

use crate::catalogo::aplicacion::{Origen, Resultado};
use crate::catalogo::puntaje;

use super::prefijos::Prefijos;
use super::puntaje_de_prefijo;

/// Un icono que representa un programa en ejecución.
const ICONO_PROCESO: &str = "application-x-executable";
/// Un icono de puerto de red.
const ICONO_PUERTO: &str = "network-wired";

/// El estado TCP «LISTEN» en `/proc/net/tcp` (hexadecimal `0A`): un socket que
/// escucha conexiones. Es el que ocupa un puerto que a alguien le interesa
/// liberar.
const TCP_LISTEN: u8 = 0x0A;
/// Los estados de un socket UDP que ocupa su puerto. No hay «escuchar» en UDP:
/// un socket recién abierto está en `07` (sin par remoto), y después de un
/// `connect()` pasa a `01` conservando el mismo puerto. Los dos lo reservan, así
/// que los dos cuentan: filtrar sólo `07` escondería al dueño de un socket
/// conectado.
const UDP_ESTADOS: [u8; 2] = [0x07, 0x01];

/// Un proceso, con lo justo para mostrarlo y cerrarlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proceso {
    /// El identificador del proceso. Lo que se le pasa a `kill(2)`.
    pub pid: u32,
    /// Cómo se llama, para mostrarlo y para buscarlo.
    pub nombre: String,
}

/// Cómo se interpreta lo escrito después del prefijo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consulta<'a> {
    /// Nada todavía: el prefijo solo. No devuelve filas, pero deja que la
    /// interfaz diga en qué modo está.
    Vacia,
    /// Un puerto, marcado con `:`.
    Puerto(u16),
    /// Un nombre o un PID.
    Texto(&'a str),
}

/// Saca el prefijo de procesos de lo escrito, si está.
///
/// `None` significa «esto no es para este proveedor». Se compara sin distinguir
/// mayúsculas ASCII, igual que el resto de los prefijos: si el prefijo es `k`,
/// tanto `k algo` como `K algo` entran acá.
pub fn desprefijar<'a>(prefijos: &Prefijos, consulta: &'a str) -> Option<&'a str> {
    let consulta = consulta.trim_start();
    let mut caracteres = consulta.chars();
    let primero = caracteres.next()?;
    primero
        .eq_ignore_ascii_case(&prefijos.procesos)
        .then_some(caracteres.as_str())
}

/// Interpreta lo escrito después del prefijo.
///
/// Un número suelto es un PID y no un puerto: el puerto se marca con `:`, que es
/// como se escribe en todos lados. Sin esa marca, `!8080` sería ambiguo —un PID
/// o un puerto— y cerrar lo que no era es justo lo que no puede pasar acá.
pub fn interpretar(resto: &str) -> Consulta<'_> {
    let resto = resto.trim();
    if resto.is_empty() {
        return Consulta::Vacia;
    }

    if let Some(numero) = resto.strip_prefix(':') {
        // `:8080` es un puerto; `:`, `:0` o `:abc` no son nada que se pueda
        // cerrar, así que no devuelven filas en vez de caer a buscar por nombre
        // el texto literal «:abc», que no encontraría nada igual.
        return match numero.trim().parse::<u16>() {
            Ok(puerto) if puerto >= 1 => Consulta::Puerto(puerto),
            _ => Consulta::Vacia,
        };
    }

    Consulta::Texto(resto)
}

/// Deriva el nombre que se muestra de un proceso a partir de su `cmdline` y su
/// `comm`.
///
/// El `comm` del núcleo se corta a quince caracteres —`gnome-control-center` se
/// ve `gnome-control-c`—, y en un lanzador donde se escribe el nombre para
/// encontrarlo eso arruina la búsqueda. El `cmdline` trae el nombre entero: su
/// primer argumento es la ruta del ejecutable, y el último tramo de esa ruta es
/// el nombre. Si no hay `cmdline` —un hilo del núcleo, un zombi—, queda el
/// `comm`, que es lo único que hay.
pub fn nombre_de_proceso(cmdline: &[u8], comm: &str) -> String {
    // El `cmdline` son los argumentos separados por NUL. El primero es el
    // ejecutable; lo que sigue no interesa para el nombre.
    let argv0 = cmdline.split(|&byte| byte == 0).next().unwrap_or(&[]);
    let argv0 = String::from_utf8_lossy(argv0);
    let argv0 = argv0.trim();

    if !argv0.is_empty() {
        // El último tramo de la ruta: `/usr/lib/firefox/firefox` es «firefox».
        // Si no hay barra, es el nombre tal cual.
        let base = argv0.rsplit('/').next().unwrap_or(argv0).trim();
        if !base.is_empty() {
            return base.to_string();
        }
    }

    comm.trim().to_string()
}

/// Los procesos cuyo nombre o PID coincide con lo escrito, ordenados y armados
/// como filas.
///
/// Un texto que es todo dígitos busca **sólo** por PID: el exacto manda y el que
/// empieza con lo escrito cuenta menos, y el nombre no entra —si «7» también
/// puntuara nombres, un proceso llamado «7z» le ganaría al PID 7—. Cualquier
/// otro texto busca por nombre con el mismo puntaje que el resto del lanzador,
/// así «fire» encuentra a Firefox.
pub fn coincidencias(procesos: &[Proceso], texto: &str, limite: usize) -> Vec<Resultado> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Vec::new();
    }
    let por_pid = texto.bytes().all(|byte| byte.is_ascii_digit());

    let mut filas: Vec<Resultado> = procesos
        .iter()
        .filter_map(|proceso| {
            let base = if por_pid {
                puntaje_de_pid(proceso.pid, texto)
            } else {
                puntaje::puntaje(texto, &proceso.nombre)
            };
            (base > 0.0).then(|| fila_de_proceso(proceso, base))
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

/// Cuánto vale la coincidencia por PID. Cero si no pega con este PID. Se llama
/// sólo cuando lo escrito es todo dígitos.
fn puntaje_de_pid(pid: u32, texto: &str) -> f64 {
    let pid = pid.to_string();
    if pid == texto {
        100.0
    } else if pid.starts_with(texto) {
        // Que empiece con lo escrito ayuda mientras se tipea, pero vale menos
        // que el PID entero: escribir «12» no debería tapar al PID 12 con el
        // 1234 sólo porque los dos empiezan igual.
        80.0
    } else {
        0.0
    }
}

/// Una fila para cerrar un proceso.
fn fila_de_proceso(proceso: &Proceso, base: f64) -> Resultado {
    Resultado {
        id: proceso.pid.to_string(),
        accion: None,
        titulo: proceso.nombre.clone(),
        subtitulo: Some("lanzador.cerrarProceso".to_string()),
        subtitulo_dato: Some(proceso.pid.to_string()),
        icono: Some(ICONO_PROCESO.to_string()),
        puntaje: puntaje_de_prefijo(base),
        origen: Origen::Proceso,
    }
}

/// Una fila para liberar un puerto cerrando el proceso que lo tiene.
pub fn fila_de_puerto(proceso: &Proceso, puerto: u16) -> Resultado {
    Resultado {
        id: proceso.pid.to_string(),
        accion: None,
        titulo: proceso.nombre.clone(),
        subtitulo: Some("lanzador.liberarPuerto".to_string()),
        subtitulo_dato: Some(puerto.to_string()),
        icono: Some(ICONO_PUERTO.to_string()),
        puntaje: puntaje_de_prefijo(100.0),
        origen: Origen::Proceso,
    }
}

/// Una fila de `/proc/net/tcp` (o `udp`, `tcp6`, `udp6`), con lo que hace falta
/// para saber quién ocupa un puerto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FilaNet {
    /// El puerto local, ya pasado de hexadecimal.
    puerto: u16,
    /// El estado del socket (hexadecimal en el archivo): `0A` es LISTEN en TCP.
    estado: u8,
    /// El inodo del socket, que es lo que ata la conexión a un proceso.
    inodo: u64,
}

/// Parsea una fila de `/proc/net/tcp` y similares.
///
/// El formato es el mismo para IPv4 e IPv6 y para TCP y UDP: la dirección local
/// está en la segunda columna como `HEX_IP:HEX_PUERTO`, el estado en la cuarta y
/// el inodo en la décima. La IP no interesa —da igual en qué interfaz escuche—,
/// sólo el puerto. `None` para el encabezado y cualquier línea que no tenga esa
/// forma.
fn parsear_fila_net(linea: &str) -> Option<FilaNet> {
    let mut columnas = linea.split_whitespace();
    let _sl = columnas.next()?;
    let direccion_local = columnas.next()?;
    let _direccion_remota = columnas.next()?;
    let estado = columnas.next()?;
    // Entre el estado y el inodo hay cinco columnas (las dos colas, los dos
    // temporizadores, los reintentos, el uid y el timeout, con pares pegados por
    // `:`) que no se usan.
    let inodo = columnas.nth(5)?;

    let puerto_hex = direccion_local.rsplit(':').next()?;
    let puerto = u16::from_str_radix(puerto_hex, 16).ok()?;
    let estado = u8::from_str_radix(estado, 16).ok()?;
    let inodo = inodo.parse::<u64>().ok()?;

    Some(FilaNet {
        puerto,
        estado,
        inodo,
    })
}

/// Los inodos de los sockets que ocupan un puerto, en el orden del archivo
/// `/proc/net/*`.
///
/// `estados` dice qué estados cuentan: `[0A]` para el LISTEN de TCP, `[07, 01]`
/// para UDP. Un inodo cero es un socket sin proceso dueño (del núcleo) y no
/// sirve para cerrar nada, así que no cuenta. Devuelve **todos** los que
/// matchean, no el primero: un puerto puede tener más de un socket, y que el
/// primero no tenga dueño visible no quiere decir que ninguno lo tenga.
fn inodos_en_puerto(contenido: &str, puerto: u16, estados: &[u8]) -> Vec<u64> {
    contenido
        .lines()
        .filter_map(parsear_fila_net)
        .filter(|fila| fila.puerto == puerto && fila.inodo != 0 && estados.contains(&fila.estado))
        .map(|fila| fila.inodo)
        .collect()
}

// --- De acá para abajo, lo que toca el sistema. No se prueba contra la máquina
// --- de verdad: sería una prueba que depende de qué esté corriendo.

/// Cuánto dura la lista de procesos antes de volver a leerla.
///
/// Recorrer `/proc` en cada tecla sería leer cientos de archivos por letra, y lo
/// que está corriendo no cambia en medio de una palabra. Dos segundos, como la
/// caché de ventanas: más de lo que tarda alguien en escribir, menos de lo que
/// se nota.
const VIGENCIA: std::time::Duration = std::time::Duration::from_secs(2);

/// La lista de procesos, sin recorrer `/proc` más de lo necesario.
pub struct Cache {
    procesos: Vec<Proceso>,
    leido: Option<std::time::Instant>,
}

impl Default for Cache {
    fn default() -> Self {
        Self::nueva()
    }
}

impl Cache {
    pub fn nueva() -> Self {
        Self {
            procesos: Vec::new(),
            leido: None,
        }
    }

    pub fn lista(&mut self) -> &[Proceso] {
        let vencida = self
            .leido
            .map(|cuando| cuando.elapsed() > VIGENCIA)
            .unwrap_or(true);
        if vencida {
            self.procesos = listar_procesos();
            self.leido = Some(std::time::Instant::now());
        }
        &self.procesos
    }
}

/// La raíz de los archivos del núcleo. Siempre `/proc`, salvo en las pruebas,
/// que le pasan un árbol armado a mano para no depender de qué esté corriendo.
const PROC: &str = "/proc";

/// Contesta lo que corresponda al prefijo de procesos.
///
/// Es el envoltorio que ata lo puro con el sistema: saca la lista de la caché y,
/// para un puerto, le da a `armar` cómo resolver quién lo ocupa. La decisión
/// —qué se muestra en cada caso— vive en `armar`, que es pura.
pub fn responder(resto: &str, cache: &mut Cache, limite: usize) -> Vec<Resultado> {
    let proc = Path::new(PROC);
    let procesos = cache.lista();
    armar(
        resto,
        procesos,
        |puerto| proceso_del_puerto(proc, puerto, procesos),
        limite,
    )
}

/// Arma la respuesta a partir de lo escrito, sin tocar el sistema.
///
/// `buscar_puerto` es quien sí lo toca —y en las pruebas, quien no—: devuelve el
/// proceso que ocupa un puerto, o nada. Separar esto deja probar la decisión
/// entera (vacío, texto, puerto que está, puerto que no) sin un `/proc` real.
fn armar(
    resto: &str,
    procesos: &[Proceso],
    buscar_puerto: impl FnOnce(u16) -> Option<Proceso>,
    limite: usize,
) -> Vec<Resultado> {
    match interpretar(resto) {
        Consulta::Vacia => Vec::new(),
        Consulta::Texto(texto) => coincidencias(procesos, texto, limite),
        // Con límite cero no se devuelve nada, ni se va a buscar quién ocupa el
        // puerto: `comandos::buscar` devuelve estas filas tal cual, sin pasar
        // por su propio recorte, así que el límite se respeta acá.
        Consulta::Puerto(_) if limite == 0 => Vec::new(),
        Consulta::Puerto(puerto) => buscar_puerto(puerto)
            .map(|proceso| vec![fila_de_puerto(&proceso, puerto)])
            .unwrap_or_default(),
    }
}

/// El proceso que ocupa un puerto: quién lo escucha y cómo se llama.
fn proceso_del_puerto(proc: &Path, puerto: u16, lista: &[Proceso]) -> Option<Proceso> {
    let pid = pid_en_puerto(proc, puerto)?;
    Some(proceso_de(proc, pid, lista))
}

/// El proceso de un PID que ocupa un puerto: su nombre de ahora.
///
/// Se lee del `/proc` del momento y no de la caché: el PID lo acaba de encontrar
/// un escaneo fresco de `/proc/net`, y en los dos segundos que la lista puede
/// tener de atraso ese PID pudo haber sido reusado o haber hecho `exec` de otro
/// programa. Mostrar el nombre viejo antes de una acción que lo cierra sería
/// etiquetar mal lo que se va a matar. Si no se puede leer, cae a la lista
/// cacheada; si tampoco está, el PID solo alcanza para mostrar la fila.
fn proceso_de(proc: &Path, pid: u32, lista: &[Proceso]) -> Proceso {
    leer_proceso(proc, pid)
        .or_else(|| lista.iter().find(|proceso| proceso.pid == pid).cloned())
        .unwrap_or(Proceso {
            pid,
            nombre: format!("PID {pid}"),
        })
}

/// Recorre el árbol de `/proc` y arma la lista de procesos.
fn listar_procesos() -> Vec<Proceso> {
    listar_procesos_en(Path::new(PROC))
}

/// Como `listar_procesos`, con la raíz explícita para poder probarlo con un
/// árbol de mentira.
fn listar_procesos_en(proc: &Path) -> Vec<Proceso> {
    let Ok(entradas) = std::fs::read_dir(proc) else {
        return Vec::new();
    };

    entradas
        .flatten()
        .filter_map(|entrada| {
            let pid = entrada.file_name().to_str()?.parse::<u32>().ok()?;
            leer_proceso(proc, pid)
        })
        .collect()
}

/// Lee un proceso de `<proc>/<pid>`. `None` si ya no está o no tiene nombre.
fn leer_proceso(proc: &Path, pid: u32) -> Option<Proceso> {
    let base = proc.join(pid.to_string());
    let cmdline = std::fs::read(base.join("cmdline")).unwrap_or_default();
    let comm = std::fs::read_to_string(base.join("comm")).unwrap_or_default();
    let nombre = nombre_de_proceso(&cmdline, comm.trim());
    (!nombre.is_empty()).then_some(Proceso { pid, nombre })
}

/// El PID que ocupa un puerto, o `None` si no lo ocupa nadie que se pueda cerrar.
///
/// Mira los cuatro archivos de `<proc>/net` —TCP y UDP, IPv4 e IPv6—, saca el
/// inodo del socket que tiene el puerto, y busca su dueño entre los descriptores
/// abiertos de cada proceso. Prueba los inodos en orden —el TCP que escucha
/// primero, que es el caso normal— y se queda con el **primero cuyo dueño se
/// puede resolver**: si un socket es de otro usuario y sus descriptores no se
/// pueden mirar, sigue con el siguiente —en la misma tabla y en las otras— en
/// vez de rendirse, que si no dejaría sin contestar un puerto que sí tiene un
/// dueño visible en otra fila.
fn pid_en_puerto(proc: &Path, puerto: u16) -> Option<u32> {
    let net = proc.join("net");
    let tcp = ["tcp", "tcp6"]
        .into_iter()
        .flat_map(|archivo| leer_inodos(&net.join(archivo), puerto, &[TCP_LISTEN]));
    let udp = ["udp", "udp6"]
        .into_iter()
        .flat_map(|archivo| leer_inodos(&net.join(archivo), puerto, &UDP_ESTADOS));

    tcp.chain(udp).find_map(|inodo| pid_del_inodo(proc, inodo))
}

/// Lee un archivo de `net` y saca los inodos del puerto.
fn leer_inodos(ruta: &Path, puerto: u16, estados: &[u8]) -> Vec<u64> {
    std::fs::read_to_string(ruta)
        .map(|contenido| inodos_en_puerto(&contenido, puerto, estados))
        .unwrap_or_default()
}

/// El PID que tiene abierto un inodo de socket.
///
/// Un socket aparece en `<proc>/<pid>/fd/<n>` como un enlace a `socket:[INODO]`.
/// Se recorren los procesos hasta encontrar el que lo tiene.
fn pid_del_inodo(proc: &Path, inodo: u64) -> Option<u32> {
    let objetivo = format!("socket:[{inodo}]");
    let entradas = std::fs::read_dir(proc).ok()?;

    for entrada in entradas.flatten() {
        let Some(pid) = entrada
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(descriptores) = std::fs::read_dir(proc.join(pid.to_string()).join("fd")) else {
            // De otro usuario: no se pueden mirar sus descriptores. No es un
            // error, sólo no es suyo.
            continue;
        };
        for descriptor in descriptores.flatten() {
            if std::fs::read_link(descriptor.path())
                .map(|destino| destino.to_string_lossy() == objetivo)
                .unwrap_or(false)
            {
                return Some(pid);
            }
        }
    }
    None
}

/// Le manda `SIGTERM` al proceso.
///
/// `SIGTERM` y no `SIGKILL`: es la señal con la que un programa puede cerrar sus
/// cosas antes de irse. Baja a `kill(2)` para distinguir por el errno los dos
/// fallos que al usuario le importan —no tener permiso (otro usuario) y que el
/// proceso ya no exista—, que es lo que pide la regla de «nunca roto»: un error
/// claro en vez de un fallo mudo.
pub fn matar(pid: u32) -> Result<(), String> {
    // Un PID tiene que ser positivo y entrar en un `pid_t`. `kill(0, …)` le
    // pega a todo el grupo y `kill(-1, …)` a todos los procesos: dejar pasar un
    // cero o un número gigante que se envuelve sería un desastre silencioso.
    if pid < 1 || pid > i32::MAX as u32 {
        return Err("lanzador.cierrePidInvalido".to_string());
    }

    // SAFETY: `kill` no toca memoria de este proceso; con el PID validado, lo
    // peor que puede pasar es que la señal no llegue, y eso vuelve en el errno.
    let resultado = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    if resultado == 0 {
        return Ok(());
    }

    // El error se devuelve como clave de i18n, no como prosa: lo muestra el
    // lanzador, que está traducido, igual que los subtítulos de las filas.
    let clave = match std::io::Error::last_os_error().raw_os_error() {
        Some(codigo) if codigo == libc::EPERM => "lanzador.cierreSinPermiso",
        Some(codigo) if codigo == libc::ESRCH => "lanzador.cierreYaNoExiste",
        _ => "lanzador.cierreFallo",
    };
    Err(clave.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proceso(pid: u32, nombre: &str) -> Proceso {
        Proceso {
            pid,
            nombre: nombre.to_string(),
        }
    }

    fn lista() -> Vec<Proceso> {
        vec![
            proceso(1, "systemd"),
            proceso(12, "dbus-daemon"),
            proceso(1234, "firefox"),
            proceso(4321, "firefox-esr"),
            proceso(9000, "vasak-prism"),
        ]
    }

    fn pids(filas: &[Resultado]) -> Vec<&str> {
        filas.iter().map(|fila| fila.id.as_str()).collect()
    }

    // --- interpretar ----------------------------------------------------------

    #[test]
    fn sin_nada_escrito_la_consulta_esta_vacia() {
        assert_eq!(interpretar(""), Consulta::Vacia);
        assert_eq!(interpretar("   "), Consulta::Vacia);
    }

    #[test]
    fn dos_puntos_y_un_numero_es_un_puerto() {
        assert_eq!(interpretar(":8080"), Consulta::Puerto(8080));
        assert_eq!(interpretar(":1"), Consulta::Puerto(1));
        assert_eq!(interpretar(":65535"), Consulta::Puerto(65535));
    }

    #[test]
    fn un_numero_suelto_es_un_pid_y_no_un_puerto() {
        assert_eq!(interpretar("8080"), Consulta::Texto("8080"));
        assert_eq!(interpretar("1234"), Consulta::Texto("1234"));
    }

    #[test]
    fn un_nombre_es_texto() {
        assert_eq!(interpretar("firefox"), Consulta::Texto("firefox"));
    }

    #[test]
    fn interpretar_recorta_los_espacios_de_los_costados() {
        assert_eq!(interpretar("  firefox  "), Consulta::Texto("firefox"));
        assert_eq!(interpretar("  :8080 "), Consulta::Puerto(8080));
        assert_eq!(interpretar(": 8080"), Consulta::Puerto(8080));
    }

    #[test]
    fn un_puerto_cero_o_roto_no_devuelve_nada() {
        assert_eq!(interpretar(":0"), Consulta::Vacia);
        assert_eq!(interpretar(":"), Consulta::Vacia);
        assert_eq!(interpretar(":abc"), Consulta::Vacia);
        assert_eq!(interpretar(":-1"), Consulta::Vacia);
        assert_eq!(interpretar(":80x"), Consulta::Vacia);
    }

    #[test]
    fn un_puerto_fuera_de_rango_no_devuelve_nada() {
        assert_eq!(interpretar(":65536"), Consulta::Vacia);
        assert_eq!(interpretar(":99999999999"), Consulta::Vacia);
    }

    // --- nombre_de_proceso ----------------------------------------------------

    #[test]
    fn el_nombre_es_el_ultimo_tramo_del_primer_argumento() {
        assert_eq!(
            nombre_de_proceso(b"/usr/lib/firefox/firefox\0--new-window\0", "firefox"),
            "firefox"
        );
    }

    #[test]
    fn el_cmdline_gana_al_comm_cortado_a_quince_caracteres() {
        assert_eq!(
            nombre_de_proceso(b"/usr/bin/gnome-control-center\0", "gnome-control-c"),
            "gnome-control-center"
        );
    }

    #[test]
    fn sin_ruta_el_nombre_es_el_primer_argumento_tal_cual() {
        assert_eq!(nombre_de_proceso(b"htop\0-d\x005\0", "htop"), "htop");
    }

    #[test]
    fn solo_cuenta_el_primer_argumento() {
        assert_eq!(
            nombre_de_proceso(b"python3\0/opt/app/servidor.py\0", "python3"),
            "python3"
        );
    }

    #[test]
    fn sin_cmdline_cae_al_comm() {
        assert_eq!(nombre_de_proceso(b"", "kworker/0:1"), "kworker/0:1");
        assert_eq!(nombre_de_proceso(b"\0\0", "kthreadd"), "kthreadd");
    }

    #[test]
    fn un_cmdline_que_termina_en_barra_cae_al_comm() {
        assert_eq!(nombre_de_proceso(b"/usr/bin/\0", "algo"), "algo");
    }

    #[test]
    fn el_comm_se_recorta() {
        assert_eq!(nombre_de_proceso(b"", "  bash \n"), "bash");
    }

    // --- coincidencias --------------------------------------------------------

    #[test]
    fn por_nombre_encuentra_los_que_contienen_el_texto() {
        let filas = coincidencias(&lista(), "firefox", 10);
        let pids = pids(&filas);
        assert!(pids.contains(&"1234"), "{pids:?}");
        assert!(pids.contains(&"4321"), "{pids:?}");
        assert!(!pids.contains(&"1"), "{pids:?}");
        assert!(!pids.contains(&"9000"), "{pids:?}");
    }

    #[test]
    fn un_texto_que_no_esta_no_devuelve_filas() {
        assert!(coincidencias(&lista(), "zzzzqq", 10).is_empty());
        assert!(coincidencias(&lista(), "", 10).is_empty());
        assert!(coincidencias(&lista(), "   ", 10).is_empty());
    }

    #[test]
    fn el_nombre_exacto_va_antes_que_uno_que_lo_contiene() {
        let filas = coincidencias(&lista(), "firefox", 10);
        assert_eq!(filas[0].id, "1234", "{:?}", pids(&filas));
    }

    #[test]
    fn por_pid_el_exacto_manda_sobre_el_que_empieza_igual() {
        let procesos = vec![
            proceso(1234, "aaa"),
            proceso(12, "zzz"),
            proceso(123, "bbb"),
        ];
        let filas = coincidencias(&procesos, "12", 10);
        assert_eq!(filas[0].id, "12", "{:?}", pids(&filas));
        // Los nombres hacen que, de empatar, ganara otro: manda el puntaje.
        // Los que sólo empiezan con «12» también están, detrás.
        assert!(pids(&filas).contains(&"1234"));
        assert!(pids(&filas).contains(&"123"));
    }

    #[test]
    fn por_pid_no_entra_el_que_no_empieza_con_lo_escrito() {
        let filas = coincidencias(&lista(), "9", 10);
        assert_eq!(pids(&filas), vec!["9000"]);
    }

    #[test]
    fn un_numero_busca_solo_por_pid_y_no_por_nombre() {
        // «7z» tiene el PID 9000: por nombre empieza con «7», y antes le ganaba
        // (o le competía) al PID 7 de verdad. Con un número, el nombre no entra.
        let procesos = vec![
            proceso(9000, "7z"),
            proceso(7, "init"),
            proceso(70, "zzz"),
            proceso(8, "7zip-helper"),
        ];
        let filas = coincidencias(&procesos, "7", 10);
        assert_eq!(pids(&filas), vec!["7", "70"]);
    }

    #[test]
    fn un_numero_sin_ese_pid_no_devuelve_al_proceso_que_lo_lleva_en_el_nombre() {
        let procesos = vec![proceso(9000, "7z"), proceso(1, "systemd")];
        assert!(coincidencias(&procesos, "7", 10).is_empty());
    }

    #[test]
    fn respeta_el_limite() {
        let filas = coincidencias(&lista(), "firefox", 1);
        assert_eq!(filas.len(), 1);
        assert!(coincidencias(&lista(), "firefox", 0).is_empty());
    }

    #[test]
    fn la_fila_de_un_proceso_lleva_pid_origen_y_subtitulo() {
        let filas = coincidencias(&lista(), "1234", 10);
        let fila = &filas[0];
        assert_eq!(fila.id, "1234");
        assert_eq!(fila.titulo, "firefox");
        assert_eq!(fila.origen, Origen::Proceso);
        assert_eq!(fila.accion, None);
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.cerrarProceso"));
        assert_eq!(fila.subtitulo_dato.as_deref(), Some("1234"));
        assert_eq!(fila.icono.as_deref(), Some(ICONO_PROCESO));
    }

    #[test]
    fn los_empates_se_ordenan_por_titulo() {
        let procesos = vec![proceso(2, "zeta-app"), proceso(1, "alfa-app")];
        let filas = coincidencias(&procesos, "app", 10);
        let titulos: Vec<&str> = filas.iter().map(|f| f.titulo.as_str()).collect();
        let mut ordenados = titulos.clone();
        ordenados.sort();
        // Mismo puntaje de nombre: manda el título, no el orden de entrada.
        assert_eq!(filas[0].puntaje, filas[1].puntaje);
        assert_eq!(titulos, ordenados);
    }

    // --- fila_de_puerto -------------------------------------------------------

    #[test]
    fn la_fila_de_puerto_lleva_el_puerto_como_dato() {
        let fila = fila_de_puerto(&proceso(777, "node"), 3000);
        assert_eq!(fila.id, "777");
        assert_eq!(fila.titulo, "node");
        assert_eq!(fila.origen, Origen::Proceso);
        assert_eq!(fila.accion, None);
        assert_eq!(fila.subtitulo.as_deref(), Some("lanzador.liberarPuerto"));
        assert_eq!(fila.subtitulo_dato.as_deref(), Some("3000"));
        assert_eq!(fila.icono.as_deref(), Some(ICONO_PUERTO));
    }

    // --- desprefijar ----------------------------------------------------------

    #[test]
    fn desprefijar_saca_el_prefijo_de_fabrica() {
        let p = Prefijos::por_defecto();
        assert_eq!(desprefijar(&p, "!firefox"), Some("firefox"));
        assert_eq!(desprefijar(&p, "!"), Some(""));
        assert_eq!(desprefijar(&p, "!:8080"), Some(":8080"));
    }

    #[test]
    fn desprefijar_ignora_los_espacios_del_comienzo() {
        let p = Prefijos::por_defecto();
        assert_eq!(desprefijar(&p, "   !firefox"), Some("firefox"));
    }

    #[test]
    fn sin_el_prefijo_no_es_para_este_proveedor() {
        let p = Prefijos::por_defecto();
        assert_eq!(desprefijar(&p, "firefox"), None);
        assert_eq!(desprefijar(&p, ""), None);
        assert_eq!(desprefijar(&p, "   "), None);
        assert_eq!(desprefijar(&p, "> ls"), None);
    }

    #[test]
    fn desprefijar_no_distingue_mayusculas() {
        let p = Prefijos {
            procesos: 'k',
            ..Prefijos::por_defecto()
        };
        assert_eq!(desprefijar(&p, "k firefox"), Some(" firefox"));
        assert_eq!(desprefijar(&p, "K firefox"), Some(" firefox"));
    }

    #[test]
    fn desprefijar_responde_a_un_prefijo_cambiado() {
        let p = Prefijos {
            procesos: 'k',
            ..Prefijos::por_defecto()
        };
        assert_eq!(desprefijar(&p, "!firefox"), None);
        assert_eq!(desprefijar(&p, "kfirefox"), Some("firefox"));
    }

    // --- /proc/net ------------------------------------------------------------

    const ENCABEZADO: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode";
    const ESCUCHA_8080: &str = "   0: 00000000:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 55555 1 0000000000000000 100 0 0 10 0";
    const ESCUCHA_LOCAL_22: &str = "   1: 0100007F:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 11111 1 0000000000000000 100 0 0 10 0";
    const CONEXION_8080: &str = "   2: 0100007F:1F90 0100007F:D2B2 01 00000000:00000000 00:00000000 00000000  1000        0 66666 1 0000000000000000 20 4 30 10 -1";
    const ESCUCHA_V6_3000: &str = "   0: 00000000000000000000000001000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 77777 1 0000000000000000 100 0 0 10 0";
    const SIN_DUENO_9000: &str = "   3: 00000000:2328 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 0 1 0000000000000000 100 0 0 10 0";
    const UDP_5353: &str = "  10: 00000000:14E9 00000000:0000 07 00000000:00000000 00:00000000 00000000   100        0 88888 2 0000000000000000 0";

    /// Un socket UDP que hizo `connect()`: sigue ocupando el puerto, en estado `01`.
    const UDP_CONECTADO_5353: &str = "  11: 0100007F:14E9 0100007F:0035 01 00000000:00000000 00:00000000 00000000   100        0 99999 2 0000000000000000 0";

    fn tcp() -> String {
        [
            ENCABEZADO,
            ESCUCHA_8080,
            ESCUCHA_LOCAL_22,
            CONEXION_8080,
            SIN_DUENO_9000,
        ]
        .join("\n")
    }

    #[test]
    fn el_puerto_sale_del_hexadecimal_en_ipv4() {
        let fila = parsear_fila_net(ESCUCHA_8080).unwrap();
        assert_eq!(fila.puerto, 8080);
        assert_eq!(fila.estado, TCP_LISTEN);
        assert_eq!(fila.inodo, 55555);
    }

    #[test]
    fn el_puerto_sale_del_hexadecimal_en_ipv6() {
        let fila = parsear_fila_net(ESCUCHA_V6_3000).unwrap();
        assert_eq!(fila.puerto, 3000);
        assert_eq!(fila.estado, TCP_LISTEN);
        assert_eq!(fila.inodo, 77777);
    }

    #[test]
    fn una_fila_udp_se_parsea_con_su_estado() {
        let fila = parsear_fila_net(UDP_5353).unwrap();
        assert_eq!(fila.puerto, 5353);
        assert_eq!(fila.estado, 0x07);
        assert_eq!(fila.inodo, 88888);
    }

    #[test]
    fn una_fila_udp_conectada_se_parsea_con_el_estado_01() {
        let fila = parsear_fila_net(UDP_CONECTADO_5353).unwrap();
        assert_eq!(fila.puerto, 5353);
        assert_eq!(fila.estado, 0x01);
        assert_eq!(fila.inodo, 99999);
    }

    #[test]
    fn el_encabezado_y_las_lineas_rotas_no_son_filas() {
        assert_eq!(parsear_fila_net(ENCABEZADO), None);
        assert_eq!(parsear_fila_net(""), None);
        assert_eq!(parsear_fila_net("   "), None);
        assert_eq!(parsear_fila_net("0: 00000000:1F90"), None);
        // Puerto que no es hexadecimal.
        assert_eq!(
            parsear_fila_net("0: 00000000:ZZZZ 00000000:0000 0A 0:0 0:0 0 1000 0 5 1"),
            None
        );
        // Inodo que no es un número.
        assert_eq!(
            parsear_fila_net("0: 00000000:1F90 00000000:0000 0A 0:0 0:0 0 1000 0 abc 1"),
            None
        );
    }

    #[test]
    fn busca_el_inodo_del_puerto_que_escucha() {
        assert_eq!(inodos_en_puerto(&tcp(), 8080, &[TCP_LISTEN]), vec![55555]);
        assert_eq!(inodos_en_puerto(&tcp(), 22, &[TCP_LISTEN]), vec![11111]);
    }

    #[test]
    fn una_conexion_establecida_no_cuenta_como_escuchar() {
        // El cliente de la conexión 8080 usa otro puerto local; y la fila
        // establecida con puerto local 8080 (estado 01) no es el LISTEN.
        let solo_conexion = [ENCABEZADO, CONEXION_8080].join("\n");
        assert!(inodos_en_puerto(&solo_conexion, 8080, &[TCP_LISTEN]).is_empty());
        // Con la escucha presente, gana la escucha y no la conexión.
        assert_eq!(inodos_en_puerto(&tcp(), 8080, &[TCP_LISTEN]), vec![55555]);
    }

    #[test]
    fn un_puerto_que_nadie_escucha_no_devuelve_inodo() {
        assert!(inodos_en_puerto(&tcp(), 4000, &[TCP_LISTEN]).is_empty());
        assert!(inodos_en_puerto("", 8080, &[TCP_LISTEN]).is_empty());
    }

    #[test]
    fn un_inodo_cero_no_cuenta() {
        assert!(inodos_en_puerto(&tcp(), 9000, &[TCP_LISTEN]).is_empty());
    }

    #[test]
    fn devuelve_todos_los_inodos_del_puerto_en_el_orden_del_archivo() {
        // Un puerto puede tener más de un socket en la misma tabla (por ejemplo
        // con `SO_REUSEPORT`): los devuelve todos, no sólo el primero.
        let otro = ESCUCHA_8080.replace("55555", "44444");
        let tabla = [ENCABEZADO, ESCUCHA_8080, otro.as_str()].join("\n");
        assert_eq!(
            inodos_en_puerto(&tabla, 8080, &[TCP_LISTEN]),
            vec![55555, 44444]
        );
    }

    #[test]
    fn solo_matchean_los_estados_pedidos() {
        let udp = [ENCABEZADO, UDP_5353].join("\n");
        assert_eq!(inodos_en_puerto(&udp, 5353, &[0x07]), vec![88888]);
        assert!(inodos_en_puerto(&udp, 5353, &[TCP_LISTEN]).is_empty());
    }

    #[test]
    fn el_ipv6_tambien_se_busca_por_puerto() {
        let v6 = [ENCABEZADO, ESCUCHA_V6_3000].join("\n");
        assert_eq!(inodos_en_puerto(&v6, 3000, &[TCP_LISTEN]), vec![77777]);
    }

    // --- armar: la decisión entera, sin tocar el sistema ----------------------

    #[test]
    fn armar_vacio_no_devuelve_filas_ni_busca_puerto() {
        let filas = armar("  ", &lista(), |_| panic!("no tenía que buscar puerto"), 10);
        assert!(filas.is_empty());
    }

    #[test]
    fn armar_con_texto_delega_en_las_coincidencias() {
        let filas = armar("firefox", &lista(), |_| panic!("no es un puerto"), 10);
        assert_eq!(filas, coincidencias(&lista(), "firefox", 10));
        assert!(!filas.is_empty());
    }

    #[test]
    fn armar_con_un_puerto_ocupado_da_la_fila_de_puerto() {
        let filas = armar(
            ":3000",
            &lista(),
            |puerto| {
                assert_eq!(puerto, 3000);
                Some(proceso(777, "node"))
            },
            10,
        );
        assert_eq!(filas, vec![fila_de_puerto(&proceso(777, "node"), 3000)]);
    }

    #[test]
    fn armar_con_limite_cero_y_un_puerto_ocupado_no_devuelve_filas() {
        let ocupado = |_| Some(proceso(777, "node"));
        assert!(armar(":3000", &lista(), ocupado, 0).is_empty());
        // Con lugar para una fila, la misma consulta sí contesta.
        assert_eq!(armar(":3000", &lista(), ocupado, 1).len(), 1);
    }

    #[test]
    fn armar_con_limite_cero_no_va_a_buscar_el_puerto() {
        let filas = armar(":3000", &lista(), |_| panic!("no tenía que buscar"), 0);
        assert!(filas.is_empty());
    }

    #[test]
    fn armar_con_un_puerto_libre_no_devuelve_filas() {
        assert!(armar(":3000", &lista(), |_| None, 10).is_empty());
    }

    #[test]
    fn armar_con_un_puerto_roto_no_busca_nada() {
        assert!(armar(":0", &lista(), |_| panic!("puerto inválido"), 10).is_empty());
    }

    // --- Un /proc de mentira en un directorio temporal -------------------------

    /// Un árbol que imita `/proc`, que se borra entero al soltarlo.
    struct Arbol(std::path::PathBuf);

    impl Arbol {
        fn nuevo(nombre: &str) -> Self {
            let ruta = std::env::temp_dir().join(format!(
                "vasak-prism-procesos-{}-{nombre}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&ruta);
            std::fs::create_dir_all(&ruta).unwrap();
            Self(ruta)
        }

        fn ruta(&self) -> &Path {
            &self.0
        }

        /// `<raiz>/<pid>/comm` y `cmdline` (con NUL entre argumentos).
        fn proceso(&self, pid: u32, comm: &str, cmdline: &[u8]) {
            let base = self.0.join(pid.to_string());
            std::fs::create_dir_all(&base).unwrap();
            std::fs::write(base.join("comm"), format!("{comm}\n")).unwrap();
            std::fs::write(base.join("cmdline"), cmdline).unwrap();
        }

        /// `<raiz>/<pid>/fd/<n>` como enlace a `socket:[inodo]`.
        fn socket(&self, pid: u32, descriptor: u32, inodo: u64) {
            let fd = self.0.join(pid.to_string()).join("fd");
            std::fs::create_dir_all(&fd).unwrap();
            std::os::unix::fs::symlink(
                format!("socket:[{inodo}]"),
                fd.join(descriptor.to_string()),
            )
            .unwrap();
        }

        /// `<raiz>/net/<archivo>` con encabezado y las filas dadas.
        fn net(&self, archivo: &str, filas: &[&str]) {
            let net = self.0.join("net");
            std::fs::create_dir_all(&net).unwrap();
            let mut texto = String::from(ENCABEZADO);
            for fila in filas {
                texto.push('\n');
                texto.push_str(fila);
            }
            std::fs::write(net.join(archivo), texto).unwrap();
        }
    }

    impl Drop for Arbol {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // --- listar_procesos_en / leer_proceso -------------------------------------

    #[test]
    fn lista_los_procesos_del_arbol() {
        let arbol = Arbol::nuevo("lista");
        arbol.proceso(10, "bash", b"/bin/bash\0-l\0");
        arbol.proceso(20, "gnome-control-c", b"/usr/bin/gnome-control-center\0");

        let mut procesos = listar_procesos_en(arbol.ruta());
        procesos.sort_by_key(|p| p.pid);
        assert_eq!(
            procesos,
            vec![proceso(10, "bash"), proceso(20, "gnome-control-center")]
        );
    }

    #[test]
    fn la_lista_ignora_lo_que_no_es_un_pid() {
        let arbol = Arbol::nuevo("no-pids");
        arbol.proceso(10, "bash", b"");
        std::fs::create_dir_all(arbol.ruta().join("net")).unwrap();
        std::fs::create_dir_all(arbol.ruta().join("self")).unwrap();
        std::fs::write(arbol.ruta().join("version"), "Linux").unwrap();

        assert_eq!(listar_procesos_en(arbol.ruta()), vec![proceso(10, "bash")]);
    }

    #[test]
    fn la_lista_saltea_el_pid_sin_nombre() {
        let arbol = Arbol::nuevo("sin-nombre");
        arbol.proceso(10, "bash", b"");
        arbol.proceso(11, "", b"");
        // Un pid cuyos archivos ya no están (el proceso murió a mitad de camino).
        std::fs::create_dir_all(arbol.ruta().join("12")).unwrap();

        assert_eq!(listar_procesos_en(arbol.ruta()), vec![proceso(10, "bash")]);
    }

    #[test]
    fn una_raiz_que_no_existe_da_una_lista_vacia() {
        let arbol = Arbol::nuevo("raiz-ausente");
        assert!(listar_procesos_en(&arbol.ruta().join("no-existe")).is_empty());
    }

    #[test]
    fn leer_proceso_prefiere_el_cmdline_y_cae_al_comm() {
        let arbol = Arbol::nuevo("leer");
        arbol.proceso(1, "firefox-esr", b"/usr/lib/firefox/firefox\0");
        arbol.proceso(2, "kthreadd", b"");

        assert_eq!(leer_proceso(arbol.ruta(), 1), Some(proceso(1, "firefox")));
        assert_eq!(leer_proceso(arbol.ruta(), 2), Some(proceso(2, "kthreadd")));
    }

    #[test]
    fn leer_proceso_sin_nombre_o_inexistente_es_none() {
        let arbol = Arbol::nuevo("leer-none");
        arbol.proceso(3, "", b"");
        assert_eq!(leer_proceso(arbol.ruta(), 3), None);
        assert_eq!(leer_proceso(arbol.ruta(), 999), None);
    }

    // --- proceso_de ------------------------------------------------------------

    #[test]
    fn proceso_de_prefiere_lo_que_dice_el_disco_ahora_a_la_lista_cacheada() {
        // La lista tiene un nombre viejo para el PID (se reusó o hizo `exec`):
        // la fila de un puerto muestra el de ahora, que es lo que se va a matar.
        let arbol = Arbol::nuevo("de-fresco");
        arbol.proceso(1234, "nuevo", b"/usr/bin/nuevo\0");
        assert_eq!(
            proceso_de(arbol.ruta(), 1234, &lista()),
            proceso(1234, "nuevo")
        );
    }

    #[test]
    fn la_fila_del_puerto_muestra_el_nombre_fresco_y_no_el_de_la_lista() {
        let arbol = Arbol::nuevo("puerto-fresco");
        arbol.net("tcp", &[ESCUCHA_8080]);
        arbol.proceso(1234, "nuevo", b"/usr/bin/nuevo\0");
        arbol.socket(1234, 3, 55555);

        assert_eq!(
            proceso_del_puerto(arbol.ruta(), 8080, &lista()),
            Some(proceso(1234, "nuevo"))
        );
    }

    #[test]
    fn proceso_de_cae_a_la_lista_si_no_puede_leer_el_disco() {
        // La raíz no existe: no hay nada que leer, queda lo cacheado.
        let arbol = Arbol::nuevo("de-lista");
        let ausente = arbol.ruta().join("no-existe");
        assert_eq!(
            proceso_de(&ausente, 1234, &lista()),
            proceso(1234, "firefox")
        );
    }

    #[test]
    fn proceso_de_lee_el_arbol_aunque_no_este_en_la_lista() {
        let arbol = Arbol::nuevo("de-arbol");
        arbol.proceso(555, "node", b"/usr/bin/node\0server.js\0");
        assert_eq!(
            proceso_de(arbol.ruta(), 555, &lista()),
            proceso(555, "node")
        );
    }

    #[test]
    fn proceso_de_cae_a_pid_n_si_no_esta_en_ningun_lado() {
        let arbol = Arbol::nuevo("de-nada");
        assert_eq!(
            proceso_de(arbol.ruta(), 31337, &[]),
            proceso(31337, "PID 31337")
        );
    }

    // --- pid_en_puerto / pid_del_inodo / proceso_del_puerto --------------------

    #[test]
    fn el_pid_del_puerto_tcp_sale_del_inodo_y_del_fd() {
        let arbol = Arbol::nuevo("tcp");
        arbol.net("tcp", &[ESCUCHA_LOCAL_22, ESCUCHA_8080]);
        arbol.proceso(300, "otro", b"");
        arbol.socket(300, 3, 11111);
        arbol.proceso(400, "servidor", b"");
        arbol.socket(400, 3, 55555);

        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), Some(400));
        assert_eq!(pid_en_puerto(arbol.ruta(), 22), Some(300));
    }

    #[test]
    fn el_pid_del_puerto_tcp6_tambien_se_encuentra() {
        let arbol = Arbol::nuevo("tcp6");
        arbol.net("tcp6", &[ESCUCHA_V6_3000]);
        arbol.proceso(500, "node", b"");
        arbol.socket(500, 7, 77777);

        assert_eq!(pid_en_puerto(arbol.ruta(), 3000), Some(500));
    }

    #[test]
    fn el_pid_del_puerto_udp_sale_del_estado_07() {
        let arbol = Arbol::nuevo("udp");
        arbol.net("udp", &[UDP_5353]);
        arbol.proceso(600, "avahi-daemon", b"");
        arbol.socket(600, 12, 88888);

        assert_eq!(pid_en_puerto(arbol.ruta(), 5353), Some(600));
    }

    #[test]
    fn el_pid_del_puerto_udp_conectado_tambien_se_encuentra() {
        let arbol = Arbol::nuevo("udp-conectado");
        arbol.net("udp", &[UDP_CONECTADO_5353]);
        arbol.proceso(610, "cliente-dns", b"");
        arbol.socket(610, 7, 99999);

        assert_eq!(pid_en_puerto(arbol.ruta(), 5353), Some(610));
    }

    #[test]
    fn si_el_primer_socket_no_tiene_dueno_visible_sigue_con_el_siguiente() {
        // El socket de `tcp` es de otro usuario: nadie visible lo tiene abierto.
        // El de `tcp6`, mismo puerto, sí tiene dueño: no hay que rendirse antes.
        let arbol = Arbol::nuevo("sigue");
        let tcp_3000 = ESCUCHA_8080.replace("1F90", "0BB8");
        arbol.net("tcp", &[tcp_3000.as_str()]);
        arbol.net("tcp6", &[ESCUCHA_V6_3000]);
        arbol.proceso(500, "servidor-v6", b"");
        arbol.socket(500, 3, 77777);

        assert_eq!(pid_en_puerto(arbol.ruta(), 3000), Some(500));
    }

    #[test]
    fn si_el_primer_socket_de_la_misma_tabla_no_tiene_dueno_sigue_con_el_segundo() {
        // Dos filas del mismo puerto en una sola tabla: la primera (inodo 44444)
        // es de otro usuario y nadie visible la tiene abierta; la segunda (55555)
        // sí tiene dueño. Quedarse sólo con el primer inodo dejaba el puerto sin
        // contestar.
        let arbol = Arbol::nuevo("misma-tabla");
        let sin_dueno = ESCUCHA_8080.replace("55555", "44444");
        arbol.net("tcp", &[sin_dueno.as_str(), ESCUCHA_8080]);
        arbol.proceso(750, "servidor", b"");
        arbol.socket(750, 3, 55555);

        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), Some(750));
    }

    #[test]
    fn el_tcp_que_escucha_va_antes_que_el_udp() {
        let arbol = Arbol::nuevo("tcp-antes");
        let udp_8080 = "  10: 00000000:1F90 00000000:0000 07 00000000:00000000 00:00000000 00000000   100        0 88888 2 0000000000000000 0";
        arbol.net("tcp", &[ESCUCHA_8080]);
        arbol.net("udp", &[udp_8080]);
        arbol.proceso(700, "tcp-dueno", b"");
        arbol.socket(700, 3, 55555);
        arbol.proceso(701, "udp-dueno", b"");
        arbol.socket(701, 3, 88888);

        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), Some(700));
    }

    #[test]
    fn un_puerto_que_nadie_escucha_no_tiene_pid() {
        let arbol = Arbol::nuevo("libre");
        // Sólo una conexión establecida, sin LISTEN, aunque el inodo tenga dueño.
        arbol.net("tcp", &[CONEXION_8080]);
        arbol.proceso(800, "cliente", b"");
        arbol.socket(800, 3, 66666);

        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), None);
        assert_eq!(pid_en_puerto(arbol.ruta(), 4000), None);
    }

    #[test]
    fn un_inodo_que_nadie_tiene_abierto_no_tiene_pid() {
        let arbol = Arbol::nuevo("huerfano");
        arbol.net("tcp", &[ESCUCHA_8080]);
        arbol.proceso(900, "otro", b"");
        arbol.socket(900, 3, 12345);

        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), None);
    }

    #[test]
    fn sin_archivos_de_red_no_hay_pid() {
        let arbol = Arbol::nuevo("sin-net");
        assert_eq!(pid_en_puerto(arbol.ruta(), 8080), None);
    }

    #[test]
    fn el_pid_del_inodo_mira_cada_descriptor() {
        let arbol = Arbol::nuevo("inodo");
        arbol.proceso(10, "a", b"");
        arbol.socket(10, 3, 111);
        arbol.socket(10, 4, 222);
        arbol.proceso(20, "b", b"");
        arbol.socket(20, 5, 333);
        // Pids sin carpeta `fd` (de otro usuario) no cortan la búsqueda, sea
        // cual sea el orden en que el sistema de archivos los liste.
        for pid in 30..40 {
            arbol.proceso(pid, "c", b"");
        }

        assert_eq!(pid_del_inodo(arbol.ruta(), 222), Some(10));
        assert_eq!(pid_del_inodo(arbol.ruta(), 333), Some(20));
        assert_eq!(pid_del_inodo(arbol.ruta(), 999), None);
    }

    #[test]
    fn el_pid_del_inodo_no_confunde_inodos_que_empiezan_igual() {
        let arbol = Arbol::nuevo("inodo-prefijo");
        arbol.proceso(10, "a", b"");
        arbol.socket(10, 3, 1234);
        assert_eq!(pid_del_inodo(arbol.ruta(), 123), None);
    }

    #[test]
    fn el_pid_del_inodo_en_una_raiz_ausente_es_none() {
        let arbol = Arbol::nuevo("inodo-ausente");
        assert_eq!(pid_del_inodo(&arbol.ruta().join("no-existe"), 1), None);
    }

    #[test]
    fn el_proceso_del_puerto_junta_el_pid_y_el_nombre() {
        let arbol = Arbol::nuevo("del-puerto");
        arbol.net("tcp", &[ESCUCHA_8080]);
        arbol.proceso(400, "servidor", b"/opt/servidor/bin/servidor\0");
        arbol.socket(400, 3, 55555);

        assert_eq!(
            proceso_del_puerto(arbol.ruta(), 8080, &[]),
            Some(proceso(400, "servidor"))
        );
        assert_eq!(proceso_del_puerto(arbol.ruta(), 9, &[]), None);
    }

    // --- matar: errores como claves de i18n ----------------------------------

    #[test]
    fn matar_rechaza_el_pid_cero_antes_de_la_llamada_de_sistema() {
        assert_eq!(matar(0).unwrap_err(), "lanzador.cierrePidInvalido");
    }

    #[test]
    fn matar_rechaza_un_pid_que_no_entra_en_un_pid_t() {
        // Envuelto a `pid_t` sería negativo: `kill(-1, …)` le pega a todos.
        assert_eq!(
            matar(i32::MAX as u32 + 1).unwrap_err(),
            "lanzador.cierrePidInvalido"
        );
        assert_eq!(matar(u32::MAX).unwrap_err(), "lanzador.cierrePidInvalido");
    }

    #[test]
    fn matar_un_proceso_propio_lo_cierra() {
        let mut hijo = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        assert_eq!(matar(hijo.id()), Ok(()));
        let estado = hijo.wait().unwrap();
        assert!(!estado.success(), "el hijo tenía que morir por la señal");
    }

    #[test]
    fn matar_un_proceso_que_ya_no_existe_dice_que_ya_no_existe() {
        // Un hijo ya recogido: su PID no existe (y no se reusa en el acto).
        let mut hijo = std::process::Command::new("true").spawn().unwrap();
        let pid = hijo.id();
        hijo.wait().unwrap();
        assert_eq!(matar(pid).unwrap_err(), "lanzador.cierreYaNoExiste");
    }

    #[test]
    fn matar_un_proceso_de_otro_usuario_dice_que_no_hay_permiso() {
        use std::os::unix::fs::MetadataExt;
        // El PID 1 es de root: sin ser root, `kill` da EPERM. Si el 1 es nuestro
        // (un contenedor, o corremos como root) la señal le llegaría de verdad,
        // así que no se prueba.
        let dueno = std::fs::metadata("/proc/1").map(|m| m.uid());
        // SAFETY: `geteuid` no tiene precondiciones ni toca memoria.
        let yo = unsafe { libc::geteuid() };
        if dueno.map(|uid| uid == yo).unwrap_or(true) {
            return;
        }
        assert_eq!(matar(1).unwrap_err(), "lanzador.cierreSinPermiso");
    }
}
