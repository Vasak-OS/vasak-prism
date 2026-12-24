//! Las acciones secundarias de una fila: lo que se puede hacer con un resultado
//! además de su acción primaria (#75).
//!
//! La fila ya trae su `origen`, que es lo que decide qué hace Enter; las mismas
//! piezas deciden qué más se le puede hacer. Un archivo se abre con Enter, pero
//! también se puede copiar su ruta, copiar su nombre o mostrarlo en el gestor de
//! archivos; una dirección web se abre, pero también se puede copiar. Como la
//! acción primaria, esto lo resuelve el backend —una función pura que mira la
//! fila— y la ventana sólo lo pinta y lo despacha: así no quedan dos lugares que
//! tengan que estar de acuerdo sobre qué ofrece cada tipo de fila.
//!
//! El panel que las muestra lo abre Ctrl+K sobre la fila marcada. Una fila cuyo
//! origen no ofrece ninguna acción devuelve la lista vacía, y la ventana no abre
//! el panel.

use std::path::Path;

use serde::Serialize;

use crate::catalogo::aplicacion::{Origen, Resultado};

/// La operación concreta que lleva a cabo una acción secundaria.
///
/// El backend ya resolvió el dato —la ruta, el nombre, la dirección—, así que la
/// ventana sólo despacha al comando que corresponde, igual que con la acción
/// primaria. Son las dos primitivas que alcanzan para todo lo que hoy se ofrece:
/// copiar un texto al portapapeles (`copiar`) y abrir una ruta con lo que
/// corresponda (`abrir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Operacion {
    /// Copiar el dato al portapapeles.
    Copiar,
    /// Abrir el dato con lo que corresponda.
    Abrir,
}

/// Una acción secundaria de una fila, lista para pintar y despachar.
///
/// Trae todo lo que la ventana necesita y nada que tenga que resolver: el dato ya
/// viene listo para la operación, y la etiqueta es una clave de idioma porque acá
/// no se sabe en qué idioma está la sesión.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccionSecundaria {
    /// Identificador estable de la acción, para la clave de la lista en la
    /// ventana y para las pruebas. No se traduce ni se muestra.
    pub id: String,
    /// La **clave** del catálogo de idioma de la etiqueta: acá no se sabe el
    /// idioma, así que la traduce la ventana, como el subtítulo de una fila.
    pub etiqueta: String,
    /// El nombre del icono en el tema del sistema, nunca una ruta.
    pub icono: String,
    /// Qué primitiva lleva a cabo la acción.
    pub operacion: Operacion,
    /// El dato ya resuelto que recibe la operación: la ruta a copiar, la carpeta
    /// a abrir, el nombre del archivo.
    pub dato: String,
}

impl AccionSecundaria {
    fn copiar(id: &str, etiqueta: &str, icono: &str, dato: String) -> Self {
        Self {
            id: id.to_string(),
            etiqueta: etiqueta.to_string(),
            icono: icono.to_string(),
            operacion: Operacion::Copiar,
            dato,
        }
    }

    fn abrir(id: &str, etiqueta: &str, icono: &str, dato: String) -> Self {
        Self {
            id: id.to_string(),
            etiqueta: etiqueta.to_string(),
            icono: icono.to_string(),
            operacion: Operacion::Abrir,
            dato,
        }
    }
}

/// El icono del tema para copiar algo, y para abrir una carpeta.
const ICONO_COPIAR: &str = "edit-copy-symbolic";
const ICONO_CARPETA: &str = "folder-open-symbolic";

