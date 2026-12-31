//! Lo que la ventana le puede pedir al backend.
//!
//! Son dos: buscar y lanzar. Todo el trabajo —leer el disco, puntuar, ordenar,
//! armar el comando— pasa de este lado; la ventana pinta lo que llega y no
//! decide nada. Es lo que permite que escribir una letra cueste una llamada y no
//! quinientas.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::State;

use crate::catalogo::aplicacion::Resultado;
use crate::catalogo::{frecuencia, Catalogo};
use crate::lanzador::comando;
use crate::proveedores::acciones::AccionSecundaria;

/// Cuántos resultados se devuelven como mucho.
///
/// La lista muestra ocho a la vez; el resto es para desplazarse. Mandar
/// quinientos sería serializar quinientos para dibujar ocho.
const LIMITE: usize = 50;

/// Una fila tal como la ve la ventana: el resultado y si está fijado.
///
/// `fijado` no vive en `Resultado` porque lo arman quince proveedores y ninguno
/// sabe de pines: lo decide esta capa, al final, mirando el registro de uso. Se
/// aplana (`flatten`) para que la ventana reciba los campos del resultado y
/// `fijado` al mismo nivel, sin un envoltorio que tendría que desarmar en cada
/// fila.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilaUi {
    #[serde(flatten)]
    pub resultado: Resultado,
    /// Si quien usa el sistema fijó esta fila para que aparezca primero.
    pub fijado: bool,
}

/// Envuelve filas que no pueden estar fijadas: las de un prefijo —procesos,
/// fragmentos, shell, web, emoji— son un modo explícito y no se fijan.
fn sin_fijar(filas: Vec<Resultado>) -> Vec<FilaUi> {
    filas
        .into_iter()
        .map(|resultado| FilaUi {
            resultado,
            fijado: false,
        })
        .collect()
}

/// Lo que el backend tiene puesto mientras la aplicación vive.
pub struct Estado {
    pub catalogo: Arc<Catalogo>,
    /// El registro de uso, si se pudo abrir. Que no se pueda no es motivo para
    /// quedarse sin lanzador: se pierde el aprendizaje, nada más.
    ///
    /// Bajo candado porque una conexión de SQLite no se puede compartir entre
    /// hilos, y Tauri atiende cada comando en el suyo. No estorba: se toca al
    /// buscar y al lanzar, nunca en medio de nada largo.
    pub uso: Option<Arc<Mutex<frecuencia::Uso>>>,
    /// Si en esta máquina hay `systemd-run`. Se mira una vez, al arrancar, y no
    /// en cada lanzamiento.
    pub hay_scope: bool,
    /// El índice de archivos del gestor, abierto de sólo lectura.
    ///
    /// En `Option` y no abierto al arrancar a secas: puede no existir todavía
    /// —nadie escaneó— y aparecer después, así que se reintenta abrirlo mientras
    /// no esté. Cuando está, el handle se queda.
    ///
    /// En `Arc` para poder soltarlo del candado antes de buscar: una consulta a
    /// tantivy no es instantánea, y Tauri atiende cada comando en su hilo — con
    /// el candado tomado durante la búsqueda, escribir rápido hace que cada
    /// tecla espere a la anterior.
    pub archivos: Mutex<Option<Arc<crate::proveedores::archivos::Indice>>>,
    /// Quién mantiene ese índice al día, que desde la 0.13 es este programa.
    ///
    /// No lleva candado: adentro ya tiene el suyo para no arrancar dos escaneos
    /// a la vez, y ponerle uno acá haría que decidir si conviene escanear
    /// —leer un archivo chico— se serializara contra el resto del estado.
    pub escaneos: crate::proveedores::archivos::escaneo::Escaneos,
    /// Las ventanas abiertas, preguntadas al escritorio cada tanto.
    pub ventanas: Mutex<crate::proveedores::ventanas::Cache>,
    /// Los procesos del sistema, recorridos de `/proc` cada tanto. Como las
    /// ventanas: leer `/proc` en cada tecla sería cientos de archivos por letra,
    /// y lo que corre no cambia en medio de una palabra.
    pub procesos: Mutex<crate::proveedores::procesos::Cache>,
    /// Las secciones de la configuración, leídas una vez al arrancar.
    ///
    /// No cambian mientras la sesión vive: las publica el paquete de
    /// `vasak-settings`, así que sólo cambian al actualizarlo, y ahí el
    /// lanzador se reinicia con la sesión siguiente.
    pub secciones: Vec<crate::proveedores::configuracion::Seccion>,
    /// El idioma de la sesión, para elegir el nombre de cada sección.
    pub idioma: String,
    /// Los prefijos del lanzador, leídos de `vasak.conf` una vez al arrancar.
    ///
    /// Como las secciones: un cambio desde Ajustes vale en la sesión siguiente.
    /// Si la configuración falta o choca, son los de fábrica (ver
    /// `proveedores::prefijos`).
    pub prefijos: crate::proveedores::prefijos::Prefijos,
    /// Los buscadores web del usuario, leídos de `vasak.conf` una vez al
    /// arrancar. Como los prefijos: un cambio desde Ajustes vale en la sesión
    /// siguiente. Si la configuración falta o está mal, son los de fábrica (ver
    /// `proveedores::web`).
    pub buscadores: crate::proveedores::web::Buscadores,
    /// Los fragmentos de texto del usuario, leídos de `vasak.conf` una vez al
    /// arrancar. Como los prefijos: un cambio desde Ajustes vale en la sesión
    /// siguiente. Si la configuración falta o está mal, la lista queda vacía
    /// (ver `proveedores::snippets`).
    pub snippets: crate::proveedores::snippets::Snippets,
    /// Si el pegado en la ventana enfocada está activado (#84), leído de
    /// `vasak.conf` una vez al arrancar. Opt-in: de fábrica apagado, porque
    /// inyecta entrada sintética y necesita un ayudante externo. Con él apagado
    /// —o sin ayudante— se cae a sólo copiar, el comportamiento de siempre (ver
    /// `crate::pegar`).
    pub pegar_en_foco: bool,
    /// Los archivos abiertos hace poco. La caché los relee sola cuando el
    /// archivo del escritorio cambia; el candado es porque Tauri atiende cada
    /// comando en su propio hilo.
    pub recientes: Mutex<crate::proveedores::recientes::Cache>,
    /// Las cotizaciones, si alguna vez se trajeron.
    ///
    /// Bajo candado y no en `Arc` suelto porque se escriben: el hilo que las
    /// trae las deja acá. El candado se toma para copiar la tabla y se suelta
    /// enseguida — convertir no es instantáneo y Tauri atiende cada comando en
    /// su hilo, así que con el candado tomado escribir rápido haría que cada
    /// tecla espere a la anterior.
    pub monedas: Arc<Mutex<crate::proveedores::moneda::Monedas>>,
}

