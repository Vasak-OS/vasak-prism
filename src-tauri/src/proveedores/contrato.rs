//! El trait `Proveedor` y lo que necesita para contestar.
//!
//! # Por qué ahora sí hay un trait
//!
//! El módulo `proveedores` nació sin trait a propósito (ver la cabecera de
//! `mod.rs`): cada proveedor recibe algo distinto, y pasarlo por la misma
//! puerta obligaba a darle a cada uno lo que necesita el que más necesita. El
//! comentario dejaba la condición de salida escrita: «el rasgo va a tener
//! sentido cuando entren los archivos (#7), que tardan y van a necesitar
//! contestar por partes». Los archivos ya entraron, así que esto es eso.
//!
//! # Cómo se reparte, visto como trait
//!
//! El reparto de `comandos::buscar` no cambia; sólo se nombra. Son dos fases, y
//! cada proveedor vive en una:
//!
//! - **`reclamar`** es la fase del prefijo exclusivo. Si lo escrito es de este
//!   proveedor —su prefijo—, contesta él y nadie más (`Some`); si no, deja pasar
//!   (`None`). La atienden procesos, fragmentos y los tres prefijos puros
//!   —shell, web, emoji—. El primero que reclama gana.
//! - **`aportar`** es la fase sin prefijo: cada proveedor suma sus filas a una
//!   lista que después se ordena junta. La atienden aplicaciones, archivos,
//!   ventanas, configuración, sistema y recientes. Cada uno decide adentro si lo
//!   acotado (`f `, `w `, `a `) lo deja contestar.
//!
//! La **cuenta** (calculo + moneda) no está acá: va primera, por encima hasta de
//! lo fijado, y una de sus ramas toca la red. Es una excepción documentada que
//! `comandos::buscar` arma a mano, no una fila más de la lista.
//!
//! La **ejecución** tampoco: hoy la despacha la ventana por el `origen` de la
//! fila (`src/servicios/busqueda.ts`), con un comando de Tauri por forma. Darle
//! un `ejecutar` al trait sería colapsar esos comandos y reescribir ese despacho
//! —superficie IPC y ventana—, que es justo el comportamiento visible que este
//! refactor no toca. Queda como el paso siguiente, con su propio issue.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::catalogo::aplicacion::Resultado;
use crate::catalogo::Catalogo;

use super::prefijos::Prefijos;
use super::{
    archivos, configuracion, moneda, procesos, recientes, sistema, snippets, ventanas, web, Acotado,
};

/// Lo que un proveedor recibe para contestar una consulta.
///
/// Son referencias prestadas del `Estado` del backend: cada proveedor toma lo
/// suyo y nadie paga por lo que no usa. No lleva lo acotado ni los pesos del uso
/// —esos van por parámetro de `aportar`— porque se calculan recién en la fase
/// combinada: una consulta con prefijo contesta sin tocar el registro de uso, y
/// meterlos acá obligaría a leerlo en cada tecla.
pub struct Contexto<'a> {
    /// Los prefijos activos del lanzador (#85).
    pub prefijos: &'a Prefijos,
    /// Los buscadores web del usuario (#81).
    pub buscadores: &'a web::Buscadores,
    /// Los fragmentos de texto del usuario.
    pub snippets: &'a snippets::Snippets,
    /// El catálogo de aplicaciones, con sus pesos de uso.
    pub catalogo: &'a Catalogo,
    /// Las secciones de la configuración, leídas al arrancar.
    pub secciones: &'a [configuracion::Seccion],
    /// El idioma de la sesión, para elegir el nombre de cada sección y acción.
    pub idioma: &'a str,
    /// El índice de archivos del gestor, abierto de sólo lectura.
    pub archivos: &'a Mutex<Option<Arc<archivos::Indice>>>,
    /// Las ventanas abiertas, preguntadas al escritorio cada tanto.
    pub ventanas: &'a Mutex<ventanas::Cache>,
    /// Los procesos del sistema, recorridos de `/proc` cada tanto.
    pub procesos: &'a Mutex<procesos::Cache>,
    /// Los archivos abiertos hace poco.
    pub recientes: &'a Mutex<recientes::Cache>,
    /// Las cotizaciones, si alguna vez se trajeron.
    pub monedas: &'a Arc<Mutex<moneda::Monedas>>,
    /// Cómo leer el portapapeles para `{portapapeles}` de un fragmento. Es un
    /// puntero a la función de `comandos` —que arma el `wl-paste`— y no un
    /// closure con estado: así el que lee el portapapeles sigue siendo del lado
    /// de los comandos y el proveedor sólo lo llama si algún fragmento lo pide.
    pub leer_portapapeles: fn() -> String,
}

