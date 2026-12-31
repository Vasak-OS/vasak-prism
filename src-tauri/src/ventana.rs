//! La ventana, que se construye una vez y se muestra muchas.
//!
//! Es de lo que depende que el lanzador se sienta instantáneo. La búsqueda que
//! había en el escritorio creaba la ventana en cada apertura y la **cerraba** al
//! perder el foco, así que cada vez pagaba el arranque completo de un WebView:
//! unos cientos de milisegundos con la pantalla vacía. Acá la ventana se
//! construye al levantar la sesión, escondida, y el atajo sólo la muestra.
//!
//! # Por qué una superficie de capa y no una ventana normal
//!
//! En Wayland el compositor pone las ventanas donde quiere. Un lanzador tiene
//! que aparecer centrado y encima de todo, y tiene que poder quedarse con el
//! teclado aunque no sea la ventana «activa»; nada de eso se pide con una
//! ventana común. `gtk-layer-shell` sí, así que el WebView de Tauri se muda a
//! una ventana de capa y el armazón que Tauri creó queda escondido y vacío.
//!
//! # Y qué pasa si el compositor no la da
//!
//! `zwlr_layer_shell_v1` es un protocolo privilegiado: en VasakOS lo reparte el
//! plugin `permisos-globales` de wayfire, y sólo a los programas que lo
//! necesitan. Hasta que Prism esté en esa lista —y en cualquier otro
//! escritorio— el protocolo no está.
//!
//! Sin comprobarlo, eso no era un modo degradado sino un **aborto**:
//! gtk-layer-shell avisa que cae a XDG shell, las llamadas siguientes se hacen
//! igual sobre una superficie que no es de capa, y libwayland corta el proceso
//! con SIGABRT. Un lanzador que no arranca es peor que uno mal ubicado, así que
//! se pregunta antes y, si no está, se usa la ventana común: se ve peor —el
//! compositor la pone donde quiere y no se queda con el teclado— pero abre.
//!
//! Los objetos de GTK no son `Send`, así que la ventana vive en un
//! `thread_local` del hilo principal y todo lo que la toca pasa por
//! `run_on_main_thread`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use gtk::prelude::*;
use gtk_layer_shell::{KeyboardMode, Layer, LayerShell};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// El nombre de la ventana de Tauri. Es el que nombra la capacidad.
pub const ETIQUETA: &str = "main";

/// Cómo se identifica la superficie ante el compositor.
const ESPACIO: &str = "vasak-prism";

const ANCHO: f64 = 720.0;
const ALTO: f64 = 560.0;

/// Se emite cuando la ventana aparece: la interfaz enfoca el campo y limpia lo
/// que hubiera quedado de la vez anterior. Lleva de dato la generación de la
/// apertura (ver `GENERACION`), que la interfaz recuerda para atar a ella el
/// pegado que pida.
pub const MOSTRADA: &str = "prism:mostrada";

/// La «generación» de la apertura: sube una por cada vez que la ventana aparece.
///
/// Es el eslabón que le falta a `HUBO_DESCARTE` para cerrar un hueco del
/// type-to-paste (#108): descartar y **reabrir** con una copia en vuelo limpia
/// `HUBO_DESCARTE` en la reapertura, y el pegado pendiente de la interacción
/// previa ya no vería el descarte. La reapertura, en cambio, sube esta
/// generación, así que el pegado que la interfaz pide atado a la generación
/// vieja deja de ser el vigente y no se inyecta —el texto, como siempre, ya
/// quedó copiado—. Es el análogo en Rust del `pasteGen` de la interfaz: ésta
/// captura la generación al elegir la fila y sólo pega si sigue siendo la
/// corriente cuando la copia resuelve.
///
/// `AtomicU64` y no `thread_local` por lo mismo que `HUBO_DESCARTE`: la escribe
/// el hilo principal al mostrar y la lee `pegar_en_foco` desde el hilo del
/// comando.
static GENERACION: AtomicU64 = AtomicU64::new(0);

/// Si el usuario descartó la barra —Escape o un clic en otra ventana— desde que
/// se abrió por última vez. Lo consulta `pegar_en_foco` antes de inyectar: tras
/// un descarte el foco ya no es el de antes, y pegar caería en la ventana
/// equivocada (#84, hallazgo de revisión). Se limpia en cada apertura.
///
/// Es un `static` y no un `thread_local` a propósito: los manejadores de GTK lo
/// escriben en el hilo principal y `pegar_en_foco` lo lee desde el hilo del
/// comando. El orden lo garantiza el flujo —el descarte corre en el hilo
/// principal antes de que la interfaz, ya recuperada la copia, pida pegar—, no
/// el tiempo.
static HUBO_DESCARTE: AtomicBool = AtomicBool::new(false);