/// Esconde la ventana.
///
/// Lo llama la interfaz al elegir un resultado. El Escape y la pérdida de foco
/// no pasan por acá: los atiende la superficie de capa, que es la dueña del
/// teclado y la única que se entera de un clic que cayó en otra ventana.
#[tauri::command]
pub fn esconder(app: tauri::AppHandle) {
    crate::ventana::esconder(&app);
}

/// Los prefijos activos del lanzador, para la interfaz (#90).
///
/// Quien usa el sistema los pudo cambiar (#85), así que la ventana no los puede
/// dar por sabidos: los pide una vez y con ellos arma la ayuda de la ventana
/// vacía y conserva el prefijo de ruteo al completar un bang del buscador web.
/// Salen del estado, leídos de `vasak.conf` al arrancar, que es la única fuente.
#[tauri::command]
pub fn prefijos(estado: State<'_, Estado>) -> crate::proveedores::prefijos::PrefijosUi {
    estado.prefijos.para_interfaz()
}

/// Las acciones secundarias de una fila, para el panel de Ctrl+K (#75).
///
/// Se piden sobre la fila marcada y no con cada búsqueda: calcularlas para las
/// cincuenta filas en cada tecla sería armar y serializar cincuenta listas para
/// mostrar una, igual que `buscar` manda ocho y no quinientas. La fila ya vive en
/// la ventana, así que se manda entera y vuelve resuelta.
///
/// No toca el estado: las acciones salen sólo de la fila —su origen y sus datos—,
/// que es lo que hace a `acciones::secundarias` una función pura que `qa` puede
/// probar sin levantar media aplicación.
#[tauri::command]
pub fn acciones_secundarias(resultado: Resultado) -> Vec<AccionSecundaria> {
    crate::proveedores::acciones::secundarias(&resultado)
}

#[tauri::command]
pub fn buscar(estado: State<'_, Estado>, consulta: String, limite: Option<usize>) -> Vec<FilaUi> {
    let limite = limite.unwrap_or(LIMITE).min(LIMITE);

    // Lo que cada proveedor toma para contestar. Son referencias prestadas del
    // estado; `leer_portapapeles` va como puntero para que el que lo lee siga
    // siendo de este lado y el proveedor de fragmentos sólo lo llame si hace
    // falta.
    let contexto = crate::proveedores::contrato::Contexto {
        prefijos: &estado.prefijos,
        buscadores: &estado.buscadores,
        snippets: &estado.snippets,
        catalogo: &estado.catalogo,
        secciones: &estado.secciones,
        idioma: &estado.idioma,
        archivos: &estado.archivos,
        ventanas: &estado.ventanas,
        procesos: &estado.procesos,
        recientes: &estado.recientes,
        monedas: &estado.monedas,
        leer_portapapeles,
    };

    // Un prefijo manda: es una elección explícita de quien escribe, y mezclar
    // aplicaciones ahí abajo sería ruido. El primero que reclama la consulta
    // —procesos y fragmentos, que leen el sistema, antes que los prefijos puros—
    // contesta él solo. Nada de esto se fija: es un modo explícito.
    for proveedor in crate::proveedores::contrato::con_prefijo() {
        if let Some(filas) = proveedor.reclamar(&contexto, &consulta, limite) {
            return sin_fijar(filas);
        }
    }

    // Y una letra con un espacio acota a uno solo. Va después de los prefijos
    // de un carácter: `> f algo` es un comando que empieza con «f», no una
    // búsqueda de archivos.
    let (acotado, consulta) = match crate::proveedores::repartir(&estado.prefijos, &consulta) {
        crate::proveedores::Reparto::Uno(adonde, resto) => (Some(adonde), resto.to_string()),
        crate::proveedores::Reparto::Todos(entera) => (None, entera.to_string()),
    };

    // La cuenta va primera y sin gastar nada: no toca el disco ni la red, y si
    // lo que se escribió no es una, no devuelve fila. Acotando no va: quien
    // escribió `f ` pidió archivos.
    let calculo = acotado
        .is_none()
        .then(|| crate::proveedores::calculo::resolver(&consulta))
        .flatten();

    // Y si no era una cuenta, puede ser una conversión de moneda. Va después
    // porque «2 usd a eur» no parsea como cuenta y no hay que probar las dos.
    //
    // Acá está lo único de Prism que necesita la red, y por eso el orden
    // importa: **primero se contesta con lo que hay** y sólo después se decide
    // si conviene ir a buscar más, en otro hilo. Escribir nunca espera una
    // conexión.
    let calculo = calculo.or_else(|| {
        if acotado.is_some() || !crate::proveedores::moneda::parece_conversion(&consulta) {
            return None;
        }

        let (fila, hay_que_pedir) = {
            let mut monedas = estado.monedas.lock().unwrap_or_else(|e| e.into_inner());
            let fila = monedas
                .tabla()
                .and_then(|tabla| crate::proveedores::moneda::resolver(&consulta, tabla));

            let ahora = std::time::SystemTime::now();
            let pedir = monedas.conviene_intentar(ahora);
            if pedir {
                // Se anota **antes** de soltar el candado: si no, dos teclas
                // seguidas pasarían las dos por acá y saldrían dos pedidos.
                monedas.anotar_intento(ahora);
            }
            (fila, pedir)
        };

        if hay_que_pedir {
            crate::proveedores::moneda::refrescar_en_otro_hilo(Arc::clone(&estado.monedas));
        }

        fila
    });

    // Los pesos del uso y las claves fijadas se leen de la misma base y con un
    // solo candado: las dos cosas se necesitan para ordenar esta misma lista. Se
    // leen recién acá, después de los prefijos, para que una consulta con prefijo
    // no toque el registro de uso.
    let (pesos, fijados) = pesos_y_fijados(estado.uso.as_deref());

    // Cada proveedor combinado suma sus filas a la misma lista, en el orden del
    // registro: ese orden es el que desempata por título, y cada uno decide
    // adentro si lo acotado lo deja contestar. Agregar un proveedor es sumarlo al
    // registro, no editar esto.
    let mut filas = Vec::new();
    for proveedor in crate::proveedores::contrato::combinados() {
        filas.extend(proveedor.aportar(&contexto, &consulta, acotado, &pesos, limite));
    }

    rankear(filas, calculo, &fijados, limite)
}

