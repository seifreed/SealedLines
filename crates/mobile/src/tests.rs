//! El puente contra la clase Java que lo llama, sin dispositivo: la máquina
//! virtual busca cada método `native` de `Core.java` por un nombre derivado
//! del paquete, la clase y el método, y solo descubre que falta al llamarlo.
//! Aquí se comprueba antes, leyendo las dos fuentes.
const JAVA: &str =
    include_str!("../../../mobile/android/app/src/main/java/org/sealedlines/verify/Core.java");
/// El código de este puente, sin sus pruebas.
const SOURCE: &str = include_str!("lib.rs");
/// Comienzo del atributo que publica una función con el nombre que busca la
/// máquina virtual.
const EXPORTED: &str = "#[unsafe(export_name = \"";
/// Marca de un método que implementa este puente.
const NATIVE: &str = "static native ";

/// Un método nativo: nombre con el que se exporta, tipos de sus parámetros
/// y tipo que devuelve, escritos como en Rust.
type Method = (String, Vec<String>, String);

/// Tipo de Rust con el que el puente recibe o devuelve un tipo de Java.
fn jni_type(java: &str) -> &'static str {
    match java {
        "int" => "jint",
        "String" => "JString<'caller>",
        "byte[]" => "JByteArray<'caller>",
        "void" => "",
        other => panic!("tipo de Java sin equivalente en el puente: {other}"),
    }
}

/// Lo que va entre `start` y `end` en `text`, una vez.
fn between<'text>(text: &'text str, start: &str, end: &str) -> &'text str {
    let (_, after) = text.split_once(start).expect("comienzo ausente");
    after.split_once(end).expect("final ausente").0.trim()
}

/// Prefijo de los nombres exportados: `Java_`, el paquete con sus puntos
/// como guiones bajos y la clase. Ninguno lleva guiones bajos propios, que
/// el convenio de JNI obligaría a escapar.
fn prefix() -> String {
    let package = between(JAVA, "package ", ";");
    let class = between(JAVA, "final class ", " {");
    assert!(!package.contains('_') && !class.contains('_'));
    format!("Java_{}_{class}_", package.replace('.', "_"))
}

/// Los métodos `native` que declara `Core.java`, en su orden, como deben
/// verse desde Rust.
fn declared() -> Vec<Method> {
    let prefix = prefix();
    JAVA.split(NATIVE)
        .skip(1)
        .map(|after| {
            let (signature, _) = after.split_once(';').expect("declaración sin cerrar");
            let (head, parameters) = signature.split_once('(').expect("método sin parámetros");
            let (returned, name) = head.trim().split_once(' ').expect("método sin tipo");
            assert!(name.chars().all(char::is_alphanumeric), "{name}");
            let parameters = parameters
                .trim_end_matches(')')
                .split(',')
                .map(str::trim)
                .filter(|parameter| !parameter.is_empty())
                .map(|parameter| {
                    let (java, _) = parameter.rsplit_once(' ').expect("parámetro sin nombre");
                    jni_type(java.trim()).to_owned()
                })
                .collect();
            (
                format!("{prefix}{name}"),
                parameters,
                jni_type(returned).to_owned(),
            )
        })
        .collect()
}

/// Las funciones que exporta `lib.rs`, en su orden. Todas son métodos
/// estáticos: reciben el entorno y la clase antes que sus parámetros.
fn exported() -> Vec<Method> {
    SOURCE
        .split(EXPORTED)
        .skip(1)
        .map(|after| {
            let (name, rest) = after.split_once("\")]").expect("atributo sin cerrar");
            let (signature, _) = rest.split_once('{').expect("función sin cuerpo");
            let signature = signature.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                signature.starts_with("pub extern \"system\" fn "),
                "{signature}"
            );
            let (_, rest) = signature.split_once('(').expect("firma sin parámetros");
            let (parameters, returned) = rest.rsplit_once(')').expect("firma sin cerrar");
            let mut types = parameters
                .split(',')
                .map(str::trim)
                .filter(|parameter| !parameter.is_empty())
                .map(|parameter| {
                    let (_, rust) = parameter.split_once(':').expect("parámetro sin tipo");
                    rust.trim().to_owned()
                });
            assert_eq!(types.next().as_deref(), Some("EnvUnowned<'caller>"));
            assert_eq!(types.next().as_deref(), Some("JClass<'caller>"));
            let returned = returned.trim().trim_start_matches("->").trim();
            (name.to_owned(), types.collect(), returned.to_owned())
        })
        .collect()
}

/// Auditoría 9, menor 6: el puente exporta exactamente los métodos `native`
/// de `Core.java`, con el nombre que la máquina virtual va a buscar y los
/// mismos tipos. Un método nuevo, retirado, renombrado o con otra firma en
/// cualquiera de los dos lados hace fallar esta prueba.
#[test]
fn bridge_exports_exactly_the_native_methods_of_the_java_class() {
    let exported = exported();
    assert_eq!(exported.len(), SOURCE.matches("extern \"system\"").count());
    assert_eq!(exported.len(), 6);
    assert_eq!(exported, declared());
}

/// La biblioteca que carga `Core.java` es la que compila este crate.
#[test]
fn java_class_loads_the_library_this_crate_builds() {
    let loaded = between(JAVA, "System.loadLibrary(\"", "\")");
    assert_eq!(loaded, env!("CARGO_CRATE_NAME"));
}