/// Lo que cada proveedor del lanzador sabe hacer.
///
/// Las dos fases tienen un valor por omisión: un proveedor de prefijo sólo
/// implementa `reclamar`, uno de lista sólo `aportar`, y ninguno escribe el que
/// no le toca.
pub trait Proveedor {
    /// El nombre estable del proveedor. No se muestra: es para el registro y
    /// para que las pruebas puedan nombrar a cada uno sin atarse a su orden.
    fn nombre(&self) -> &'static str;

    /// La fase del prefijo exclusivo. `Some(filas)` cuando lo escrito es de este
    /// proveedor; `None` cuando no es suyo y la consulta sigue su camino.
    fn reclamar(&self, _ctx: &Contexto, _consulta: &str, _limite: usize) -> Option<Vec<Resultado>> {
        None
    }

    /// La fase sin prefijo: las filas que este proveedor suma a la lista
    /// combinada. `acotado` es a cuál de los tres se restringió lo escrito —`None`
    /// si a ninguno— y `pesos` son los del uso, para ordenar las aplicaciones.
    fn aportar(
        &self,
        _ctx: &Contexto,
        _consulta: &str,
        _acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        _limite: usize,
    ) -> Vec<Resultado> {
        Vec::new()
    }
}

/// Si lo acotado deja contestar a un proveedor: sin acotar contestan todos, y
/// acotando sólo el que coincide. Es la regla de `comandos::buscar`, nombrada.
fn toca(acotado: Option<Acotado>, cual: Acotado) -> bool {
    acotado.is_none_or(|suyo| suyo == cual)
}

/// Los proveedores de prefijo, en el orden en que reclaman. El primero que
/// contesta gana, así que el orden es el de `comandos::buscar`: procesos y
/// fragmentos —que necesitan el estado— antes que los tres prefijos puros.
pub fn con_prefijo() -> [&'static dyn Proveedor; 3] {
    [&Procesos, &Snippets, &PrefijosPuros]
}

/// Los proveedores de la lista combinada, en el orden en que aportan. El orden
/// importa para el desempate estable por título, así que es el mismo en el que
/// `comandos::buscar` los agregaba: aplicaciones, archivos, ventanas,
/// configuración, sistema y recientes.
pub fn combinados() -> [&'static dyn Proveedor; 6] {
    [
        &Aplicaciones,
        &Archivos,
        &Ventanas,
        &Configuracion,
        &Sistema,
        &Recientes,
    ]
}

/// Los procesos del sistema, por su prefijo. Lee `/proc` a través de la caché
/// del estado, por eso necesita el contexto y no está en `por_prefijo`.
struct Procesos;
impl Proveedor for Procesos {
    fn nombre(&self) -> &'static str {
        "procesos"
    }

    fn reclamar(&self, ctx: &Contexto, consulta: &str, limite: usize) -> Option<Vec<Resultado>> {
        let resto = procesos::desprefijar(ctx.prefijos, consulta)?;
        let mut cache = ctx.procesos.lock().unwrap_or_else(|e| e.into_inner());
        Some(procesos::responder(resto, &mut cache, limite))
    }
}

/// Los fragmentos de texto, por su prefijo. Necesita la lista del estado, el
/// reloj y —sólo si algún fragmento lo usa— el portapapeles.
struct Snippets;
impl Proveedor for Snippets {
    fn nombre(&self) -> &'static str {
        "snippets"
    }

    fn reclamar(&self, ctx: &Contexto, consulta: &str, limite: usize) -> Option<Vec<Resultado>> {
        let resto = snippets::desprefijar(ctx.prefijos, consulta)?;
        // El portapapeles sólo se lee si algún fragmento lo usa: así no se
        // spawnea `wl-paste` en cada tecla de quien no tiene ningún
        // `{portapapeles}`.
        let portapapeles = if ctx
            .snippets
            .lista()
            .iter()
            .any(|s| snippets::usa_portapapeles(&s.plantilla))
        {
            (ctx.leer_portapapeles)()
        } else {
            String::new()
        };
        Some(snippets::responder(
            resto,
            ctx.snippets,
            chrono::Local::now(),
            &portapapeles,
            limite,
        ))
    }
}