/// Lee del registro, con una sola toma del candado, los pesos del uso y las
/// claves fijadas: las dos salen de la misma base y las dos hacen falta para
/// ordenar la misma lista. Sin registro, las dos vacías —ni uso ni pines—.
///
/// Suelta y con el registro por parámetro para poder probarse con una base en
/// memoria, igual que `con_registro`.
fn pesos_y_fijados(
    uso: Option<&Mutex<frecuencia::Uso>>,
) -> (HashMap<String, f64>, HashSet<String>) {
    uso.map(|uso| {
        let uso = uso.lock().unwrap_or_else(|e| e.into_inner());
        (uso.pesos(), uso.fijados())
    })
    .unwrap_or_default()
}

/// Ordena la lista, pone la cuenta adelante de todo, la recorta y marca cuáles
/// filas quedaron fijadas para la ventana.
///
/// Suelta y pura —toma las filas, la cuenta, las claves fijadas y el límite— para
/// poder probar el orden con listas escritas a mano: es la parte que decide qué
/// se ve primero, y la única manera de comprobarla sin levantar media aplicación.
fn rankear(
    mut filas: Vec<Resultado>,
    calculo: Option<Resultado>,
    fijados: &HashSet<String>,
    limite: usize,
) -> Vec<FilaUi> {
    // Lo fijado se levanta antes de ordenar: un resultado fijado va arriba de
    // todo lo que no lo está, y entre dos fijados sigue mandando el que más se
    // parece a lo escrito. Se mira la misma clave que la frecuencia —la fila, o
    // la fila y su acción—, así que fijar una acción no fija su aplicación.
    for fila in &mut filas {
        let clave = frecuencia::clave(&fila.id, fila.accion.as_deref());
        fila.puntaje = frecuencia::con_fijado(fila.puntaje, fijados.contains(&clave));
    }

    filas.sort_by(|a, b| {
        b.puntaje
            .partial_cmp(&a.puntaje)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.titulo.cmp(&b.titulo))
    });

    if let Some(cuenta) = calculo {
        // Adelante de todo: es la respuesta exacta a lo que se escribió, y por eso
        // le gana hasta a lo fijado —nadie fija «2+2»—.
        filas.insert(0, cuenta);
    }

    // El límite es cuántas filas se mandan, no cuántas se buscan.
    filas.truncate(limite);

    // Recién al final se marca cuáles están fijadas, para que la ventana dibuje
    // la insignia: la cuenta nunca lo está, y el resto sale del mismo juego de
    // claves con el que se acaba de ordenar.
    filas
        .into_iter()
        .map(|resultado| {
            let clave = frecuencia::clave(&resultado.id, resultado.accion.as_deref());
            let fijado = fijados.contains(&clave);
            FilaUi { resultado, fijado }
        })
        .collect()
}

/// Lleva a cabo la acción primaria de una fila.
///
/// La ventana manda la fila entera y acá se decide, por su `origen`, qué
/// proveedor la ejecuta. Es la regla que antes vivía en el `switch` de
/// `src/servicios/busqueda.ts`, traída a Rust para que la ventana no decida
/// nada —como el resto de `comandos`—; el despacho de `origen` a proveedor vive
/// en `proveedores::contrato::ejecutor_de`.
///
/// Asíncrono y en un hilo de bloqueo: alguna ejecución —una acción de sistema—
/// puede esperar una autorización interactiva de polkit o recorrer la papelera,
/// y hacerlo en el hilo de la interfaz dejaría la ventana congelada. El resto
/// —copiar, abrir, lanzar— no espera, pero va por el mismo hilo para no partir
/// el despacho en dos.
///
/// En caso de error vuelve siempre una **clave de i18n** o un detalle crudo,
/// según el proveedor: cada uno conserva el error que daba su comando de antes.
/// En caso de éxito vuelve si la fila **copió** algo pegable en la ventana
/// enfocada (#84) —un emoji, un cálculo, un fragmento—: con eso la ventana sabe
/// si, tras esconder la barra, pedir el pegado. Lo decide `contrato::copia` por
/// el `origen`, no la ventana.
#[tauri::command]
pub async fn ejecutar_fila(
    estado: State<'_, Estado>,
    resultado: Resultado,
) -> Result<bool, String> {
    let Some(proveedor) = crate::proveedores::contrato::ejecutor_de(resultado.origen) else {
        return Err(format!("no hay cómo ejecutar «{}»", resultado.id));
    };

    let contexto = crate::proveedores::contrato::ContextoEjecucion {
        catalogo: Arc::clone(&estado.catalogo),
        uso: estado.uso.clone(),
        hay_scope: estado.hay_scope,
    };

    // El origen se guarda antes de mover la fila al hilo: con él se decide, al
    // volver, si lo que se ejecutó copió algo pegable (#84). `Origen` es `Copy`,
    // así que esto no le saca nada a la fila.
    let origen = resultado.origen;

    tauri::async_runtime::spawn_blocking(move || proveedor.ejecutar(&contexto, &resultado))
        .await
        .map_err(|e| {
            // El hilo entró en pánico mientras ejecutaba la fila. Es
            // extraordinario y no distingue origen, así que vuelve la clave de
            // texto genérico (`accionSistemaFallo` dice «No se pudo llevar a cabo
            // la acción», sin nombrar al sistema); pero el `JoinError` traía la
            // causa, y descartarlo mudo dejaría el pánico sin rastro.
            eprintln!("ejecutar_fila: el hilo de bloqueo entró en pánico: {e}");
            "lanzador.accionSistemaFallo".to_string()
        })?
        .map(|()| crate::proveedores::contrato::copia(origen))
}

