//! Los prefijos del lanzador, configurables, con la regla de choque acá.
//!
//! Antes de #85 los prefijos estaban clavados en `mod.rs`: `>` `?` `:` para
//! shell, web y emoji, y `a ` `f ` `w ` para acotar a aplicaciones, archivos y
//! ventanas. Ahora los elige quien usa el sistema desde `vasak.conf`, y lo que
//! no se puede delegar —que **no choquen**— se decide de este lado, no en la
//! interfaz.
//!
//! # Por qué la regla vive en Rust y no en la ventana de Ajustes
//!
//! Dos prefijos que colisionan dejan uno inalcanzable: si `shell` y `web`
//! fueran los dos `>`, escribir `> algo` contestaría siempre el primero y el
//! otro no se dispararía nunca. La ventana que los edita podría comprobarlo,
//! pero entonces la regla viviría en dos lados —la ventana y el lanzador— y el
//! archivo se puede editar a mano, saltándose la ventana. Con la regla acá hay
//! un solo lugar donde un par que choca no pasa, lo edite quien lo edite.
//!
//! # Qué pasa con una configuración que choca
//!
//! Se descarta **entera** y el lanzador vuelve a los prefijos de fábrica. No se
//! aplica a medias —ni el prefijo bueno de un par que choca— porque medio
//! juego de prefijos es más difícil de entender que ninguno: quien ve que su
//! cambio no tuvo efecto corrige el archivo; quien ve la mitad aplicada no sabe
//! qué quedó. El descarte se registra en el diario para que no sea mudo.

use super::Acotado;

/// Los ocho prefijos del lanzador.
///
/// Cinco toman la consulta entera (`shell`, `web`, `emoji`, `procesos`,
/// `snippets`) y tres acotan con una letra y un espacio (`apps`, `archivos`,
/// `ventanas`). Es `Copy`: ocho `char` no pesan, y el estado del lanzador lo
/// lleva por valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefijos {
    /// Toma la consulta entera y la manda a la shell. De fábrica, `>`.
    pub shell: char,
    /// A la búsqueda web. De fábrica, `?`.
    pub web: char,
    /// A los emojis. De fábrica, `:`.
    pub emoji: char,
    /// Acota a las aplicaciones (letra y espacio). De fábrica, `a`.
    pub apps: char,
    /// Acota a los archivos. De fábrica, `f`.
    pub archivos: char,
    /// Acota a las ventanas. De fábrica, `w`.
    pub ventanas: char,
    /// Toma la consulta entera y busca procesos y puertos para cerrarlos. De
    /// fábrica, `!`: un símbolo, no una letra —una letra de un carácter
    /// atraparía el principio de cualquier palabra que empiece con ella—, y
    /// libre entre los que ya se usan (`>`, `?`, `:`, `=`). Como la shell, cierra
    /// algo al elegirlo, así que va detrás de un prefijo explícito.
    pub procesos: char,
    /// Toma la consulta entera y busca entre los fragmentos de texto del usuario
    /// para copiar el que elija, ya expandido. De fábrica, `;`: un símbolo —no
    /// una letra, por lo mismo que `procesos`— y libre entre los que ya se usan.
    /// Al elegir no abre nada: copia al portapapeles, como el emoji.
    pub snippets: char,
}

/// Los prefijos activos tal como los recibe la interfaz (#90).
///
/// Un DTO aparte de `Prefijos` por dos razones: lleva las claves de
/// `vasak.conf` en inglés —no los nombres internos (`archivos`, `ventanas`,
/// `procesos`)— y serializa cada `char` como la cadena de un carácter que la
/// interfaz espera. No es fuente de nada: se arma desde `Prefijos`, que es la
/// única fuente de verdad (ver `para_interfaz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct PrefijosUi {
    pub shell: char,
    pub web: char,
    pub emoji: char,
    pub apps: char,
    pub files: char,
    pub windows: char,
    pub kill: char,
    pub snippets: char,
}

impl Default for Prefijos {
    fn default() -> Self {
        Self::por_defecto()
    }
}

impl Prefijos {
    /// Los de fábrica: los mismos que estaban clavados antes de #85, para que
    /// una instalación sin la clave se porte exactamente como siempre.
    pub const fn por_defecto() -> Self {
        Self {
            shell: '>',
            web: '?',
            emoji: ':',
            apps: 'a',
            archivos: 'f',
            ventanas: 'w',
            procesos: '!',
            snippets: ';',
        }
    }