/// Las acciones secundarias que una fila ofrece, según su origen.
///
/// Pura y mirando sólo la fila: el origen decide el juego de acciones y los datos
/// que ya trae la fila —su `id`, su título— los completan. Es la hermana de
/// `servicios::busqueda::elegir` del frontend, que resuelve la acción primaria con
/// el mismo `origen`: lo que se puede hacer de más sale del mismo lugar que lo que
/// hace Enter.
pub fn secundarias(resultado: &Resultado) -> Vec<AccionSecundaria> {
    match resultado.origen {
        // Un archivo o un reciente: el `id` es la ruta y el título el nombre. Se
        // abre con Enter; además se puede copiar la ruta, copiar el nombre y
        // mostrarlo en el gestor de archivos abriendo su carpeta.
        Origen::Archivo | Origen::Reciente => {
            let ruta = resultado.id.as_str();
            let mut acciones = vec![
                AccionSecundaria::copiar(
                    "copiar-ruta",
                    "lanzador.accionCopiarRuta",
                    ICONO_COPIAR,
                    ruta.to_string(),
                ),
                AccionSecundaria::copiar(
                    "copiar-nombre",
                    "lanzador.accionCopiarNombre",
                    ICONO_COPIAR,
                    nombre_de_archivo(ruta),
                ),
            ];
            // Sólo si hay una carpeta de verdad arriba: un archivo sin barra
            // abriría el directorio actual, que no es lo que se pidió.
            if let Some(carpeta) = carpeta_contenedora(ruta) {
                acciones.push(AccionSecundaria::abrir(
                    "revelar",
                    "lanzador.accionRevelar",
                    ICONO_CARPETA,
                    carpeta,
                ));
            }
            acciones
        }
        // Una dirección web: el `id` es la URL. Se abre con Enter; además se
        // puede copiar la dirección —para pegarla en otro lado sin abrirla—.
        Origen::Web => vec![AccionSecundaria::copiar(
            "copiar-direccion",
            "lanzador.accionCopiarDireccion",
            ICONO_COPIAR,
            resultado.id.clone(),
        )],
        // Una aplicación: se lanza con Enter; se puede copiar su nombre. El `id`
        // es el archivo `.desktop`, que no sirve para copiar: lo que se copia es
        // el título, que es el nombre con el que se la ve.
        Origen::Aplicacion => vec![AccionSecundaria::copiar(
            "copiar-nombre",
            "lanzador.accionCopiarNombre",
            ICONO_COPIAR,
            resultado.titulo.clone(),
        )],
        // El resto no ofrece acciones secundarias: una cuenta, un emoji o un
        // fragmento ya se copian con Enter, así que una segunda copia sobraría; un
        // proceso, una ventana, una sección de configuración, una acción de
        // sistema o una fila de completar no tienen un «además de» que resolver
        // acá.
        Origen::Calculo
        | Origen::Comando
        | Origen::Emoji
        | Origen::Configuracion
        | Origen::Sistema
        | Origen::Ventana
        | Origen::Proceso
        | Origen::Snippet
        | Origen::Completar => Vec::new(),
    }
}

/// El nombre del archivo de una ruta: lo que `Path::file_name` ve como última
/// componente. Si la ruta no tiene ninguna —`/` a secas, o una cadena rara— se
/// devuelve tal cual: copiar algo es mejor que copiar vacío.
fn nombre_de_archivo(ruta: &str) -> String {
    Path::new(ruta)
        .file_name()
        .map(|nombre| nombre.to_string_lossy().into_owned())
        .unwrap_or_else(|| ruta.to_string())
}