/// Pega el último resultado copiado en la ventana que tenía el foco (#84).
///
/// La ventana lo pide después de esconder la barra, y sólo para una fila que
/// copió —cuando el compositor ya le devolvió el foco a la ventana de antes—.
/// Si hay con qué pegar —el toggle prendido y un ayudante (`wtype`/`ydotool`)
/// instalado— lo decide `pegar::ayudante_para_pegar`, que es la puerta cubierta
/// por pruebas; si no, no hace nada —el texto ya quedó en el portapapeles, que
/// es el comportamiento de siempre—. No devuelve error: un pegado que no se pudo
/// hacer no es una falla que mostrar, es el fallback.
///
/// No pega si la barra se descartó —Escape o un clic en otra ventana— mientras
/// la copia estaba en vuelo: tras un descarte el foco ya no es el de antes y
/// pegar caería en la ventana equivocada. El descarte lo registra `ventana` en
/// el hilo principal, antes de que la interfaz pida pegar, así que para cuando
/// se consulta acá ya está asentado (#84, hallazgo de revisión).
///
/// Tampoco pega si la apertura cambió: `generacion` es la de la apertura en que
/// la interfaz eligió la fila, y sólo se inyecta si sigue siendo la vigente. Una
/// reapertura con la copia en vuelo sube la generación y limpia la marca de
/// descarte en el mismo paso; sin esta comprobación ese pegado caería en la
/// ventana que tuviera el foco tras reabrir (#108).
#[tauri::command]
pub fn pegar_en_foco(estado: State<'_, Estado>, generacion: u64) {
    if let Some(ayudante) = crate::pegar::ayudante_para_pegar(
        estado.pegar_en_foco,
        crate::ventana::hubo_descarte(),
        generacion,
        crate::ventana::generacion(),
        crate::pegar::Ayudante::detectar(),
    ) {
        ayudante.inyectar(generacion);
    }
}

/// La generación de la apertura vigente (ver `ventana::GENERACION`).
///
/// La interfaz la consulta una vez al montar, justo después de registrar el
/// manejador de `prism:mostrada`: si la ventana se mostró al arrancar —el atajo
/// levantó el proceso— el evento de esa primera apertura salió antes de que
/// hubiera quién lo escuchara, y sin esto la interfaz se quedaría con la
/// generación 0 y el primer pegado no caería nunca. Con esto arranca sincronizada
/// (#108).
#[tauri::command]
pub fn generacion_apertura() -> u64 {
    crate::ventana::generacion()
}

/// Le manda `SIGTERM` al proceso cuyo PID llega como texto —es el `id` de la
/// fila—. El núcleo de la ejecución de una fila de proceso.
///
/// El PID se parsea acá: un `id` que no es un número no cierra nada, y conviene
/// que el error lo diga en vez de que la conversión falle muda. El resto
/// —permisos, que ya no exista— lo cuenta `procesos::matar` con el errno
/// (decisión 2 del taller: nunca roto).
pub(crate) fn matar_proceso(pid: &str) -> Result<(), String> {
    let pid = pid
        .trim()
        .parse::<u32>()
        .map_err(|_| "lanzador.cierrePidInvalido".to_string())?;
    crate::proveedores::procesos::matar(pid)
}

/// Abre la configuración en una sección. El núcleo de la ejecución de una fila
/// de configuración.
///
/// Con el identificador como argumento, que es lo que `vasak-settings` entiende:
/// `vasak-settings network-wifi`. Sin él abriría la portada, que para quien
/// eligió «Wi-Fi» es lo mismo que no hacer nada.
pub(crate) fn abrir_seccion(hay_scope: bool, seccion: &str) -> Result<(), String> {
    // El identificador sale del archivo que publica la configuración, pero se
    // comprueba igual antes de meterlo en una línea de comandos: son minúsculas
    // y guiones, como los nombres del router.
    if seccion.is_empty()
        || !seccion
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("«{seccion}» no es un nombre de sección"));
    }

    let mut argumentos = vec!["vasak-settings".to_string(), seccion.to_string()];

    if hay_scope {
        argumentos = comando::envolver_en_scope(argumentos);
    }

    comando::lanzar(&argumentos)
}

/// Abre una dirección o un archivo con lo que corresponda.
///
/// Por `xdg-open`, que es quien sabe cuál es el navegador y con qué se abre un
/// `.odt`. Y en un ámbito de systemd por lo mismo que las aplicaciones: lo que
/// se abra no tiene que morirse con el lanzador.
#[tauri::command]
pub fn abrir(estado: State<'_, Estado>, destino: String) -> Result<(), String> {
    abrir_destino(estado.hay_scope, &destino)
}

/// El núcleo de `abrir`, compartido con la ejecución de las filas que se abren
/// —web, archivo, reciente—.
pub(crate) fn abrir_destino(hay_scope: bool, destino: &str) -> Result<(), String> {
    let mut argumentos = vec!["xdg-open".to_string(), destino.to_string()];

    if hay_scope {
        argumentos = comando::envolver_en_scope(argumentos);
    }

    comando::lanzar(&argumentos)
}

/// Ejecuta un comando de shell. El núcleo de la ejecución de una fila de
/// comando.
///
/// Por `sh -c` y no desarmándolo acá: quien escribe `> ls | wc -l` espera que
/// las tuberías y las comillas signifiquen lo que significan en una shell.
pub(crate) fn ejecutar_comando(hay_scope: bool, comando_escrito: &str) -> Result<(), String> {
    let comando_escrito = comando_escrito.trim();
    if comando_escrito.is_empty() {
        return Err("no hay nada que ejecutar".to_string());
    }

    let mut argumentos = vec![
        "sh".to_string(),
        "-c".to_string(),
        comando_escrito.to_string(),
    ];

    if hay_scope {
        argumentos = comando::envolver_en_scope(argumentos);
    }

    comando::lanzar(&argumentos)
}