    /// Las tres letras que acotan, con lo que acotan.
    ///
    /// Reemplaza a la antigua tabla `ACOTAN`: se arma desde la configuración y
    /// la recorre `repartir`, así una letra cambiada aparece sola donde hace
    /// falta.
    pub fn acotan(&self) -> [(char, Acotado); 3] {
        [
            (self.apps, Acotado::Aplicaciones),
            (self.archivos, Acotado::Archivos),
            (self.ventanas, Acotado::Ventanas),
        ]
    }

    /// Los que toman la consulta entera. Los tres primeros los prueba
    /// `por_prefijo` en este orden; los de procesos y fragmentos los atiende
    /// `comandos::buscar` aparte —leen el estado—, pero están acá para que la
    /// ayuda los nombre y la regla de choque los cuente.
    pub fn de_un_caracter(&self) -> [char; 5] {
        [
            self.shell,
            self.web,
            self.emoji,
            self.procesos,
            self.snippets,
        ]
    }

    /// Los prefijos activos para la interfaz (#90).
    ///
    /// La ventana los necesita por dos motivos: nombrar en la ayuda los que de
    /// verdad están puestos —no los de fábrica, que quien remapea ya no usa— y
    /// conservar el prefijo de ruteo al completar un bang del buscador web. Las
    /// claves del DTO son las de `vasak.conf` (en inglés), las mismas con que la
    /// configuración nombra cada prefijo, para que el front hable el mismo
    /// vocabulario que el archivo.
    pub fn para_interfaz(&self) -> PrefijosUi {
        PrefijosUi {
            shell: self.shell,
            web: self.web,
            emoji: self.emoji,
            apps: self.apps,
            files: self.archivos,
            windows: self.ventanas,
            kill: self.procesos,
            snippets: self.snippets,
        }
    }