/// Los tres prefijos puros —shell, web, emoji—, que no tocan el estado. Delegan
/// en `por_prefijo`, que es la función pura con la gramática de prefijos y sus
/// pruebas; acá sólo se la nombra como un proveedor más.
struct PrefijosPuros;
impl Proveedor for PrefijosPuros {
    fn nombre(&self) -> &'static str {
        "prefijos-puros"
    }

    fn reclamar(&self, ctx: &Contexto, consulta: &str, limite: usize) -> Option<Vec<Resultado>> {
        super::por_prefijo(ctx.prefijos, ctx.buscadores, consulta, limite)
    }
}

/// Las aplicaciones del catálogo, ordenadas por texto y uso.
struct Aplicaciones;
impl Proveedor for Aplicaciones {
    fn nombre(&self) -> &'static str {
        "aplicaciones"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if toca(acotado, Acotado::Aplicaciones) {
            ctx.catalogo.buscar_con_uso(consulta, limite, pesos)
        } else {
            Vec::new()
        }
    }
}

/// Los archivos del índice del gestor.
struct Archivos;
impl Proveedor for Archivos {
    fn nombre(&self) -> &'static str {
        "archivos"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if !toca(acotado, Acotado::Archivos) {
            return Vec::new();
        }

        // El candado se toma para sacar el handle y se suelta enseguida: buscar
        // se hace afuera.
        let indice = {
            let mut guardado = ctx.archivos.lock().unwrap_or_else(|e| e.into_inner());
            if guardado.is_none() {
                *guardado = archivos::Indice::del_lugar_de_siempre().map(Arc::new);
            }
            guardado.clone()
        };

        match indice {
            Some(indice) => indice.buscar(consulta, limite),
            None => Vec::new(),
        }
    }
}

/// Las ventanas abiertas, para traerlas al frente.
struct Ventanas;
impl Proveedor for Ventanas {
    fn nombre(&self) -> &'static str {
        "ventanas"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if !toca(acotado, Acotado::Ventanas) {
            return Vec::new();
        }
        let mut cache = ctx.ventanas.lock().unwrap_or_else(|e| e.into_inner());
        ventanas::buscar(cache.lista(), consulta, limite)
    }
}

/// Las secciones de la configuración. Sólo sin acotar: quien escribió `f ` pidió
/// archivos.
struct Configuracion;
impl Proveedor for Configuracion {
    fn nombre(&self) -> &'static str {
        "configuracion"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if acotado.is_some() {
            return Vec::new();
        }
        configuracion::buscar(ctx.secciones, consulta, ctx.idioma, limite)
    }
}

/// Las acciones de sistema curadas —energía y sesión—, que aparecen por su
/// nombre como una aplicación. Sólo sin acotar.
struct Sistema;
impl Proveedor for Sistema {
    fn nombre(&self) -> &'static str {
        "sistema"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if acotado.is_some() {
            return Vec::new();
        }
        sistema::buscar(ctx.idioma, consulta, limite)
    }
}