/// Arma el `wl-copy` con el que `copiar` manda el texto al portapapeles.
///
/// Separado de `copiar` para poder comprobar sus argumentos sin spawnear el
/// proceso: `copiar` sólo le agrega `.spawn()`. `--type text/plain` hace que el
/// contenido viaje como texto plano y no se lo infiera: un fragmento como
/// `<b>hola</b>` que `wl-copy` ofreciera como `text/html` se pegaría con formato
/// donde se espera literal.
fn comando_copiar() -> std::process::Command {
    use std::process::{Command, Stdio};

    let mut comando = Command::new("wl-copy");
    comando
        .args(["--type", "text/plain"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    comando
}

/// Copia un texto al portapapeles.
///
/// Por `wl-copy` y no por una API de Wayland propia: en esta sesión el
/// portapapeles es un protocolo privilegiado y el permiso lo tiene `wl-copy`,
/// que es justo para esto. Pedirlo acá sería pedir un permiso más para hacer lo
/// mismo.
#[tauri::command]
pub fn copiar(texto: String) -> Result<(), String> {
    copiar_texto(&texto)
}

/// El núcleo de `copiar`, compartido con la ejecución de las filas que se copian
/// —una cuenta, un emoji, un fragmento—. Toma `&str` porque quien ejecuta ya
/// tiene el texto prestado en la fila.
pub(crate) fn copiar_texto(texto: &str) -> Result<(), String> {
    use std::io::Write;

    let mut hijo = comando_copiar()
        .spawn()
        .map_err(|error| format!("no se pudo copiar: {error}"))?;

    hijo.stdin
        .as_mut()
        .ok_or("wl-copy no aceptó la entrada")?
        .write_all(texto.as_bytes())
        .map_err(|error| format!("no se pudo escribir en wl-copy: {error}"))?;

    // Se espera a que termine: `wl-copy` sin `--foreground` se va al fondo solo,
    // así que esto vuelve enseguida, y no esperarlo dejaría un zombi por cada
    // número copiado.
    let estado = hijo
        .wait()
        .map_err(|error| format!("wl-copy terminó mal: {error}"))?;

    // `wait` devuelve `Ok` para un hijo que terminó mal, así que sin mirar el
    // estado esto decía que copió cuando no copió nada — y el usuario se entera
    // recién al pegar.
    if !estado.success() {
        return Err(format!("wl-copy terminó con {estado}"));
    }

    Ok(())
}

/// Arma el `wl-paste` con el que se lee el portapapeles para `{portapapeles}`.
///
/// Separado para poder comprobar sus argumentos sin leer el portapapeles real.
/// `--no-newline` evita el salto de línea que `wl-paste` agrega al final.
/// `--type text` lo restringe a texto: un portapapeles que sólo ofrece una imagen
/// no se cuela como bytes crudos convertidos a UTF-8 con pérdida.
fn comando_pegar() -> std::process::Command {
    use std::process::{Command, Stdio};

    let mut comando = Command::new("wl-paste");
    comando
        .args(["--no-newline", "--type", "text"])
        .stderr(Stdio::null());
    comando
}

/// Cuántos bytes del portapapeles se leen como mucho. Un fragmento razonable no
/// necesita más, y el tope evita que una transferencia enorme coma memoria antes
/// de que el límite de resultados aplique.
const TOPE_PORTAPAPELES: u64 = 1 << 20; // 1 MiB

/// Cuánto se espera a `wl-paste` antes de desistir. Si el dueño del portapapeles
/// deja la transferencia abierta, la búsqueda del lanzador no se puede colgar por
/// eso: al vencerse se mata al proceso y `{portapapeles}` expande a vacío.
const ESPERA_PORTAPAPELES: std::time::Duration = std::time::Duration::from_millis(500);

/// Lee el portapapeles como texto, o una cadena vacía si está vacío, no ofrece
/// texto, falla, o no contesta a tiempo.
///
/// `wl-paste` sale con error cuando el portapapeles está vacío o no ofrece texto;
/// en ese caso `{portapapeles}` expande a nada, que es lo razonable. La lectura va
/// con tope de bytes y con deadline —y se mata al proceso si se vence— para que ni
/// una transferencia enorme ni una que no cierra puedan colgar la búsqueda, que
/// espera esto antes de filtrar.
fn leer_portapapeles() -> String {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::Instant;

    let mut hijo = match comando_pegar().stdout(Stdio::piped()).spawn() {
        Ok(hijo) => hijo,
        Err(_) => return String::new(),
    };

    // La salida se lee en otro hilo: así una lectura que se queda esperando no
    // bloquea el reloj del deadline, y matar al hijo corta ese `read`.
    let salida = hijo.stdout.take();
    let lector = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = salida {
            let _ = s.take(TOPE_PORTAPAPELES).read_to_end(&mut buf);
        }
        buf
    });

    let inicio = Instant::now();
    loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => {
                let buf = lector.join().unwrap_or_default();
                return if estado.success() {
                    String::from_utf8_lossy(&buf).into_owned()
                } else {
                    String::new()
                };
            }
            Ok(None) if inicio.elapsed() >= ESPERA_PORTAPAPELES => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                let _ = lector.join();
                return String::new();
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(_) => return String::new(),
        }
    }
}