    /// Los ocho con su clave, para la regla de choque y los mensajes de error.
    ///
    /// Las claves son las de `vasak.conf` (en inglés): así el mensaje nombra la
    /// clave que hay que corregir y no un sinónimo interno.
    fn con_clave(&self) -> [(&'static str, char); 8] {
        [
            ("shell", self.shell),
            ("web", self.web),
            ("emoji", self.emoji),
            ("apps", self.apps),
            ("files", self.archivos),
            ("windows", self.ventanas),
            ("kill", self.procesos),
            ("snippets", self.snippets),
        ]
    }

    /// La regla de choque: ningún par de prefijos puede colisionar.
    ///
    /// Dos prefijos colisionan cuando, sin distinguir mayúsculas de minúsculas
    /// ASCII, uno es prefijo del otro. Con prefijos de un carácter —los únicos
    /// que hoy se aceptan— eso se reduce a ser iguales, pero se escribe como la
    /// regla general: es la que pide el issue («dos prefijos iguales o uno
    /// prefijo de otro») y la que seguiría valiendo si algún día un prefijo
    /// fuera de más de un carácter.
    ///
    /// No distingue mayúsculas porque el reparto tampoco: `f ` y `F ` acotan
    /// los dos a archivos, así que `archivos = f` y `apps = F` dejarían una de
    /// las dos letras sin forma de dispararse.
    pub fn validar(&self) -> Result<(), Choque> {
        let todos = self.con_clave();
        for (i, &(clave_a, a)) in todos.iter().enumerate() {
            for &(clave_b, b) in &todos[i + 1..] {
                if chocan(a, b) {
                    return Err(Choque::Colision {
                        uno: clave_a,
                        otro: clave_b,
                        caracter: a,
                    });
                }
            }
            // Y contra los prefijos fijos que no se delegan: hoy el `=` de la
            // calculadora. `por_prefijo` prueba estos prefijos antes que la
            // cuenta, así que `shell = "="` dejaría `=2+2` sin dar «4».
            for &reservado in &RESERVADOS {
                if chocan(a, reservado) {
                    return Err(Choque::Reservado {
                        clave: clave_a,
                        caracter: reservado,
                    });
                }
            }
        }
        Ok(())
    }

    /// Arma los prefijos desde el documento de `vasak.conf` ya parseado.
    ///
    /// Lee la sección `launcher.prefixes`. Si la sección falta, devuelve los de
    /// fábrica **sin error**: no tenerla es lo normal, no una configuración mal
    /// hecha. Cada clave presente pisa su valor de fábrica; una clave ausente
    /// se queda con el de fábrica, así cambiar un prefijo no obliga a repetir
    /// los otros cinco. Un valor que no es un único carácter imprimible, o un
    /// par que choca, es un error y lo que llama cae a `por_defecto`.
    pub fn desde_vasak_conf(conf: &serde_json::Value) -> Result<Self, Choque> {
        let mut prefijos = Self::por_defecto();

        let Some(prefixes) = conf.get("launcher").and_then(|l| l.get("prefixes")) else {
            return Ok(prefijos);
        };

        // Presente pero no un objeto —una cadena, un número, `null`, una lista—
        // es una configuración mal hecha: sin esta guarda cada clave buscada
        // daría `None` y se devolverían los de fábrica en silencio, justo lo que
        // el descarte registrado promete no hacer.
        let Some(prefixes) = prefixes.as_object() else {
            return Err(Choque::SeccionInvalida {
                valor: prefixes.to_string(),
            });
        };

        let campos: [(&'static str, &mut char); 8] = [
            ("shell", &mut prefijos.shell),
            ("web", &mut prefijos.web),
            ("emoji", &mut prefijos.emoji),
            ("apps", &mut prefijos.apps),
            ("files", &mut prefijos.archivos),
            ("windows", &mut prefijos.ventanas),
            ("kill", &mut prefijos.procesos),
            ("snippets", &mut prefijos.snippets),
        ];

        for (clave, destino) in campos {
            if let Some(valor) = prefixes.get(clave) {
                *destino = un_caracter(clave, valor)?;
            }
        }

        prefijos.validar()?;
        Ok(prefijos)
    }
}

/// Un valor de la configuración, convertido al único carácter que tiene que
/// ser.
///
/// Tiene que ser una cadena de un solo carácter imprimible: un prefijo vacío no
/// se puede escribir, uno de varios caracteres no lo entiende la gramática de un
/// carácter del lanzador, un espacio es justo el separador con que `repartir`
/// corta lo acotado, y un carácter de control (NUL, ESC, DEL…) no se puede
/// teclear, así que dejar pasar `"\u{0}"` pisaría el prefijo con algo que nadie
/// podría escribir.
fn un_caracter(clave: &'static str, valor: &serde_json::Value) -> Result<char, Choque> {
    let invalido = || Choque::Invalido {
        clave,
        valor: valor.to_string(),
    };

    let texto = valor.as_str().ok_or_else(invalido)?;
    let mut caracteres = texto.chars();
    match (caracteres.next(), caracteres.next()) {
        (Some(unico), None) if !unico.is_whitespace() && !unico.is_control() => Ok(unico),
        _ => Err(invalido()),
    }
}

/// Prefijos fijos del lanzador que ningún prefijo configurable puede pisar.
///
/// Hoy sólo el `=` con que la calculadora fuerza una cuenta
/// (`calculo::FORZAR`): como `por_prefijo` prueba shell, web y emoji antes de
/// que `comandos::buscar` llegue a la cuenta, un prefijo del usuario igual a `=`
/// atraparía `=2+2` y la calculadora no se dispararía nunca. Se toma de la
/// constante real para que no se desincronice si cambia.
const RESERVADOS: [char; 1] = [super::calculo::FORZAR];

/// Si dos prefijos chocan: sin distinguir mayúsculas ASCII, uno es prefijo del
/// otro.
fn chocan(a: char, b: char) -> bool {
    a.to_ascii_lowercase() == b.to_ascii_lowercase()
}

/// Por qué una configuración de prefijos no se pudo usar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choque {
    /// Dos prefijos colisionan.
    Colision {
        /// La clave del primero (`shell`, `web`, …).
        uno: &'static str,
        /// La clave del segundo.
        otro: &'static str,
        /// El carácter que comparten, para el mensaje.
        caracter: char,
    },
    /// Un prefijo no es un único carácter imprimible.
    Invalido {
        /// La clave que estaba mal.
        clave: &'static str,
        /// Lo que decía, para el mensaje.
        valor: String,
    },
    /// Un prefijo pisa uno fijo del lanzador (hoy, el `=` de la calculadora).
    Reservado {
        /// La clave que lo pisaba.
        clave: &'static str,
        /// El carácter reservado, para el mensaje.
        caracter: char,
    },
    /// La sección `launcher.prefixes` existe pero no es un objeto.
    SeccionInvalida {
        /// Lo que decía, para el mensaje.
        valor: String,
    },
}

impl std::fmt::Display for Choque {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Choque::Colision {
                uno,
                otro,
                caracter,
            } => write!(f, "«{uno}» y «{otro}» usan el mismo prefijo «{caracter}»"),
            Choque::Invalido { clave, valor } => {
                write!(f, "«{clave}» = {valor} no es un único carácter")
            }
            Choque::Reservado { clave, caracter } => {
                write!(f, "«{clave}» usa «{caracter}», que es un prefijo reservado")
            }
            Choque::SeccionInvalida { valor } => {
                write!(
                    f,
                    "«launcher.prefixes» = {valor} no es un objeto de prefijos"
                )
            }
        }
    }
}