/// Si la barra se está ocultando por decisión propia —eligió un resultado, o se
/// alternó o se cerró con Escape— y no porque el usuario movió el foco a otra
/// ventana. Esconder una superficie de capa dispara igual un `focus-out`; sin
/// esta marca ese `focus-out` se confundiría con un descarte y cancelaría un
/// pegado legítimo. Se pone antes de cada ocultamiento propio y se limpia en
/// cada apertura; mientras está puesta la ventana está escondida, así que no
/// puede tapar un descarte real.
static OCULTANDO_LA_APP: AtomicBool = AtomicBool::new(false);

/// La ventana que se muestra, sea cual sea la que se pudo armar.
enum Superficie {
    /// Lo normal en VasakOS: centrada, encima de todo y con el teclado.
    Capa(gtk::Window),
    /// Lo que queda cuando el compositor no da layer-shell. Se guarda la ventana
    /// de Tauri y no la de GTK: mostrarla a mano con `gtk::Window::show` no
    /// alcanza —los widgets de adentro nunca se mostraron y la ventana aparece
    /// vacía o no aparece—, y Tauri ya sabe hacerlo.
    /// En caja porque una `WebviewWindow` pesa casi un kilobyte y la otra
    /// variante ocho bytes: sin la caja, el enum entero mide lo que la más
    /// grande y se paga en cada copia.
    Comun(Box<tauri::WebviewWindow>),
}

impl Superficie {
    fn mostrar(&self) {
        match self {
            Self::Capa(ventana) => {
                ventana.show();
                ventana.present();
            }
            Self::Comun(ventana) => {
                let _ = ventana.show();
                let _ = ventana.set_focus();
            }
        }
    }

    fn esconder(&self) {
        match self {
            Self::Capa(ventana) => ventana.hide(),
            Self::Comun(ventana) => {
                let _ = ventana.hide();
            }
        }
    }

    fn esta_visible(&self) -> bool {
        match self {
            Self::Capa(ventana) => ventana.is_visible(),
            Self::Comun(ventana) => ventana.is_visible().unwrap_or(false),
        }
    }
}

thread_local! {
    /// La ventana. Se guarda y no se olvida con `mem::forget` porque hay que
    /// poder mostrarla y esconderla, que es todo lo que hace.
    static VENTANA: RefCell<Option<Superficie>> = const { RefCell::new(None) };
}