/// Lanza una aplicación del catálogo —o una de sus acciones— y anota el uso. El
/// núcleo de la ejecución de una fila de aplicación.
pub(crate) fn lanzar_aplicacion(
    catalogo: &Catalogo,
    uso: Option<&Mutex<frecuencia::Uso>>,
    hay_scope: bool,
    id: &str,
    accion: Option<&str>,
) -> Result<(), String> {
    let aplicaciones = catalogo.aplicaciones();
    let aplicacion = aplicaciones
        .iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("no está la aplicación {id}"))?;

    // Una acción trae su propia línea; sin acción, la de la aplicación.
    let linea = match accion {
        Some(cual) => {
            &aplicacion
                .acciones
                .iter()
                .find(|una| una.id == cual)
                .ok_or_else(|| format!("{id} no tiene la acción {cual}"))?
                .exec
        }
        None => &aplicacion.exec,
    };

    let argumentos = comando::armar(
        linea,
        &aplicacion.nombre,
        aplicacion.icono.as_deref(),
        &aplicacion.ruta,
        aplicacion.terminal,
        hay_scope,
    )
    .ok_or_else(|| format!("no se pudo armar el comando de {id}"))?;

    comando::lanzar(&argumentos)?;

    // Se anota después de lanzar y no antes: lo que no se pudo abrir no cuenta
    // como usado, o el primer puesto se lo quedaría una entrada rota.
    if let Some(uso) = uso {
        let _ = uso
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .anotar(&frecuencia::clave(id, accion));
    }

    Ok(())
}

/// Corre algo sobre el registro de uso, o avisa que no hay registro.
///
/// Sin la base no se puede fijar ni soltar nada, y decirlo es mejor que un pin
/// que parece que anduvo y no persiste (decisión 2 del taller: nunca roto). La
/// clave la traduce la ventana, como el resto de los errores que suben de acá.
///
/// Toma el registro suelto —`Option<&Mutex<Uso>>`— y no el `Estado` entero para
/// poder probarse con una base en memoria y con `None`, que son las dos ramas
/// que importan; armar un `Estado` completo sólo para esto sería andamiaje.
fn con_registro(
    uso: Option<&Mutex<frecuencia::Uso>>,
    que: impl FnOnce(&frecuencia::Uso) -> Result<(), String>,
) -> Result<(), String> {
    let uso = uso.ok_or_else(|| "lanzador.sinRegistroUso".to_string())?;
    let guardado = uso.lock().unwrap_or_else(|e| e.into_inner());
    que(&guardado)
}

/// Fija una fila para que aparezca primero cuando coincide.
///
/// Es una elección explícita de quien usa el lanzador, no algo que se deduzca
/// del uso: por eso lo decide quien escribe, con su propio comando, y no el
/// `anotar` que corre al lanzar. La clave es la misma que la de la frecuencia —la
/// fila, o la fila y su acción—, así que fijar «ventana privada» no fija Firefox.
#[tauri::command]
pub fn fijar(estado: State<'_, Estado>, id: String, accion: Option<String>) -> Result<(), String> {
    con_registro(estado.uso.as_deref(), |uso| {
        uso.fijar(&frecuencia::clave(&id, accion.as_deref()))
    })
}