/// Los archivos abiertos hace poco. Son archivos: acotando a archivos siguen
/// valiendo, y acotando a otra cosa no.
struct Recientes;
impl Proveedor for Recientes {
    fn nombre(&self) -> &'static str {
        "recientes"
    }

    fn aportar(
        &self,
        ctx: &Contexto,
        consulta: &str,
        acotado: Option<Acotado>,
        _pesos: &HashMap<String, f64>,
        limite: usize,
    ) -> Vec<Resultado> {
        if !toca(acotado, Acotado::Archivos) {
            return Vec::new();
        }
        let mut cache = ctx.recientes.lock().unwrap_or_else(|e| e.into_inner());
        recientes::buscar(cache.lista(), consulta, limite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogo::aplicacion::Aplicacion;
    use serde_json::json;

    /// Un portapapeles de mentira, que siempre tiene lo mismo.
    fn portapapeles_falso() -> String {
        "PEGADO".to_string()
    }

    /// Un portapapeles que no se tiene que leer: si alguien lo llama, la prueba
    /// falla. Sirve para fijar que no se lee sin un fragmento que lo pida.
    fn portapapeles_prohibido() -> String {
        panic!("el portapapeles no se tenía que leer");
    }

    /// Cuanto el `Contexto` presta, armado con cachés vacías y sin tocar
    /// el sistema. `Archivos`, `Ventanas` y `Recientes` miran su fuente real
    /// sólo cuando una prueba les pide contestar sin acotar.
    struct Mundo {
        prefijos: Prefijos,
        buscadores: web::Buscadores,
        snippets: snippets::Snippets,
        catalogo: Catalogo,
        secciones: Vec<configuracion::Seccion>,
        archivos: Mutex<Option<Arc<archivos::Indice>>>,
        ventanas: Mutex<ventanas::Cache>,
        procesos: Mutex<procesos::Cache>,
        recientes: Mutex<recientes::Cache>,
        monedas: Arc<Mutex<moneda::Monedas>>,
        leer_portapapeles: fn() -> String,
    }

    impl Mundo {
        fn nuevo() -> Self {
            Self {
                prefijos: Prefijos::por_defecto(),
                buscadores: web::Buscadores::por_defecto(),
                snippets: snippets::Snippets::default(),
                catalogo: Catalogo::nuevo("es".to_string(), Vec::new(), None),
                secciones: Vec::new(),
                archivos: Mutex::new(None),
                ventanas: Mutex::new(ventanas::Cache::nueva()),
                procesos: Mutex::new(procesos::Cache::nueva()),
                recientes: Mutex::new(recientes::Cache::nueva()),
                monedas: Arc::new(Mutex::new(moneda::Monedas::nuevas(None))),
                leer_portapapeles: portapapeles_prohibido,
            }
        }

        fn contexto(&self) -> Contexto<'_> {
            Contexto {
                prefijos: &self.prefijos,
                buscadores: &self.buscadores,
                snippets: &self.snippets,
                catalogo: &self.catalogo,
                secciones: &self.secciones,
                idioma: "es",
                archivos: &self.archivos,
                ventanas: &self.ventanas,
                procesos: &self.procesos,
                recientes: &self.recientes,
                monedas: &self.monedas,
                leer_portapapeles: self.leer_portapapeles,
            }
        }
    }

    fn nombres(registro: &[&dyn Proveedor]) -> Vec<&'static str> {
        registro.iter().map(|p| p.nombre()).collect()
    }

    fn ids(filas: &[Resultado]) -> Vec<String> {
        filas.iter().map(|f| f.id.clone()).collect()
    }

    const SIN_PESOS: fn() -> HashMap<String, f64> = HashMap::new;

    #[test]
    fn los_proveedores_con_prefijo_reclaman_en_el_orden_de_siempre() {
        assert_eq!(
            nombres(&con_prefijo()),
            ["procesos", "snippets", "prefijos-puros"]
        );
    }

    #[test]
    fn los_proveedores_combinados_aportan_en_el_orden_de_siempre() {
        assert_eq!(
            nombres(&combinados()),
            [
                "aplicaciones",
                "archivos",
                "ventanas",
                "configuracion",
                "sistema",
                "recientes"
            ]
        );
    }

    #[test]
    fn cada_proveedor_tiene_un_nombre_propio_y_no_vacio() {
        let mut todos = nombres(&con_prefijo());
        todos.extend(nombres(&combinados()));

        assert!(todos.iter().all(|n| !n.is_empty()));
        let mut unicos = todos.clone();
        unicos.sort_unstable();
        unicos.dedup();
        assert_eq!(unicos.len(), todos.len(), "nombres repetidos: {todos:?}");
    }

    #[test]
    fn sin_acotar_tocan_todos() {
        for cual in [Acotado::Aplicaciones, Acotado::Archivos, Acotado::Ventanas] {
            assert!(toca(None, cual));
        }
    }

    #[test]
    fn acotando_toca_solo_al_que_coincide() {
        assert!(toca(Some(Acotado::Archivos), Acotado::Archivos));
        assert!(!toca(Some(Acotado::Archivos), Acotado::Ventanas));
        assert!(!toca(Some(Acotado::Ventanas), Acotado::Aplicaciones));
        assert!(toca(Some(Acotado::Aplicaciones), Acotado::Aplicaciones));
    }

    #[test]
    fn los_proveedores_de_lista_no_reclaman_nunca() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();
        for p in combinados() {
            assert!(p.reclamar(&ctx, ">ls", 5).is_none(), "{}", p.nombre());
        }
    }

    #[test]
    fn los_proveedores_de_prefijo_no_aportan_a_la_lista() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();
        for p in con_prefijo() {
            assert!(
                p.aportar(&ctx, "firefox", None, &SIN_PESOS(), 5).is_empty(),
                "{}",
                p.nombre()
            );
        }
    }

    #[test]
    fn los_prefijos_puros_reclaman_lo_mismo_que_por_prefijo() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();
        let puros = PrefijosPuros;

        for consulta in [">ls -la", "?rust traits", ":sonrisa", "  >echo", ">"] {
            let esperado =
                super::super::por_prefijo(&mundo.prefijos, &mundo.buscadores, consulta, 7);
            assert!(esperado.is_some(), "{consulta}");
            assert_eq!(puros.reclamar(&ctx, consulta, 7), esperado, "{consulta}");
        }
    }

    #[test]
    fn los_prefijos_puros_dejan_pasar_una_consulta_comun() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();
        assert!(PrefijosPuros.reclamar(&ctx, "firefox", 5).is_none());
        assert!(PrefijosPuros.reclamar(&ctx, "", 5).is_none());
    }

    #[test]
    fn procesos_reclama_solo_con_su_prefijo() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();

        assert!(Procesos.reclamar(&ctx, "firefox", 5).is_none());
        assert!(Procesos.reclamar(&ctx, ">ls", 5).is_none());
        // Con el prefijo contesta aunque no haya nada que mostrar; un PID
        // inexistente (el máximo de Linux es 2^22) no coincide con ninguno.
        let filas = Procesos
            .reclamar(&ctx, "!99999999", 5)
            .expect("el prefijo de procesos se reclama");
        assert!(filas.len() <= 5);
    }

    #[test]
    fn procesos_respeta_el_prefijo_configurado() {
        let mut mundo = Mundo::nuevo();
        mundo.prefijos.procesos = '#';
        let ctx = mundo.contexto();

        assert!(Procesos.reclamar(&ctx, "!x", 5).is_none());
        assert!(Procesos.reclamar(&ctx, "#99999999", 5).is_some());
    }

    #[test]
    fn snippets_reclama_solo_con_su_prefijo_y_muestra_los_fragmentos() {
        let mut mundo = Mundo::nuevo();
        mundo.snippets = snippets::Snippets::desde_vasak_conf(&json!({
            "launcher": { "snippets": { "dir": "Calle Falsa 123" } }
        }));
        let ctx = mundo.contexto();

        assert!(Snippets.reclamar(&ctx, "dir", 5).is_none());

        let filas = Snippets.reclamar(&ctx, ";", 5).expect("reclama el prefijo");
        assert_eq!(ids(&filas), ["Calle Falsa 123"]);

        // Lo mismo que si se llamara directo a la función de fragmentos.
        let directo = snippets::responder("dir", &mundo.snippets, chrono::Local::now(), "", 5);
        let delegado = Snippets.reclamar(&ctx, ";dir", 5).unwrap();
        assert_eq!(ids(&delegado), ids(&directo));
    }

    #[test]
    fn snippets_no_lee_el_portapapeles_si_ningun_fragmento_lo_pide() {
        // `leer_portapapeles` es el que entra en pánico: si se lo llamara, la
        // prueba fallaría.
        let mut mundo = Mundo::nuevo();
        mundo.snippets = snippets::Snippets::desde_vasak_conf(&json!({
            "launcher": { "snippets": { "dir": "Calle Falsa 123" } }
        }));
        let ctx = mundo.contexto();

        assert!(Snippets.reclamar(&ctx, ";dir", 5).is_some());
        // Y sin ningún fragmento, tampoco.
        let vacio = Mundo::nuevo();
        assert_eq!(
            Snippets.reclamar(&vacio.contexto(), ";", 5),
            Some(Vec::new())
        );
    }

    #[test]
    fn snippets_lee_el_portapapeles_si_un_fragmento_lo_pide() {
        let mut mundo = Mundo::nuevo();
        mundo.leer_portapapeles = portapapeles_falso;
        mundo.snippets = snippets::Snippets::desde_vasak_conf(&json!({
            "launcher": { "snippets": { "pega": "antes {portapapeles} despues" } }
        }));
        let ctx = mundo.contexto();

        let filas = Snippets.reclamar(&ctx, ";pega", 5).unwrap();
        assert_eq!(ids(&filas), ["antes PEGADO despues"]);
    }

    #[test]
    fn archivos_acotado_a_otra_cosa_no_contesta_ni_abre_el_indice() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();

        for acotado in [Some(Acotado::Ventanas), Some(Acotado::Aplicaciones)] {
            assert!(Archivos
                .aportar(&ctx, "notas", acotado, &SIN_PESOS(), 5)
                .is_empty());
        }
        // Acotado a otra cosa no se abre el índice: el candado sigue vacío.
        assert!(mundo.archivos.lock().unwrap().is_none());
    }

    #[test]
    fn archivos_sin_acotar_o_acotado_a_archivos_contesta_dentro_del_limite() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();

        for acotado in [None, Some(Acotado::Archivos)] {
            let filas = Archivos.aportar(&ctx, "zzqxjk-no-existe", acotado, &SIN_PESOS(), 3);
            assert!(filas.len() <= 3);
        }
    }

    #[test]
    fn ventanas_y_recientes_solo_contestan_si_les_toca() {
        let mundo = Mundo::nuevo();
        let ctx = mundo.contexto();

        assert!(Ventanas
            .aportar(&ctx, "term", Some(Acotado::Archivos), &SIN_PESOS(), 5)
            .is_empty());
        assert!(Ventanas
            .aportar(&ctx, "term", Some(Acotado::Aplicaciones), &SIN_PESOS(), 5)
            .is_empty());
        assert!(Recientes
            .aportar(&ctx, "a", Some(Acotado::Ventanas), &SIN_PESOS(), 5)
            .is_empty());
        assert!(Recientes
            .aportar(&ctx, "a", Some(Acotado::Aplicaciones), &SIN_PESOS(), 5)
            .is_empty());
    }

    fn una_ventana() -> ventanas::Ventana {
        ventanas::Ventana {
            id: "12".to_string(),
            title: "Firefox — Wikipedia".to_string(),
            icon: "firefox".to_string(),
            is_minimized: false,
        }
    }

    fn un_reciente() -> recientes::Reciente {
        recientes::Reciente {
            ruta: "/home/pato/informe-final.odt".to_string(),
            nombre: "informe-final.odt".to_string(),
        }
    }

    #[test]
    fn ventanas_delega_en_su_buscador_cuando_le_toca() {
        let mut mundo = Mundo::nuevo();
        mundo.ventanas = Mutex::new(ventanas::Cache::con_para_pruebas(vec![una_ventana()]));
        let ctx = mundo.contexto();

        let esperado = ventanas::buscar(&[una_ventana()], "firefox", 5);
        assert!(!esperado.is_empty(), "la ventana de prueba se encuentra");

        // Acotado a ventanas y sin acotar: las dos le tocan.
        for acotado in [Some(Acotado::Ventanas), None] {
            assert_eq!(
                Ventanas.aportar(&ctx, "firefox", acotado, &SIN_PESOS(), 5),
                esperado
            );
        }
        // Acotado a otra cosa calla aunque la ventana coincida.
        for acotado in [Some(Acotado::Archivos), Some(Acotado::Aplicaciones)] {
            assert!(Ventanas
                .aportar(&ctx, "firefox", acotado, &SIN_PESOS(), 5)
                .is_empty());
        }
    }

    #[test]
    fn recientes_delega_en_su_buscador_cuando_le_toca() {
        let mut mundo = Mundo::nuevo();
        mundo.recientes = Mutex::new(recientes::Cache::con_para_pruebas(vec![un_reciente()]));
        let ctx = mundo.contexto();

        let esperado = recientes::buscar(&[un_reciente()], "informe", 5);
        assert!(!esperado.is_empty(), "el reciente de prueba se encuentra");

        for acotado in [Some(Acotado::Archivos), None] {
            assert_eq!(
                Recientes.aportar(&ctx, "informe", acotado, &SIN_PESOS(), 5),
                esperado
            );
        }
        for acotado in [Some(Acotado::Ventanas), Some(Acotado::Aplicaciones)] {
            assert!(Recientes
                .aportar(&ctx, "informe", acotado, &SIN_PESOS(), 5)
                .is_empty());
        }
    }

    #[test]
    fn configuracion_y_sistema_solo_contestan_sin_acotar() {
        let mut mundo = Mundo::nuevo();
        mundo.secciones = serde_json::from_value(json!([{
            "id": "network-wifi",
            "icono": "network-wireless",
            "nombres": { "es": "Wi-Fi", "en": "Wi-Fi" }
        }]))
        .expect("la sección de prueba parsea");
        let ctx = mundo.contexto();

        let esperado_conf = configuracion::buscar(&mundo.secciones, "wifi", "es", 5);
        assert!(
            !esperado_conf.is_empty(),
            "la sección de prueba se encuentra"
        );
        assert_eq!(
            Configuracion.aportar(&ctx, "wifi", None, &SIN_PESOS(), 5),
            esperado_conf
        );

        let esperado_sis = sistema::buscar("es", "apagar", 5);
        assert!(
            !esperado_sis.is_empty(),
            "la acción de sistema se encuentra"
        );
        assert_eq!(
            Sistema.aportar(&ctx, "apagar", None, &SIN_PESOS(), 5),
            esperado_sis
        );

        for acotado in [Acotado::Aplicaciones, Acotado::Archivos, Acotado::Ventanas] {
            assert!(Configuracion
                .aportar(&ctx, "wifi", Some(acotado), &SIN_PESOS(), 5)
                .is_empty());
            assert!(Sistema
                .aportar(&ctx, "apagar", Some(acotado), &SIN_PESOS(), 5)
                .is_empty());
        }
    }

    #[test]
    fn aplicaciones_delega_en_el_catalogo_solo_si_le_toca() {
        let mut mundo = Mundo::nuevo();
        mundo.catalogo = Catalogo::con_aplicaciones_para_pruebas(vec![Aplicacion {
            id: "firefox.desktop".to_string(),
            nombre: "Firefox".to_string(),
            generico: None,
            comentario: None,
            palabras: Vec::new(),
            icono: None,
            exec: "firefox".to_string(),
            terminal: false,
            acciones: Vec::new(),
            ruta: "/usr/share/applications/firefox.desktop".to_string(),
            mtime: 0,
        }]);
        let ctx = mundo.contexto();
        let pesos = SIN_PESOS();

        let esperado = mundo.catalogo.buscar_con_uso("firefox", 5, &pesos);
        assert!(!esperado.is_empty(), "la aplicación de prueba se encuentra");

        for acotado in [None, Some(Acotado::Aplicaciones)] {
            assert_eq!(
                Aplicaciones.aportar(&ctx, "firefox", acotado, &pesos, 5),
                esperado
            );
        }
        for acotado in [Some(Acotado::Archivos), Some(Acotado::Ventanas)] {
            assert!(Aplicaciones
                .aportar(&ctx, "firefox", acotado, &pesos, 5)
                .is_empty());
        }
    }

    #[test]
    fn aplicaciones_reenvia_los_pesos_de_uso_al_catalogo() {
        fn editor(nombre: &str) -> Aplicacion {
            Aplicacion {
                id: format!("{nombre}.desktop"),
                nombre: nombre.to_string(),
                generico: None,
                comentario: None,
                palabras: Vec::new(),
                icono: None,
                exec: "editor".to_string(),
                terminal: false,
                acciones: Vec::new(),
                ruta: format!("/usr/share/applications/{nombre}.desktop"),
                mtime: 0,
            }
        }

        let mut mundo = Mundo::nuevo();
        mundo.catalogo = Catalogo::con_aplicaciones_para_pruebas(vec![
            editor("Editor Alfa"),
            editor("Editor Zeta"),
        ]);
        let ctx = mundo.contexto();

        // Sin uso empatan en puntaje y desempata el título: Alfa primero.
        let sin_uso = mundo.catalogo.buscar_con_uso("editor", 5, &SIN_PESOS());
        assert_eq!(sin_uso.len(), 2);
        assert_eq!(sin_uso[0].id, "Editor Alfa.desktop");

        // Con la segunda muy usada, el orden se invierte.
        let mut pesos = HashMap::new();
        pesos.insert("Editor Zeta.desktop".to_string(), 1.0);
        let esperado = mundo.catalogo.buscar_con_uso("editor", 5, &pesos);
        assert_eq!(esperado[0].id, "Editor Zeta.desktop");

        for acotado in [None, Some(Acotado::Aplicaciones)] {
            assert_eq!(
                Aplicaciones.aportar(&ctx, "editor", acotado, &pesos, 5),
                esperado
            );
        }
        for acotado in [Some(Acotado::Archivos), Some(Acotado::Ventanas)] {
            assert!(Aplicaciones
                .aportar(&ctx, "editor", acotado, &pesos, 5)
                .is_empty());
        }
    }
}