/// Construye la ventana, escondida. Se llama una sola vez, al arrancar.
pub fn montar(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let webview = WebviewWindowBuilder::new(app, ETIQUETA, WebviewUrl::App("index.html".into()))
        .title("Prism")
        .decorations(false)
        .transparent(true)
        .inner_size(ANCHO, ALTO)
        .visible(false)
        .skip_taskbar(true)
        .build()?;

    let armazon = webview.gtk_window()?;

    // Se pregunta antes de tocar nada: gtk-layer-shell avisa y sigue igual, y
    // la llamada siguiente sobre una superficie que no es de capa termina en un
    // aborto de libwayland.
    if !gtk_layer_shell::is_supported() {
        eprintln!(
            "vasak-prism: el compositor no da zwlr_layer_shell_v1; \
             la ventana va a ser una común, sin centrado ni teclado exclusivo"
        );
        montar_comun(&armazon, &webview);
        VENTANA
            .with(|guardada| *guardada.borrow_mut() = Some(Superficie::Comun(Box::new(webview))));
        return Ok(());
    }

    let capa = gtk::Window::new(gtk::WindowType::Toplevel);
    capa.set_decorated(false);
    // La capa pide el tamaño a esta ventana y no al armazón de Tauri: sin
    // pedirlo, el eje que no está anclado a sus dos bordes se encoge a lo que
    // pida WebKit, que es nada.
    capa.set_size_request(ANCHO as i32, ALTO as i32);

    capa.init_layer_shell();
    capa.set_namespace(ESPACIO);
    // Encima de todo, incluido el panel: si el lanzador apareciera debajo,
    // buscar con el panel en pantalla completa no mostraría nada.
    capa.set_layer(Layer::Overlay);
    // Sin anclar a ningún borde, que en layer-shell es «centrado».
    // Y con el teclado en exclusiva: es lo único que hay para escribir mientras
    // está abierto, y sin esto las teclas se las queda la ventana de atrás.
    capa.set_keyboard_mode(KeyboardMode::Exclusive);

    mudar_el_webview(&armazon, &capa)?;
    hacer_transparente(&capa);
    let _ = webview.set_background_color(Some(tauri::webview::Color(0, 0, 0, 0)));

    // Escape y la pérdida de foco se atienden acá y no en la página: la
    // superficie es la dueña del teclado, y un clic que cae en otra ventana no
    // llega nunca al WebView.
    capa.connect_key_press_event(|ventana, evento| {
        if evento.keyval() == gdk::keys::constants::Escape {
            // Escape es un descarte inequívoco: se anota para que un pegado en
            // vuelo no caiga en la ventana que recupere el foco, y se marca el
            // ocultamiento propio para que el focus-out que viene atrás no
            // vuelva a contarlo.
            HUBO_DESCARTE.store(true, Ordering::SeqCst);
            OCULTANDO_LA_APP.store(true, Ordering::SeqCst);
            ventana.hide();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });

    capa.connect_focus_out_event(|ventana, _| {
        // Perder el foco sin que la app se esté ocultando a propósito es un
        // descarte real: el usuario pasó a otra ventana. Si en cambio la app se
        // está escondiendo —eligió, Escape o alternar— el focus-out es
        // consecuencia de eso y no un descarte.
        if !OCULTANDO_LA_APP.load(Ordering::SeqCst) {
            HUBO_DESCARTE.store(true, Ordering::SeqCst);
        }
        ventana.hide();
        glib::Propagation::Proceed
    });

    // Se muestra y se esconde enseguida: `show_all` es lo que realiza los
    // widgets de adentro, y sin realizarlos la primera apertura de verdad
    // volvería a pagar lo que este módulo vino a evitar.
    capa.show_all();
    capa.hide();
    armazon.hide();

    VENTANA.with(|guardada| *guardada.borrow_mut() = Some(Superficie::Capa(capa)));

    Ok(())
}

/// Lo poco que se puede pedir sin layer-shell.
///
/// Centrar y quedar encima son pedidos que el compositor puede ignorar —en
/// Wayland la ventana no elige dónde va—, pero pedirlos no cuesta nada y en un
/// escritorio que los respete la ventana queda donde corresponde.
fn montar_comun(armazon: &gtk::ApplicationWindow, webview: &tauri::WebviewWindow) {
    armazon.set_decorated(false);
    armazon.set_keep_above(true);
    armazon.set_position(gtk::WindowPosition::CenterAlways);

    // El foco perdido se atiende por el evento de Tauri y no por el de GTK: acá
    // la ventana se muestra y se esconde con la API de Tauri, y mezclar las dos
    // deja a Tauri creyendo que está visible una ventana que GTK escondió.
    //
    // El Escape no hace falta: sin superficie de capa la ventana es común y el
    // teclado le llega al WebView, así que lo atiende la propia interfaz.
    let suya = webview.clone();
    webview.on_window_event(move |evento| {
        if matches!(evento, tauri::WindowEvent::Focused(false)) {
            // Igual que en la superficie de capa: perder el foco sin que la app
            // se esté ocultando a propósito es un descarte real.
            if !OCULTANDO_LA_APP.load(Ordering::SeqCst) {
                HUBO_DESCARTE.store(true, Ordering::SeqCst);
            }
            let _ = suya.hide();
        }
    });
}

/// Muestra la ventana y le avisa a la interfaz. Va en el hilo principal.
fn mostrar_aca(app: &AppHandle) {
    // Cada apertura parte de cero: ni descarte pendiente ni ocultamiento en
    // curso de la vez anterior.
    HUBO_DESCARTE.store(false, Ordering::SeqCst);
    OCULTANDO_LA_APP.store(false, Ordering::SeqCst);

    // Una apertura nueva es una interacción nueva: sube la generación. Un pegado
    // que haya quedado pendiente de la interacción anterior deja así de ser el
    // vigente, aunque la reapertura haya limpiado la marca de descarte (#108).
    let generacion = GENERACION.fetch_add(1, Ordering::SeqCst) + 1;

    VENTANA.with(|guardada| {
        if let Some(ventana) = guardada.borrow().as_ref() {
            ventana.mostrar();
        }
    });

    // La interfaz limpia la consulta anterior y enfoca el campo. Se avisa
    // siempre que se muestra y no al construir: la ventana se construye una vez
    // y se abre cientos. Va la generación de esta apertura: la interfaz la
    // recuerda para pedir el pegado atado a ella.
    let _ = app.emit(MOSTRADA, generacion);

    // Y se mira si el índice de archivos quedó viejo. Acá y no al arrancar la
    // sesión: al arrancar nadie pidió nada todavía y compite con el escritorio
    // entero; acá alguien abrió el lanzador, que es exactamente cuando importa
    // que esté al día. Lo que hace en este hilo es leer un archivo chico y
    // decidir — si hay que escanear, el escaneo va en otro hilo.
    //
    // Estamos en el hilo principal, que es el de la interfaz: nada de lo que
    // pase acá puede tardar o la ventana se abre trabada.
    if let Some(estado) = app.try_state::<crate::comandos::Estado>() {
        estado.escaneos.refrescar_si_conviene();
    }
}

fn esconder_aca() {
    // Ocultamiento por decisión propia: el focus-out que dispare esconder() es
    // consecuencia de esto, no un descarte. Se limpia en la próxima apertura.
    OCULTANDO_LA_APP.store(true, Ordering::SeqCst);
    VENTANA.with(|guardada| {
        if let Some(ventana) = guardada.borrow().as_ref() {
            ventana.esconder();
        }
    });
}

/// Si el usuario descartó la barra desde la última apertura —Escape o un clic en
/// otra ventana—. Lo consulta `pegar_en_foco` para no inyectar en la ventana
/// equivocada tras un descarte.
pub fn hubo_descarte() -> bool {
    HUBO_DESCARTE.load(Ordering::SeqCst)
}

/// La generación de la apertura vigente (ver `GENERACION`). La consulta
/// `pegar_en_foco` para no inyectar un pegado atado a una apertura anterior tras
/// una reapertura (#108).
pub fn generacion() -> u64 {
    GENERACION.load(Ordering::SeqCst)
}

fn esta_visible() -> bool {
    VENTANA.with(|guardada| {
        guardada
            .borrow()
            .as_ref()
            .map(|ventana| ventana.esta_visible())
            .unwrap_or(false)
    })
}

/// Muestra la ventana desde cualquier hilo.
pub fn mostrar(app: &AppHandle) {
    let suyo = app.clone();
    let _ = app.run_on_main_thread(move || mostrar_aca(&suyo));
}

/// La esconde desde cualquier hilo.
pub fn esconder(app: &AppHandle) {
    let _ = app.run_on_main_thread(esconder_aca);
}

/// La muestra si está escondida y la esconde si está a la vista.
pub fn alternar(app: &AppHandle) {
    let suyo = app.clone();
    let _ = app.run_on_main_thread(move || {
        if esta_visible() {
            esconder_aca();
        } else {
            mostrar_aca(&suyo);
        }
    });
}

/// Saca el WebView del armazón de Tauri y lo mete en la ventana de capa.
fn mudar_el_webview(
    armazon: &gtk::ApplicationWindow,
    capa: &gtk::Window,
) -> Result<(), Box<dyn std::error::Error>> {
    let hijo = armazon.child().ok_or("la ventana de Tauri no tiene nada")?;

    let contenedor = hijo.dynamic_cast_ref::<gtk::Container>().ok_or_else(|| {
        format!(
            "lo que hay adentro no es un contenedor: {}",
            hijo.type_().name()
        )
    })?;

    let widget = contenedor
        .children()
        .first()
        .cloned()
        .ok_or("el contenedor de Tauri no tiene el WebView")?;

    contenedor.remove(&widget);
    capa.add(&widget);

    Ok(())
}

/// Sin esto la ventana de capa se dibuja con el gris de GTK detrás del WebView,
/// y el redondeado de las esquinas queda recortado sobre un rectángulo opaco.
fn hacer_transparente(capa: &gtk::Window) {
    if let Some(pantalla) = gtk::prelude::WidgetExt::screen(capa) {
        if let Some(rgba) = pantalla.rgba_visual() {
            capa.set_visual(Some(&rgba));
        }
    }

    let css = gtk::CssProvider::new();
    if css
        .load_from_data(b"window { background-color: rgba(0, 0, 0, 0); }")
        .is_ok()
    {
        capa.style_context()
            .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    }
}