/// La suelta: vuelve a ordenarse por texto y uso como cualquier otra.
#[tauri::command]
pub fn soltar(estado: State<'_, Estado>, id: String, accion: Option<String>) -> Result<(), String> {
    con_registro(estado.uso.as_deref(), |uso| {
        uso.soltar(&frecuencia::clave(&id, accion.as_deref()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copiar_manda_el_contenido_como_texto_plano_a_wl_copy() {
        let comando = comando_copiar();
        assert_eq!(comando.get_program().to_string_lossy(), "wl-copy");
        let args: Vec<String> = comando
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2).any(|w| w == ["--type", "text/plain"]),
            "faltan `--type text/plain` en {args:?}"
        );
    }

    #[test]
    fn pegar_lee_el_portapapeles_con_wl_paste_sin_salto_de_linea_extra() {
        let comando = comando_pegar();
        assert_eq!(comando.get_program().to_string_lossy(), "wl-paste");
        let args: Vec<String> = comando
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"--no-newline".to_string()), "args: {args:?}");
    }

    #[test]
    fn pegar_pide_solo_texto_para_no_colar_una_imagen_como_bytes() {
        let comando = comando_pegar();
        let args: Vec<String> = comando
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2).any(|w| w == ["--type", "text"]),
            "faltan `--type text` en {args:?}"
        );
    }

    #[test]
    fn matar_proceso_con_un_id_que_no_es_numero_devuelve_la_clave_de_pid_invalido() {
        for id in ["", "abc", "-5", "12x", "1.5"] {
            assert_eq!(
                matar_proceso(id),
                Err("lanzador.cierrePidInvalido".to_string()),
                "con «{id}»"
            );
        }
    }

    #[test]
    fn matar_proceso_con_cero_o_fuera_de_rango_devuelve_la_clave_de_pid_invalido() {
        for id in ["0", "4294967295", "2147483648"] {
            assert_eq!(
                matar_proceso(id),
                Err("lanzador.cierrePidInvalido".to_string()),
                "con «{id}»"
            );
        }
    }

    #[test]
    fn matar_proceso_recorta_los_espacios_y_cierra_el_proceso() {
        let mut hijo = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        assert_eq!(matar_proceso(&format!(" {} ", hijo.id())), Ok(()));
        assert!(!hijo.wait().unwrap().success());
    }

    #[test]
    fn matar_proceso_de_un_pid_que_ya_no_existe_devuelve_la_clave_de_ya_no_existe() {
        let mut hijo = std::process::Command::new("true").spawn().unwrap();
        let pid = hijo.id();
        hijo.wait().unwrap();
        assert_eq!(
            matar_proceso(&pid.to_string()),
            Err("lanzador.cierreYaNoExiste".to_string())
        );
    }

    fn fila(id: &str, accion: Option<&str>, titulo: &str, puntaje: f64) -> Resultado {
        Resultado {
            id: id.to_string(),
            accion: accion.map(str::to_string),
            titulo: titulo.to_string(),
            subtitulo: None,
            subtitulo_dato: None,
            icono: None,
            puntaje,
            origen: crate::catalogo::aplicacion::Origen::Aplicacion,
        }
    }

    fn fijados(claves: &[&str]) -> HashSet<String> {
        claves.iter().map(|c| c.to_string()).collect()
    }

    fn ids(filas: &[FilaUi]) -> Vec<&str> {
        filas.iter().map(|f| f.resultado.id.as_str()).collect()
    }

    /// Una acción de sistema (apagar, reiniciar…) es destructiva: nunca debe
    /// quedar arriba de una aplicación que coincide igual o mejor. La colisión
    /// real es «apagar» contra la aplicación «Apagar pantalla» (~90): la acción
    /// exacta vale 100 × `PESO` = 85 y tiene que quedar por debajo. Los puntajes
    /// no están escritos a mano: salen de `puntaje` y de `sistema::buscar`, así
    /// que subir `PESO` por encima de 0,85 vuelve a meter la acción arriba de la
    /// aplicación (la regresión del issue) y rompe esta prueba. Los títulos están
    /// elegidos para que, en un empate, ganara la acción por orden alfabético
    /// («Apagar» < «Apagar pantalla»): lo que decide es el puntaje.
    #[test]
    fn una_accion_de_sistema_no_queda_arriba_de_una_aplicacion_que_coincide_igual_o_mejor() {
        let app = crate::catalogo::puntaje::puntaje("apagar", "Apagar pantalla");
        let accion = crate::proveedores::sistema::buscar("es", "apagar", 8)
            .into_iter()
            .find(|f| f.id == "apagar")
            .expect("«apagar» tiene que encontrar la acción Apagar");

        assert!(
            accion.puntaje < app,
            "la acción ({}) no puede alcanzar a la aplicación ({app})",
            accion.puntaje
        );

        let salida = rankear(
            vec![
                accion,
                fila("pantalla.desktop", None, "Apagar pantalla", app),
            ],
            None,
            &HashSet::new(),
            10,
        );
        assert_eq!(ids(&salida), ["pantalla.desktop", "apagar"]);
    }

    /// Hermana de la anterior para la consulta por **prefijo**: «apag» contra
    /// una aplicación cuyo nombre tiene una palabra que empieza con lo escrito,
    /// «Opciones de apagado» (80, el escalón de «palabra»), y la acción Apagar
    /// (90 × `PESO` = 76,5). Subir `PESO` por encima de 0,85 lleva la acción por
    /// prefijo a 81, por encima de la aplicación (80): la regresión original del
    /// issue. Los puntajes salen de `puntaje` y de `sistema::buscar`, no están
    /// escritos a mano, y los títulos hacen que un empate lo ganara la acción por
    /// orden alfabético («Apagar» < «Opciones de apagado»): decide el puntaje.
    /// No sirve «Apagar pantalla»: empieza con «apag» y puntúa 90, y ahí la
    /// acción (hasta 0,9 de `PESO`) nunca la alcanza, así que no detecta nada.
    #[test]
    fn una_accion_de_sistema_por_prefijo_no_queda_arriba_de_una_aplicacion_que_coincide_igual() {
        let app = crate::catalogo::puntaje::puntaje("apag", "Opciones de apagado");
        let accion = crate::proveedores::sistema::buscar("es", "apag", 8)
            .into_iter()
            .find(|f| f.id == "apagar")
            .expect("«apag» tiene que encontrar la acción Apagar por prefijo");

        assert!(
            accion.puntaje < app,
            "la acción por prefijo ({}) no puede alcanzar a la aplicación ({app})",
            accion.puntaje
        );

        let salida = rankear(
            vec![
                accion,
                fila("opciones.desktop", None, "Opciones de apagado", app),
            ],
            None,
            &HashSet::new(),
            10,
        );
        assert_eq!(ids(&salida), ["opciones.desktop", "apagar"]);
    }

    #[test]
    fn lo_fijado_va_primero_aunque_su_texto_coincida_menos() {
        let filas = vec![
            fila("a.desktop", None, "A", 500.0),
            fila("b.desktop", None, "B", 1.0),
        ];

        let salida = rankear(filas, None, &fijados(&["b.desktop"]), 10);

        assert_eq!(ids(&salida), ["b.desktop", "a.desktop"]);
        assert!(salida[0].fijado);
        assert!(!salida[1].fijado);
    }

    #[test]
    fn entre_dos_fijadas_va_primero_la_de_mayor_puntaje() {
        let filas = vec![
            fila("a.desktop", None, "A", 5.0),
            fila("b.desktop", None, "B", 50.0),
            fila("c.desktop", None, "C", 500.0),
        ];

        let salida = rankear(filas, None, &fijados(&["a.desktop", "b.desktop"]), 10);

        assert_eq!(ids(&salida), ["b.desktop", "a.desktop", "c.desktop"]);
    }

    #[test]
    fn la_cuenta_va_adelante_de_todo_incluso_de_lo_fijado() {
        let filas = vec![fila("a.desktop", None, "A", 1.0)];
        let cuenta = fila("4", None, "4", 1000.0);

        let salida = rankear(filas, Some(cuenta), &fijados(&["a.desktop", "4"]), 10);

        assert_eq!(ids(&salida), ["4", "a.desktop"]);
        assert!(salida[1].fijado);
    }

    #[test]
    fn la_cuenta_no_figura_como_fijada() {
        let cuenta = fila("4", None, "4", 1000.0);

        let salida = rankear(Vec::new(), Some(cuenta), &HashSet::new(), 10);

        assert_eq!(salida.len(), 1);
        assert!(!salida[0].fijado);
    }

    #[test]
    fn fijar_la_accion_no_marca_la_aplicacion() {
        let filas = vec![
            fila("firefox.desktop", None, "Firefox", 100.0),
            fila("firefox.desktop", Some("privada"), "Ventana privada", 10.0),
        ];

        let salida = rankear(filas, None, &fijados(&["firefox.desktop#privada"]), 10);

        assert_eq!(salida[0].resultado.accion.as_deref(), Some("privada"));
        assert!(salida[0].fijado);
        assert_eq!(salida[1].resultado.accion, None);
        assert!(!salida[1].fijado);
    }

    #[test]
    fn fijar_la_aplicacion_no_marca_su_accion() {
        let filas = vec![
            fila("firefox.desktop", Some("privada"), "Ventana privada", 100.0),
            fila("firefox.desktop", None, "Firefox", 10.0),
        ];

        let salida = rankear(filas, None, &fijados(&["firefox.desktop"]), 10);

        assert_eq!(salida[0].resultado.accion, None);
        assert!(salida[0].fijado);
        assert!(!salida[1].fijado);
    }

    #[test]
    fn sin_fijados_se_ordena_por_puntaje_y_desempata_por_titulo() {
        let filas = vec![
            fila("z.desktop", None, "Zeta", 10.0),
            fila("b.desktop", None, "Beta", 10.0),
            fila("m.desktop", None, "Mayor", 99.0),
        ];

        let salida = rankear(filas, None, &HashSet::new(), 10);

        assert_eq!(ids(&salida), ["m.desktop", "b.desktop", "z.desktop"]);
        assert!(salida.iter().all(|f| !f.fijado));
    }

    #[test]
    fn el_limite_recorta_despues_de_ordenar() {
        let filas = vec![
            fila("a.desktop", None, "A", 1.0),
            fila("b.desktop", None, "B", 2.0),
            fila("c.desktop", None, "C", 3.0),
        ];

        let salida = rankear(filas, None, &fijados(&["a.desktop"]), 2);

        assert_eq!(ids(&salida), ["a.desktop", "c.desktop"]);
    }

    #[test]
    fn una_fila_serializa_el_resultado_y_fijado_al_mismo_nivel() {
        let salida = rankear(
            vec![fila("a.desktop", None, "A", 1.0)],
            None,
            &fijados(&["a.desktop"]),
            10,
        );

        let json = serde_json::to_value(&salida[0]).unwrap();

        assert_eq!(json["id"], "a.desktop");
        assert_eq!(json["fijado"], true);
        assert!(json.get("resultado").is_none());
    }

    #[test]
    fn sin_fijar_marca_todas_como_no_fijadas() {
        let salida = sin_fijar(vec![fila("a", None, "A", 1.0), fila("b", None, "B", 1.0)]);

        assert_eq!(salida.len(), 2);
        assert!(salida.iter().all(|f| !f.fijado));
    }

    #[test]
    fn sin_registro_de_uso_no_se_puede_fijar_ni_soltar() {
        let fijar = con_registro(None, |uso| uso.fijar("x"));
        let soltar = con_registro(None, |uso| uso.soltar("x"));

        assert_eq!(fijar, Err("lanzador.sinRegistroUso".to_string()));
        assert_eq!(soltar, Err("lanzador.sinRegistroUso".to_string()));
    }

    #[test]
    fn con_registro_fija_y_la_clave_queda_fijada() {
        let registro = Mutex::new(frecuencia::Uso::en_memoria().unwrap());

        assert_eq!(con_registro(Some(&registro), |uso| uso.fijar("x")), Ok(()));

        assert!(registro.lock().unwrap().esta_fijado("x"));
    }

    #[test]
    fn con_registro_suelta_y_la_clave_deja_de_estar_fijada() {
        let registro = Mutex::new(frecuencia::Uso::en_memoria().unwrap());
        registro.lock().unwrap().fijar("x").unwrap();

        assert_eq!(con_registro(Some(&registro), |uso| uso.soltar("x")), Ok(()));

        assert!(!registro.lock().unwrap().esta_fijado("x"));
    }

    #[test]
    fn con_registro_propaga_el_error_del_cierre_tal_cual() {
        let registro = Mutex::new(frecuencia::Uso::en_memoria().unwrap());

        let salida = con_registro(Some(&registro), |_| Err("falló la base".to_string()));

        assert_eq!(salida, Err("falló la base".to_string()));
    }

    #[test]
    fn con_registro_sigue_andando_si_otro_hilo_dejó_el_candado_envenenado() {
        let registro = std::sync::Arc::new(Mutex::new(frecuencia::Uso::en_memoria().unwrap()));
        let otro = registro.clone();
        let _ = std::thread::spawn(move || {
            let _guardado = otro.lock().unwrap();
            panic!("se cae con el candado tomado");
        })
        .join();

        assert_eq!(con_registro(Some(&registro), |uso| uso.fijar("x")), Ok(()));
        assert!(registro
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .esta_fijado("x"));
    }

    #[test]
    fn sin_registro_de_uso_no_hay_pesos_ni_fijados() {
        let (pesos, fijados) = pesos_y_fijados(None);

        assert!(pesos.is_empty());
        assert!(fijados.is_empty());
    }

    #[test]
    fn pesos_y_fijados_salen_de_la_misma_base() {
        let registro = Mutex::new(frecuencia::Uso::en_memoria().unwrap());
        {
            let uso = registro.lock().unwrap();
            uso.anotar("firefox.desktop").unwrap();
            uso.fijar("firefox.desktop").unwrap();
        }

        let (pesos, fijados) = pesos_y_fijados(Some(&registro));

        assert!(pesos.contains_key("firefox.desktop"));
        assert!(fijados.contains("firefox.desktop"));
        assert_eq!(fijados.len(), 1);
    }

    #[test]
    fn el_comando_de_acciones_secundarias_devuelve_lo_que_resuelve_secundarias() {
        let mut archivo = fila("/home/ana/informe.pdf", None, "informe.pdf", 100.0);
        archivo.origen = crate::catalogo::aplicacion::Origen::Archivo;
        assert_eq!(
            acciones_secundarias(archivo.clone()),
            crate::proveedores::acciones::secundarias(&archivo)
        );
        assert!(!acciones_secundarias(archivo).is_empty());
    }

    #[test]
    fn la_fila_que_manda_la_ventana_con_el_campo_fijado_deserializa_a_resultado() {
        // La ventana manda la `FilaUi` entera: el `fijado` extra no debe romper.
        let json = serde_json::json!({
            "id": "https://vasak.net.ar",
            "accion": null,
            "titulo": "vasak.net.ar",
            "subtitulo": null,
            "subtituloDato": null,
            "icono": null,
            "puntaje": 10.0,
            "origen": "web",
            "fijado": true,
        });
        let resultado: Resultado = serde_json::from_value(json).unwrap();
        let acciones = acciones_secundarias(resultado);
        assert_eq!(acciones.len(), 1);
        assert_eq!(acciones[0].id, "copiar-direccion");
        assert_eq!(acciones[0].dato, "https://vasak.net.ar");
    }

    #[test]
    fn generacion_apertura_expone_la_generacion_de_la_ventana() {
        assert_eq!(generacion_apertura(), crate::ventana::generacion());
    }
}