/// Lee los prefijos de `vasak.conf`; cae a los de fábrica si el archivo falta,
/// no se puede leer, no es JSON válido, o los prefijos chocan.
///
/// La ruta la da el plugin de configuración, el mismo lugar del que la toman
/// las demás aplicaciones. Se lee una vez, al arrancar: un cambio desde Ajustes
/// vale en la sesión siguiente del lanzador, como las secciones de la
/// configuración. Un descarte se registra en el diario; que el archivo falte no
/// —no tenerlo es lo normal—.
pub fn leer<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Prefijos {
    use tauri_plugin_config_manager::ConfigManagerExt;

    let Ok(ruta) = app.config_manager().config_path() else {
        return Prefijos::por_defecto();
    };
    desde_ruta(&ruta)
}

/// Lee, parsea y valida los prefijos de un archivo `vasak.conf`.
///
/// Separado de `leer` para poder probarlo con un archivo de verdad sin un
/// `AppHandle`. Cada descarte se registra —archivo ilegible, JSON roto o
/// prefijos que chocan—; que el archivo falte no, porque no tenerlo es lo
/// normal.
fn desde_ruta(ruta: &std::path::Path) -> Prefijos {
    let texto = match std::fs::read_to_string(ruta) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Prefijos::por_defecto(),
        Err(e) => {
            eprintln!(
                "[vasak-prism] no pude leer {} ({e}): uso los prefijos de fábrica",
                ruta.display()
            );
            return Prefijos::por_defecto();
        }
    };
    let conf: serde_json::Value = match serde_json::from_str(&texto) {
        Ok(conf) => conf,
        Err(e) => {
            eprintln!(
                "[vasak-prism] vasak.conf no es JSON válido ({e}): uso los prefijos de fábrica"
            );
            return Prefijos::por_defecto();
        }
    };

    match Prefijos::desde_vasak_conf(&conf) {
        Ok(prefijos) => prefijos,
        Err(choque) => {
            eprintln!(
                "[vasak-prism] prefijos del lanzador inválidos ({choque}): uso los de fábrica"
            );
            Prefijos::por_defecto()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Un juego sin ningún choque y distinto del de fábrica.
    fn otro_juego() -> Prefijos {
        Prefijos {
            shell: '/',
            web: '!',
            emoji: ';',
            apps: 'x',
            archivos: 'y',
            ventanas: 'z',
            procesos: '#',
            snippets: '@',
        }
    }

    // --- El DTO para la interfaz (#90) -------------------------------------

    #[test]
    fn para_interfaz_lleva_cada_prefijo_a_su_clave_en_ingles() {
        let ui = otro_juego().para_interfaz();

        assert_eq!(ui.shell, '/');
        assert_eq!(ui.web, '!');
        assert_eq!(ui.emoji, ';');
        assert_eq!(ui.apps, 'x');
        // Las tres que cambian de nombre: archivos, ventanas y procesos.
        assert_eq!(ui.files, 'y');
        assert_eq!(ui.windows, 'z');
        assert_eq!(ui.kill, '#');
        assert_eq!(ui.snippets, '@');
    }

    #[test]
    fn el_dto_serializa_con_las_claves_de_vasak_conf() {
        let valor = serde_json::to_value(Prefijos::por_defecto().para_interfaz()).unwrap();

        assert_eq!(
            valor,
            json!({
                "shell": ">", "web": "?", "emoji": ":", "apps": "a",
                "files": "f", "windows": "w", "kill": "!", "snippets": ";"
            })
        );
    }

    // --- La regla de choque: `validar()` -----------------------------------
    //
    // Si `validar()` devolviera siempre `Ok`, todas las de «choca» fallan: es
    // lo que atrapan. Las de «no choca» atrapan la equivocación contraria
    // (rechazar de más).

    #[test]
    fn los_prefijos_de_fabrica_son_validos() {
        assert_eq!(Prefijos::por_defecto().validar(), Ok(()));
        assert_eq!(Prefijos::default(), Prefijos::por_defecto());
    }

    #[test]
    fn los_de_fabrica_son_los_de_siempre() {
        let p = Prefijos::por_defecto();
        // `!` entró con el proveedor de procesos y `;` con el de fragmentos;
        // los otros tres son los de siempre.
        assert_eq!(p.de_un_caracter(), ['>', '?', ':', '!', ';']);
        assert_eq!(
            p.acotan().map(|(letra, _)| letra),
            ['a', 'f', 'w'],
            "las letras que acotan cambiaron respecto de antes de #85"
        );
    }

    #[test]
    fn dos_prefijos_de_un_caracter_iguales_chocan() {
        let p = Prefijos {
            web: '>',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision {
                uno,
                otro,
                caracter,
            }) => {
                assert_eq!((uno, otro), ("shell", "web"));
                assert_eq!(caracter, '>');
            }
            otra => panic!("tendría que chocar shell con web, salió {otra:?}"),
        }
    }

    #[test]
    fn un_prefijo_que_acota_igual_a_uno_de_consulta_entera_choca() {
        let p = Prefijos {
            apps: '>',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision { uno, otro, .. }) => assert_eq!((uno, otro), ("shell", "apps")),
            otra => panic!("tendría que chocar shell con apps, salió {otra:?}"),
        }
    }

    #[test]
    fn dos_que_acotan_iguales_chocan_y_nombran_las_claves_de_la_conf() {
        let p = Prefijos {
            ventanas: 'f',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision { uno, otro, .. }) => {
                assert_eq!((uno, otro), ("files", "windows"))
            }
            otra => panic!("tendría que chocar files con windows, salió {otra:?}"),
        }
    }

    #[test]
    fn la_colision_no_distingue_mayusculas() {
        let p = Prefijos {
            archivos: 'A',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision { uno, otro, .. }) => assert_eq!((uno, otro), ("apps", "files")),
            otra => panic!("«a» y «A» tendrían que chocar, salió {otra:?}"),
        }
    }

    #[test]
    fn un_juego_distinto_y_sin_choques_es_valido() {
        assert_eq!(otro_juego().validar(), Ok(()));
    }

    #[test]
    fn el_mensaje_de_la_colision_nombra_las_dos_claves_y_el_caracter() {
        let msg = Choque::Colision {
            uno: "shell",
            otro: "web",
            caracter: '>',
        }
        .to_string();
        assert!(msg.contains("shell") && msg.contains("web") && msg.contains('>'));
    }

    #[test]
    fn el_mensaje_de_lo_invalido_nombra_la_clave_y_el_valor() {
        let msg = Choque::Invalido {
            clave: "emoji",
            valor: "\"ab\"".into(),
        }
        .to_string();
        assert!(msg.contains("emoji") && msg.contains("ab"));
    }

    // --- El parseo: `desde_vasak_conf` --------------------------------------

    #[test]
    fn sin_seccion_launcher_quedan_los_de_fabrica_sin_error() {
        let conf = json!({ "theme": "dark" });
        assert_eq!(
            Prefijos::desde_vasak_conf(&conf),
            Ok(Prefijos::por_defecto())
        );
    }

    #[test]
    fn con_launcher_pero_sin_prefixes_quedan_los_de_fabrica() {
        let conf = json!({ "launcher": { "algo": 1 } });
        assert_eq!(
            Prefijos::desde_vasak_conf(&conf),
            Ok(Prefijos::por_defecto())
        );
    }

    #[test]
    fn un_override_parcial_pisa_solo_esa_clave() {
        let conf = json!({ "launcher": { "prefixes": { "shell": "/" } } });
        let esperado = Prefijos {
            shell: '/',
            ..Prefijos::por_defecto()
        };
        assert_eq!(Prefijos::desde_vasak_conf(&conf), Ok(esperado));
    }

    #[test]
    fn el_prefijo_de_procesos_es_la_exclamacion_de_fabrica() {
        assert_eq!(Prefijos::por_defecto().procesos, '!');
    }

    #[test]
    fn la_clave_kill_cambia_solo_el_prefijo_de_procesos() {
        let conf = json!({ "launcher": { "prefixes": { "kill": "k" } } });
        let esperado = Prefijos {
            procesos: 'k',
            ..Prefijos::por_defecto()
        };
        assert_eq!(Prefijos::desde_vasak_conf(&conf), Ok(esperado));
    }

    #[test]
    fn el_prefijo_de_procesos_choca_con_uno_de_consulta_entera() {
        let p = Prefijos {
            procesos: '>',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision { uno, otro, .. }) => {
                let claves = [uno, otro];
                assert!(claves.contains(&"kill"), "{claves:?}");
                assert!(claves.contains(&"shell"), "{claves:?}");
            }
            otro => panic!("tenía que chocar kill con shell, y dio {otro:?}"),
        }
    }

    #[test]
    fn el_prefijo_de_procesos_choca_con_una_letra_que_acota() {
        let p = Prefijos {
            procesos: 'W',
            ..Prefijos::por_defecto()
        };
        assert!(p.validar().is_err(), "kill = W choca con windows = w");
    }

    #[test]
    fn la_exclamacion_de_fabrica_choca_con_otro_que_la_pida() {
        // Ponerle `!` a la shell choca con el `kill` de fábrica: la config se
        // descarta entera en vez de dejar dos proveedores con el mismo prefijo.
        let conf = json!({ "launcher": { "prefixes": { "shell": "!" } } });
        assert!(Prefijos::desde_vasak_conf(&conf).is_err());
    }

    #[test]
    fn una_clave_kill_invalida_nombra_la_clave() {
        let conf = json!({ "launcher": { "prefixes": { "kill": "" } } });
        let mensaje = Prefijos::desde_vasak_conf(&conf).unwrap_err().to_string();
        assert!(mensaje.contains("kill"), "{mensaje}");
    }

    #[test]
    fn el_prefijo_de_fragmentos_es_el_punto_y_coma_de_fabrica() {
        assert_eq!(Prefijos::por_defecto().snippets, ';');
    }

    #[test]
    fn la_clave_snippets_cambia_solo_el_prefijo_de_fragmentos() {
        let conf = json!({ "launcher": { "prefixes": { "snippets": "k" } } });
        let esperado = Prefijos {
            snippets: 'k',
            ..Prefijos::por_defecto()
        };
        assert_eq!(Prefijos::desde_vasak_conf(&conf), Ok(esperado));
    }

    #[test]
    fn el_prefijo_de_fragmentos_choca_con_uno_de_consulta_entera() {
        let conf = json!({ "launcher": { "prefixes": { "snippets": ">" } } });
        match Prefijos::desde_vasak_conf(&conf) {
            Err(Choque::Colision { uno, otro, .. }) => {
                let claves = [uno, otro];
                assert!(claves.contains(&"snippets"), "{claves:?}");
                assert!(claves.contains(&"shell"), "{claves:?}");
            }
            otro => panic!("tenía que chocar snippets con shell, y dio {otro:?}"),
        }
    }

    #[test]
    fn el_prefijo_de_fragmentos_choca_con_una_letra_que_acota() {
        let p = Prefijos {
            snippets: 'W',
            ..Prefijos::por_defecto()
        };
        match p.validar() {
            Err(Choque::Colision { uno, otro, .. }) => {
                let claves = [uno, otro];
                assert!(claves.contains(&"snippets"), "{claves:?}");
                assert!(claves.contains(&"windows"), "{claves:?}");
            }
            otro => panic!("tenía que chocar snippets con windows, y dio {otro:?}"),
        }
    }

    #[test]
    fn el_punto_y_coma_de_fabrica_choca_con_otro_que_lo_pida() {
        // Ponerle `;` a la shell choca con el `snippets` de fábrica: la config
        // se descarta entera en vez de dejar dos proveedores con el mismo prefijo.
        let conf = json!({ "launcher": { "prefixes": { "shell": ";" } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Colision { .. })
        ));
    }

    #[test]
    fn un_override_completo_cambia_los_ocho() {
        let conf = json!({ "launcher": { "prefixes": {
            "shell": "/", "web": "!", "emoji": ";",
            "apps": "x", "files": "y", "windows": "z", "kill": "#", "snippets": "@"
        } } });
        assert_eq!(Prefijos::desde_vasak_conf(&conf), Ok(otro_juego()));
    }

    #[test]
    fn un_valor_que_no_es_cadena_es_invalido() {
        for malo in [json!(5), json!(true), json!(null), json!(["a"])] {
            let conf = json!({ "launcher": { "prefixes": { "web": malo } } });
            match Prefijos::desde_vasak_conf(&conf) {
                Err(Choque::Invalido { clave, .. }) => assert_eq!(clave, "web"),
                otra => panic!("{malo:?} tendría que ser inválido, salió {otra:?}"),
            }
        }
    }

    #[test]
    fn una_cadena_vacia_es_invalida() {
        let conf = json!({ "launcher": { "prefixes": { "emoji": "" } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Invalido { clave: "emoji", .. })
        ));
    }

    #[test]
    fn una_cadena_de_varios_caracteres_es_invalida() {
        let conf = json!({ "launcher": { "prefixes": { "apps": "ab" } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Invalido { clave: "apps", .. })
        ));
    }

    #[test]
    fn un_espacio_es_invalido_porque_es_el_separador() {
        let conf = json!({ "launcher": { "prefixes": { "files": " " } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Invalido { clave: "files", .. })
        ));
    }

    #[test]
    fn un_caracter_de_varios_bytes_es_valido() {
        let conf = json!({ "launcher": { "prefixes": { "shell": "ñ" } } });
        assert_eq!(Prefijos::desde_vasak_conf(&conf).unwrap().shell, 'ñ');
    }

    #[test]
    fn una_config_cuyos_prefijos_chocan_se_descarta() {
        let conf = json!({ "launcher": { "prefixes": { "shell": "q", "web": "Q" } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Colision { .. })
        ));
    }

    #[test]
    fn un_override_que_choca_con_un_default_ajeno_tambien_se_descarta() {
        // Sólo se cambia `web` a «a», que es el default de `apps`: el choque
        // es contra un valor que la config nunca escribió.
        let conf = json!({ "launcher": { "prefixes": { "web": "a" } } });
        assert!(matches!(
            Prefijos::desde_vasak_conf(&conf),
            Err(Choque::Colision { .. })
        ));
    }

    #[test]
    fn ante_una_config_mala_el_lanzador_cae_a_los_de_fabrica() {
        // Es lo que hace `leer()` con el `Err`: nada a medias, ni el prefijo
        // bueno del par. Si `desde_vasak_conf` se saltara la validación, esto
        // devolvería `shell = 'q'`.
        let mala = json!({ "launcher": { "prefixes": { "shell": "q", "web": "q" } } });
        let usados = Prefijos::desde_vasak_conf(&mala).unwrap_or_else(|_| Prefijos::por_defecto());
        assert_eq!(usados, Prefijos::por_defecto());
    }

    // --- Fix: caracteres de control ----------------------------------------

    #[test]
    fn un_caracter_de_control_es_invalido_como_prefijo() {
        for control in ["\u{0}", "\u{1b}", "\u{7f}"] {
            let conf = json!({ "launcher": { "prefixes": { "shell": control } } });
            assert!(
                matches!(
                    Prefijos::desde_vasak_conf(&conf),
                    Err(Choque::Invalido { clave: "shell", .. })
                ),
                "{control:?} no se puede teclear y tendría que ser inválido"
            );
        }
    }

    #[test]
    fn un_signo_imprimible_sigue_siendo_valido_como_prefijo() {
        // `/` y no `!`: `!` es el prefijo de fábrica de `kill`, así que ponérselo
        // a la shell sería un choque, no un prefijo válido.
        let conf = json!({ "launcher": { "prefixes": { "shell": "/" } } });
        assert_eq!(Prefijos::desde_vasak_conf(&conf).unwrap().shell, '/');
    }

    // --- Fix: el `=` de la calculadora está reservado ------------------------

    #[test]
    fn el_igual_de_la_calculadora_no_se_puede_usar_como_prefijo() {
        for clave in ["shell", "apps"] {
            let conf = json!({ "launcher": { "prefixes": { clave: "=" } } });
            match Prefijos::desde_vasak_conf(&conf) {
                Err(Choque::Reservado { clave: c, caracter }) => {
                    assert_eq!(c, clave);
                    assert_eq!(caracter, '=');
                }
                otra => panic!("«{clave}» = «=» tendría que ser reservado, salió {otra:?}"),
            }
        }
    }

    #[test]
    fn el_mensaje_de_lo_reservado_nombra_la_clave_y_el_igual() {
        let msg = Choque::Reservado {
            clave: "shell",
            caracter: '=',
        }
        .to_string();
        assert!(msg.contains("shell") && msg.contains('='));
    }

    // --- Fix: `launcher.prefixes` presente pero no es un objeto --------------

    #[test]
    fn una_seccion_prefixes_que_no_es_objeto_es_invalida() {
        for mala in [json!(null), json!("foo"), json!(5), json!(["a"])] {
            let conf = json!({ "launcher": { "prefixes": mala } });
            assert!(
                matches!(
                    Prefijos::desde_vasak_conf(&conf),
                    Err(Choque::SeccionInvalida { .. })
                ),
                "{mala:?} no es un objeto y tendría que ser inválido"
            );
        }
    }

    #[test]
    fn una_seccion_prefixes_vacia_deja_los_de_fabrica() {
        let conf = json!({ "launcher": { "prefixes": {} } });
        assert_eq!(
            Prefijos::desde_vasak_conf(&conf),
            Ok(Prefijos::por_defecto())
        );
    }

    #[test]
    fn el_mensaje_de_la_seccion_invalida_nombra_la_seccion() {
        let msg = Choque::SeccionInvalida {
            valor: "\"foo\"".into(),
        }
        .to_string();
        assert!(msg.contains("launcher.prefixes") && msg.contains("foo"));
    }

    // --- `desde_ruta`: el contrato de caída a fábrica con un archivo real ----

    /// Ruta temporal única que se borra al soltarla, falle o no la prueba.
    struct Temporal(std::path::PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            Self(std::env::temp_dir().join(format!(
                "vasak-prism-prefijos-{}-{nombre}",
                std::process::id()
            )))
        }

        fn con_texto(nombre: &str, texto: &str) -> Self {
            let t = Self::nueva(nombre);
            std::fs::write(&t.0, texto).unwrap();
            t
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn un_archivo_que_no_existe_deja_los_de_fabrica() {
        let t = Temporal::nueva("inexistente");
        assert_eq!(desde_ruta(&t.0), Prefijos::por_defecto());
    }

    #[test]
    fn una_ruta_que_es_un_directorio_deja_los_de_fabrica() {
        let t = Temporal::nueva("directorio");
        std::fs::create_dir(&t.0).unwrap();
        assert_eq!(desde_ruta(&t.0), Prefijos::por_defecto());
    }

    #[test]
    fn un_archivo_con_json_roto_deja_los_de_fabrica() {
        let t = Temporal::con_texto("json-roto", "{");
        assert_eq!(desde_ruta(&t.0), Prefijos::por_defecto());
    }

    #[test]
    fn un_archivo_con_prefijos_que_chocan_deja_los_de_fabrica() {
        let t = Temporal::con_texto(
            "choque",
            r#"{"launcher":{"prefixes":{"shell":"q","web":"q"}}}"#,
        );
        assert_eq!(desde_ruta(&t.0), Prefijos::por_defecto());
    }

    #[test]
    fn un_archivo_con_un_override_valido_lo_aplica() {
        let t = Temporal::con_texto("valido", r#"{"launcher":{"prefixes":{"shell":"/"}}}"#);
        let esperado = Prefijos {
            shell: '/',
            ..Prefijos::por_defecto()
        };
        assert_eq!(desde_ruta(&t.0), esperado);
    }
}