/// La carpeta que contiene a la ruta, o `None` cuando no hay una de verdad.
///
/// `Path::parent` de un nombre suelto —sin ninguna barra— es la cadena vacía, que
/// como destino de `xdg-open` sería el directorio actual: en ese caso no hay nada
/// que revelar y no se ofrece la acción.
fn carpeta_contenedora(ruta: &str) -> Option<String> {
    let padre = Path::new(ruta).parent()?;
    if padre.as_os_str().is_empty() {
        return None;
    }
    Some(padre.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fila(origen: Origen, id: &str, titulo: &str) -> Resultado {
        Resultado {
            id: id.to_string(),
            accion: None,
            titulo: titulo.to_string(),
            subtitulo: None,
            subtitulo_dato: None,
            icono: None,
            puntaje: 100.0,
            origen,
        }
    }

    fn ids(acciones: &[AccionSecundaria]) -> Vec<&str> {
        acciones.iter().map(|a| a.id.as_str()).collect()
    }

    fn por_id<'a>(acciones: &'a [AccionSecundaria], id: &str) -> &'a AccionSecundaria {
        acciones
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("falta la acción {id} en {:?}", ids(acciones)))
    }

    #[test]
    fn un_archivo_ofrece_copiar_la_ruta_copiar_el_nombre_y_revelar() {
        let acciones = secundarias(&fila(
            Origen::Archivo,
            "/home/ana/docs/informe.pdf",
            "informe.pdf",
        ));
        assert_eq!(ids(&acciones), ["copiar-ruta", "copiar-nombre", "revelar"]);

        let ruta = por_id(&acciones, "copiar-ruta");
        assert_eq!(ruta.operacion, Operacion::Copiar);
        assert_eq!(ruta.dato, "/home/ana/docs/informe.pdf");
        assert_eq!(ruta.etiqueta, "lanzador.accionCopiarRuta");

        let nombre = por_id(&acciones, "copiar-nombre");
        assert_eq!(nombre.operacion, Operacion::Copiar);
        assert_eq!(nombre.dato, "informe.pdf");
        assert_eq!(nombre.etiqueta, "lanzador.accionCopiarNombre");

        let revelar = por_id(&acciones, "revelar");
        assert_eq!(revelar.operacion, Operacion::Abrir);
        assert_eq!(revelar.dato, "/home/ana/docs");
        assert_eq!(revelar.etiqueta, "lanzador.accionRevelar");
    }

    #[test]
    fn un_reciente_ofrece_lo_mismo_que_un_archivo() {
        let reciente = secundarias(&fila(Origen::Reciente, "/tmp/a/b.txt", "b.txt"));
        let archivo = secundarias(&fila(Origen::Archivo, "/tmp/a/b.txt", "b.txt"));
        assert_eq!(reciente, archivo);
        assert_eq!(ids(&reciente), ["copiar-ruta", "copiar-nombre", "revelar"]);
    }

    #[test]
    fn un_archivo_sin_barra_no_ofrece_revelar() {
        // Abrir la «carpeta» vacía abriría el directorio actual.
        let acciones = secundarias(&fila(Origen::Archivo, "notas.md", "notas.md"));
        assert_eq!(ids(&acciones), ["copiar-ruta", "copiar-nombre"]);
        assert_eq!(por_id(&acciones, "copiar-ruta").dato, "notas.md");
        assert_eq!(por_id(&acciones, "copiar-nombre").dato, "notas.md");
    }

    #[test]
    fn un_archivo_en_la_raiz_revela_la_raiz() {
        let acciones = secundarias(&fila(Origen::Archivo, "/notas.md", "notas.md"));
        assert_eq!(por_id(&acciones, "revelar").dato, "/");
    }

    #[test]
    fn una_direccion_web_ofrece_copiar_la_direccion() {
        let acciones = secundarias(&fila(
            Origen::Web,
            "https://vasak.net.ar/docs",
            "vasak.net.ar",
        ));
        assert_eq!(ids(&acciones), ["copiar-direccion"]);
        let accion = &acciones[0];
        assert_eq!(accion.operacion, Operacion::Copiar);
        assert_eq!(accion.dato, "https://vasak.net.ar/docs");
        assert_eq!(accion.etiqueta, "lanzador.accionCopiarDireccion");
    }

    #[test]
    fn una_aplicacion_copia_su_titulo_y_no_el_archivo_desktop() {
        let acciones = secundarias(&fila(
            Origen::Aplicacion,
            "org.mozilla.firefox.desktop",
            "Firefox",
        ));
        assert_eq!(ids(&acciones), ["copiar-nombre"]);
        assert_eq!(acciones[0].operacion, Operacion::Copiar);
        assert_eq!(acciones[0].dato, "Firefox");
        assert_eq!(acciones[0].etiqueta, "lanzador.accionCopiarNombre");
    }

    #[test]
    fn los_origenes_sin_acciones_secundarias_devuelven_la_lista_vacia() {
        let sin_acciones = [
            Origen::Calculo,
            Origen::Comando,
            Origen::Emoji,
            Origen::Configuracion,
            Origen::Sistema,
            Origen::Ventana,
            Origen::Proceso,
            Origen::Snippet,
            Origen::Completar,
        ];
        for origen in sin_acciones {
            let acciones = secundarias(&fila(origen, "/una/ruta/x", "x"));
            assert!(acciones.is_empty(), "{origen:?} no debería ofrecer nada");
        }
    }

    #[test]
    fn el_nombre_de_archivo_es_la_ultima_componente() {
        assert_eq!(nombre_de_archivo("/home/ana/informe.pdf"), "informe.pdf");
        assert_eq!(nombre_de_archivo("/home/ana/carpeta/"), "carpeta");
        assert_eq!(nombre_de_archivo("notas.md"), "notas.md");
    }

    #[test]
    fn el_nombre_de_archivo_sin_componente_devuelve_la_ruta_tal_cual() {
        assert_eq!(nombre_de_archivo("/"), "/");
    }

    #[test]
    fn la_carpeta_contenedora_es_el_padre() {
        assert_eq!(
            carpeta_contenedora("/home/ana/informe.pdf").as_deref(),
            Some("/home/ana")
        );
    }

    #[test]
    fn la_carpeta_contenedora_de_un_nombre_suelto_no_existe() {
        assert_eq!(carpeta_contenedora("notas.md"), None);
    }

    #[test]
    fn la_operacion_se_serializa_en_minusculas() {
        assert_eq!(
            serde_json::to_value(Operacion::Copiar).unwrap(),
            serde_json::json!("copiar")
        );
        assert_eq!(
            serde_json::to_value(Operacion::Abrir).unwrap(),
            serde_json::json!("abrir")
        );
    }

    #[test]
    fn la_accion_se_serializa_con_las_claves_que_lee_la_ventana() {
        let accion =
            AccionSecundaria::abrir("revelar", "lanzador.accionRevelar", "folder", "/a".into());
        assert_eq!(
            serde_json::to_value(&accion).unwrap(),
            serde_json::json!({
                "id": "revelar",
                "etiqueta": "lanzador.accionRevelar",
                "icono": "folder",
                "operacion": "abrir",
                "dato": "/a",
            })
        );
    }
}
