//! Diagnóstico de dependencias del sistema y del prefijo Wine.
//!
//! Base del Bloque C (distribución autocontenida): `cli doctor` emite un JSON
//! con el estado de las dependencias externas y de `d3dx11_43.dll`. No instala
//! nada ni modifica archivos; solo describe el entorno para que la GUI (o
//! `install.sh`) decida qué ofrecer al usuario.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

/// Información de la distribución leída de `/etc/os-release`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistroInfo {
    pub id: String,
    pub name: String,
    pub package_manager: String,
}

/// Estado de una dependencia externa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub required: bool,
    pub present: bool,
    pub detail: String,
    pub fix: String,
}

impl Check {
    pub fn status(&self) -> &'static str {
        if self.present {
            "ok"
        } else {
            "missing"
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "label": self.label,
            "required": self.required,
            "status": self.status(),
            "detail": self.detail,
            "fix": self.fix,
        })
    }
}

/// Estado de la DLL `d3dx11_43.dll` dentro del prefijo Wine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dx11Status {
    pub present: bool,
    pub path: Option<PathBuf>,
    pub prefix: PathBuf,
}

/// Parsea el contenido de `/etc/os-release` y devuelve `(ID, PRETTY_NAME)`.
///
/// Es tolerante a líneas comentadas, valores entre comillas y claves ausentes.
pub fn parse_os_release(content: &str) -> (String, String) {
    let mut id: Option<String> = None;
    let mut name: Option<String> = None;

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unquote(value.trim());
        match key.trim() {
            "ID" => id = Some(value),
            "PRETTY_NAME" => name = Some(value),
            _ => {}
        }
    }

    let id = id
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let name = name
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "Distribución desconocida".to_string());
    (id, name)
}

fn unquote(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return value[1..value.len() - 1].to_string();
        }
    }
    value.to_string()
}

fn read_os_release() -> (String, String) {
    match fs::read_to_string("/etc/os-release") {
        Ok(content) => parse_os_release(&content),
        Err(_) => (
            "unknown".to_string(),
            "Distribución desconocida".to_string(),
        ),
    }
}

/// Devuelve el comando de instalación sugerido para un gestor y paquetes dados.
///
/// Se usa tanto para construir el campo `fix` como en los tests (que no
/// ejecutan instalaciones reales).
pub fn install_command(manager: &str, packages: &[&str]) -> String {
    let pkgs = packages.join(" ");
    match manager {
        "dnf" => format!("sudo dnf install -y {}", pkgs),
        "apt-get" => format!("sudo apt-get install -y {}", pkgs),
        "pacman" => format!("sudo pacman -S --needed --noconfirm {}", pkgs),
        "zypper" => format!("sudo zypper install -y {}", pkgs),
        _ => format!("Instala manualmente los paquetes: {}", pkgs),
    }
}

/// Comando de reparación de un check, con los nombres de paquete de cada
/// familia de distros (QA 2026-12-06 en contenedores Debian/Ubuntu):
///
/// * Debian/Ubuntu: los Touhou son de 32 bits y `apt install wine` solo trae
///   la parte de 64 si no está activada la arquitectura i386.
/// * Debian 12 / Ubuntu 22.04 no tienen el paquete `7zip`: es `p7zip-full`.
pub fn fix_for(id: &str, manager: &str, packages: &[&str]) -> String {
    match (id, manager) {
        ("wine", "apt-get") => "sudo dpkg --add-architecture i386 && sudo apt-get update && \
sudo apt-get install -y wine wine64 wine32:i386"
            .to_string(),
        ("7z", "apt-get") => install_command(manager, &["p7zip-full"]),
        _ => install_command(manager, packages),
    }
}

/// Detecta el gestor de paquetes disponible en `PATH`.
pub fn detect_package_manager() -> String {
    detect_package_manager_with(|candidate| locate_tool(candidate).is_some())
}

fn detect_package_manager_with<F>(exists: F) -> String
where
    F: Fn(&str) -> bool,
{
    for candidate in ["dnf", "apt-get", "pacman", "zypper"] {
        if exists(candidate) {
            return candidate.to_string();
        }
    }
    "unknown".to_string()
}

/// Localiza un ejecutable en `PATH` usando `command -v` (builtin del shell).
fn locate_tool(name: &str) -> Option<PathBuf> {
    let output = Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {}", name))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

/// Redacta una ruta para no exponer el HOME del usuario.
///
/// Orden de preferencia:
/// 1. Si está bajo `project`, devuelve la ruta relativa (p. ej. `pfx/...`).
/// 2. Si está bajo `home`, devuelve `~/...`.
/// 3. En cualquier otro caso (rutas del sistema) devuelve la ruta intacta.
pub fn redact_path_with(path: &Path, home: Option<&Path>, project: Option<&Path>) -> String {
    if let Some(project) = project {
        if let Ok(relative) = path.strip_prefix(project) {
            if relative.as_os_str().is_empty() {
                return ".".to_string();
            }
            return relative.to_string_lossy().to_string();
        }
    }
    if let Some(home) = home {
        if let Ok(relative) = path.strip_prefix(home) {
            let relative = relative.to_string_lossy();
            if relative.is_empty() {
                return "~".to_string();
            }
            return format!("~/{}", relative);
        }
    }
    path.to_string_lossy().to_string()
}

/// Redacta una ruta usando el `HOME` real y un proyecto opcional.
pub fn redact_path(path: &Path, project: Option<&Path>) -> String {
    let home = env::var_os("HOME").map(PathBuf::from);
    redact_path_with(path, home.as_deref(), project)
}

fn tool_check(
    id: &str,
    label: &str,
    required: bool,
    binary: &str,
    packages: &[&str],
    manager: &str,
) -> Check {
    // Gamescope puede venir roto dentro del AppImage (le faltan bibliotecas):
    // se resuelve con el mismo helper que el lanzamiento, que descarta los que no cargan.
    let path = if binary == "gamescope" {
        crate::runner::find_gamescope_bin()
    } else {
        locate_tool(binary)
    };
    let (present, detail) = match &path {
        Some(p) => (true, redact_path(p, None)),
        None => (false, "No encontrado en PATH".to_string()),
    };
    Check {
        id: id.to_string(),
        label: label.to_string(),
        required,
        present,
        detail,
        fix: fix_for(id, manager, packages),
    }
}

/// Construye la lista de checks del sistema para un gestor de paquetes dado.
pub fn build_checks(manager: &str) -> Vec<Check> {
    let mut checks = vec![
        tool_check("wine", "Wine", true, "wine", &["wine"], manager),
        tool_check(
            "gamescope",
            "Gamescope (pantalla completa)",
            false,
            "gamescope",
            &["gamescope"],
            manager,
        ),
        tool_check(
            "winetricks",
            "Winetricks (D3DX11)",
            true,
            "winetricks",
            &["winetricks"],
            manager,
        ),
        tool_check(
            "cabextract",
            "cabextract (extracción DLL)",
            true,
            "cabextract",
            &["cabextract"],
            manager,
        ),
        // Solo para importar juegos en .7z (el paquete 7zip de Fedora no trae
        // el códec RAR; los .rar requieren unrar de RPM Fusion).
        tool_check(
            "7z",
            "7-Zip (importar archivos .7z)",
            false,
            "7z",
            &["7zip"],
            manager,
        ),
    ];

    // RetroArch puede venir del AppImage (RETROARCH_BIN/APPDIR) y no solo del
    // PATH, así que se resuelve con el mismo helper que usa el lanzamiento.
    let retroarch_path = crate::core::pc98::find_retroarch_bin();
    let retroarch = Check {
        id: "retroarch".to_string(),
        label: "RetroArch (solo PC-98)".to_string(),
        required: false,
        present: retroarch_path.is_some(),
        detail: match &retroarch_path {
            Some(p) => redact_path(p, None),
            None => "No encontrado (RETROARCH_BIN, APPDIR, PATH ni /usr/bin/retroarch)".to_string(),
        },
        fix: install_command(manager, &["retroarch"]),
    };
    checks.push(retroarch);

    let np2kai_path =
        crate::core::pc98::find_np2kai_core(&crate::core::pc98::resolve_pc98_runtime_dir());
    let np2kai = Check {
        id: "np2kai_core".to_string(),
        label: "Core np2kai (solo PC-98)".to_string(),
        required: false,
        present: np2kai_path.is_some(),
        detail: match &np2kai_path {
            Some(p) => redact_path(p, None),
            None => "No se encontró np2kai_libretro.so".to_string(),
        },
        fix: crate::repair::NP2KAI_HINT.to_string(),
    };
    checks.push(np2kai);

    checks
}

/// Busca `d3dx11_43.dll` en `system32` y `syswow64` del prefijo indicado.
pub fn find_d3dx11_dll(prefix: &Path) -> Option<PathBuf> {
    let candidates = [
        prefix.join("drive_c/windows/system32/d3dx11_43.dll"),
        prefix.join("drive_c/windows/syswow64/d3dx11_43.dll"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Resuelve el prefijo Wine a partir del root del proyecto.
pub fn resolve_prefix(project_root: &Path) -> PathBuf {
    if let Ok(dir) = env::var("TOUHOU_PROJECT_DIR") {
        return PathBuf::from(dir).join("pfx");
    }
    project_root.join("pfx")
}

/// Construye el JSON de reporte completo.
pub fn build_report(
    distro: &DistroInfo,
    checks: &[Check],
    d3dx11: &D3dx11Status,
    project_root: &Path,
) -> Value {
    let home = env::var_os("HOME").map(PathBuf::from);
    build_report_with(distro, checks, d3dx11, Some(project_root), home.as_deref())
}

fn build_report_with(
    distro: &DistroInfo,
    checks: &[Check],
    d3dx11: &D3dx11Status,
    project_root: Option<&Path>,
    home: Option<&Path>,
) -> Value {
    // Redactamos también los `detail` por si algún futuro check añade rutas.
    let checks_json: Vec<Value> = checks
        .iter()
        .map(|check| {
            let mut value = check.to_json();
            if let Some(detail) = value.get("detail").and_then(Value::as_str) {
                let redacted = redact_path_with(Path::new(detail), home, project_root);
                if redacted != detail {
                    value["detail"] = Value::String(redacted);
                }
            }
            value
        })
        .collect();

    let missing_required: Vec<&str> = checks
        .iter()
        .filter(|c| c.required && !c.present)
        .map(|c| c.id.as_str())
        .collect();
    let missing_optional: Vec<&str> = checks
        .iter()
        .filter(|c| !c.required && !c.present)
        .map(|c| c.id.as_str())
        .collect();

    let d3dx11_status = if d3dx11.present { "ok" } else { "missing" };
    let d3dx11_json = json!({
        "status": d3dx11_status,
        "path": d3dx11
            .path
            .as_ref()
            .map(|p| redact_path_with(p, home, project_root)),
        "prefix": redact_path_with(&d3dx11.prefix, home, project_root),
        "required_for": ["th175"],
    });

    json!({
        "success": true,
        "distro": {
            "id": distro.id,
            "name": distro.name,
            "package_manager": distro.package_manager,
        },
        "checks": checks_json,
        "d3dx11": d3dx11_json,
        "th175_ready": d3dx11_status == "ok",
        "missing_required": missing_required,
        "missing_optional": missing_optional,
        "all_required_ok": missing_required.is_empty(),
    })
}

/// Punto de entrada del comando `cli doctor`.
pub fn diagnose(project_root: &Path) -> Result<Value, String> {
    let (id, name) = read_os_release();
    let package_manager = detect_package_manager();
    let distro = DistroInfo {
        id,
        name,
        package_manager: package_manager.clone(),
    };
    let checks = build_checks(&package_manager);
    // El prefijo puede venir de `TOUHOU_PROJECT_DIR`; redactamos contra ese root.
    let effective_root = env::var("TOUHOU_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| project_root.to_path_buf());
    let prefix = resolve_prefix(&effective_root);
    let dll_path = find_d3dx11_dll(&prefix);
    let d3dx11 = D3dx11Status {
        present: dll_path.is_some(),
        path: dll_path,
        prefix,
    };
    let dxvk_present = crate::runner::prefix_has_dxvk(&d3dx11.prefix);
    let mut report = build_report(&distro, &checks, &d3dx11, &effective_root);
    report["dxvk"] = json!({
        "status": if dxvk_present { "ok" } else { "missing" },
        "detail": if dxvk_present {
            "Los juegos usan DXVK (Vulkan)."
        } else {
            "Los juegos usan WineD3D (OpenGL): más lento. «Reparar» instala DXVK de 32 bits."
        },
    });
    let vulkan32_ok = crate::sysinfo::vulkan32_status()["ok"].as_bool().unwrap_or(false);
    report["vulkan32"] = json!({
        "status": if vulkan32_ok { "ok" } else { "missing" },
        "detail": if vulkan32_ok {
            "El driver Vulkan de 32 bits de tu GPU está instalado: DXVK puede arrancar en los juegos."
        } else {
            "Falta el driver Vulkan de 32 bits: DXVK no arranca en los Touhou (todos son de 32 bits) y van por WineD3D. «Reparar» lo instala."
        },
    });
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = env::temp_dir().join(format!("{}_{}", prefix, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_parse_os_release_con_quotes_y_comentarios() {
        let content = r#"
# Comentario
NAME="Fedora Linux"
ID=fedora
PRETTY_NAME="Fedora Linux 43 (Workstation Edition)"
VERSION_ID=43
"#;
        let (id, name) = parse_os_release(content);
        assert_eq!(id, "fedora");
        assert_eq!(name, "Fedora Linux 43 (Workstation Edition)");
    }

    #[test]
    fn test_parse_os_release_sin_claves_usa_fallback() {
        let (id, name) = parse_os_release("NAME=Algo\n");
        assert_eq!(id, "unknown");
        assert_eq!(name, "Distribución desconocida");
    }

    #[test]
    fn test_fix_por_distro_debian_ubuntu() {
        let wine = fix_for("wine", "apt-get", &["wine"]);
        assert!(wine.contains("dpkg --add-architecture i386"), "{wine}");
        assert!(wine.contains("wine32:i386"), "{wine}");
        assert_eq!(fix_for("7z", "apt-get", &["7zip"]), "sudo apt-get install -y p7zip-full");
        // Las demás familias conservan sus nombres.
        assert_eq!(fix_for("wine", "dnf", &["wine"]), "sudo dnf install -y wine");
        assert_eq!(fix_for("7z", "pacman", &["7zip"]), "sudo pacman -S --needed --noconfirm 7zip");
        let checks = build_checks("apt-get");
        let wine_check = checks.iter().find(|c| c.id == "wine").unwrap();
        assert!(wine_check.fix.contains("wine32:i386"));
    }

    #[test]
    fn test_install_command_por_gestor() {
        assert_eq!(
            install_command("dnf", &["winetricks", "cabextract"]),
            "sudo dnf install -y winetricks cabextract"
        );
        assert_eq!(
            install_command("apt-get", &["wine"]),
            "sudo apt-get install -y wine"
        );
        assert_eq!(
            install_command("pacman", &["gamescope"]),
            "sudo pacman -S --needed --noconfirm gamescope"
        );
        assert_eq!(
            install_command("zypper", &["retroarch"]),
            "sudo zypper install -y retroarch"
        );
        assert_eq!(
            install_command("unknown", &["wine"]),
            "Instala manualmente los paquetes: wine"
        );
    }

    #[test]
    fn test_detect_package_manager_prioridad() {
        assert_eq!(detect_package_manager_with(|name| name == "dnf"), "dnf");
        assert_eq!(
            detect_package_manager_with(|name| name == "apt-get" || name == "pacman"),
            "apt-get"
        );
        assert_eq!(detect_package_manager_with(|_| false), "unknown");
    }

    #[test]
    fn test_find_d3dx11_en_system32_y_syswow64() {
        let prefix = make_temp_dir("doctor_d3dx11");

        // Sin la DLL el chequeo debe ser missing y path null.
        assert!(find_d3dx11_dll(&prefix).is_none());

        let syswow64 = prefix.join("drive_c/windows/syswow64");
        fs::create_dir_all(&syswow64).unwrap();
        fs::write(syswow64.join("d3dx11_43.dll"), b"dll").unwrap();
        let found = find_d3dx11_dll(&prefix).expect("debe encontrar la DLL en syswow64");
        assert!(found.ends_with("syswow64/d3dx11_43.dll"));

        let system32 = prefix.join("drive_c/windows/system32");
        fs::create_dir_all(&system32).unwrap();
        fs::write(system32.join("d3dx11_43.dll"), b"dll").unwrap();
        let found = find_d3dx11_dll(&prefix).expect("debe encontrar la DLL en system32");
        assert!(found.ends_with("system32/d3dx11_43.dll"));

        let _ = fs::remove_dir_all(&prefix);
    }

    #[test]
    fn test_build_report_con_check_missing() {
        let distro = DistroInfo {
            id: "fedora".to_string(),
            name: "Fedora Linux".to_string(),
            package_manager: "dnf".to_string(),
        };
        let checks = vec![
            Check {
                id: "wine".to_string(),
                label: "Wine".to_string(),
                required: true,
                present: false,
                detail: "No encontrado en PATH".to_string(),
                fix: "sudo dnf install -y wine".to_string(),
            },
            Check {
                id: "gamescope".to_string(),
                label: "Gamescope".to_string(),
                required: false,
                present: false,
                detail: "No encontrado en PATH".to_string(),
                fix: "sudo dnf install -y gamescope".to_string(),
            },
            Check {
                id: "cabextract".to_string(),
                label: "cabextract".to_string(),
                required: true,
                present: true,
                detail: "/usr/bin/cabextract".to_string(),
                fix: "sudo dnf install -y cabextract".to_string(),
            },
        ];
        let d3dx11 = D3dx11Status {
            present: false,
            path: None,
            prefix: PathBuf::from("/tmp/proyecto/pfx"),
        };

        let report = build_report(&distro, &checks, &d3dx11, Path::new("/tmp/proyecto"));
        assert_eq!(report["success"], true);
        assert_eq!(report["distro"]["package_manager"], "dnf");
        assert_eq!(report["checks"][0]["status"], "missing");
        assert_eq!(report["checks"][2]["status"], "ok");
        assert_eq!(report["missing_required"], json!(["wine"]));
        assert_eq!(report["missing_optional"], json!(["gamescope"]));
        assert_eq!(report["all_required_ok"], false);
        assert_eq!(report["d3dx11"]["status"], "missing");
        assert!(report["d3dx11"]["path"].is_null());
        // La ruta del proyecto se redacta como relativa (`pfx`).
        assert_eq!(report["d3dx11"]["prefix"], "pfx");
        assert_eq!(report["d3dx11"]["required_for"], json!(["th175"]));
        assert_eq!(report["th175_ready"], false);
    }

    #[test]
    fn test_build_report_todo_requerido_ok() {
        let distro = DistroInfo {
            id: "arch".to_string(),
            name: "Arch Linux".to_string(),
            package_manager: "pacman".to_string(),
        };
        let checks = vec![Check {
            id: "wine".to_string(),
            label: "Wine".to_string(),
            required: true,
            present: true,
            detail: "/usr/bin/wine".to_string(),
            fix: "sudo pacman -S --needed --noconfirm wine".to_string(),
        }];
        let d3dx11 = D3dx11Status {
            present: true,
            path: Some(PathBuf::from(
                "/tmp/proyecto/pfx/drive_c/windows/system32/d3dx11_43.dll",
            )),
            prefix: PathBuf::from("/tmp/proyecto/pfx"),
        };

        let report = build_report(&distro, &checks, &d3dx11, Path::new("/tmp/proyecto"));
        assert_eq!(report["all_required_ok"], true);
        assert_eq!(report["missing_required"], json!([]));
        assert_eq!(report["d3dx11"]["status"], "ok");
        assert!(report["d3dx11"]["path"].is_string());
        assert_eq!(report["th175_ready"], true);
    }

    #[test]
    fn test_redact_path_bajo_home_no_expone_usuario() {
        let home = Path::new("/home/alice");
        assert_eq!(
            redact_path_with(
                Path::new(
                    "/home/alice/.local/share/touhou-launcher/runtime/pc98/cores/np2kai_libretro.so"
                ),
                Some(home),
                None,
            ),
            "~/.local/share/touhou-launcher/runtime/pc98/cores/np2kai_libretro.so"
        );
        // Las rutas del sistema se mantienen intactas.
        assert_eq!(
            redact_path_with(
                Path::new("/usr/lib64/libretro/np2kai_libretro.so"),
                Some(home),
                None,
            ),
            "/usr/lib64/libretro/np2kai_libretro.so"
        );
    }

    #[test]
    fn test_redact_path_bajo_proyecto_usa_ruta_relativa() {
        let home = Path::new("/home/alice");
        let project = Path::new("/home/alice/Documents/TH12 Port");
        assert_eq!(
            redact_path_with(
                Path::new("/home/alice/Documents/TH12 Port/pfx"),
                Some(home),
                Some(project),
            ),
            "pfx"
        );
        // El proyecto tiene prioridad sobre el HOME.
        assert_eq!(
            redact_path_with(
                Path::new(
                    "/home/alice/Documents/TH12 Port/pfx/drive_c/windows/system32/d3dx11_43.dll"
                ),
                Some(home),
                Some(project),
            ),
            "pfx/drive_c/windows/system32/d3dx11_43.dll"
        );
    }

    #[test]
    fn test_build_report_redacta_home_y_proyecto() {
        let distro = DistroInfo {
            id: "fedora".to_string(),
            name: "Fedora Linux".to_string(),
            package_manager: "dnf".to_string(),
        };
        let checks = vec![
            Check {
                id: "wine".to_string(),
                label: "Wine".to_string(),
                required: true,
                present: true,
                detail: "/usr/bin/wine".to_string(),
                fix: "sudo dnf install -y wine".to_string(),
            },
            Check {
                id: "np2kai_core".to_string(),
                label: "Core np2kai".to_string(),
                required: false,
                present: true,
                detail: "/home/alice/.config/retroarch/cores/np2kai_libretro.so".to_string(),
                fix: "sudo dnf install -y libretro-np2kai".to_string(),
            },
        ];
        let d3dx11 = D3dx11Status {
            present: true,
            path: Some(PathBuf::from(
                "/home/alice/.wine/drive_c/windows/system32/d3dx11_43.dll",
            )),
            prefix: PathBuf::from("/home/alice/.wine"),
        };

        let report = build_report_with(
            &distro,
            &checks,
            &d3dx11,
            None,
            Some(Path::new("/home/alice")),
        );
        let text = report.to_string();
        assert!(
            !text.contains("/home/"),
            "el JSON no debe exponer HOME: {text}"
        );
        assert_eq!(report["d3dx11"]["prefix"], "~/.wine");
        assert_eq!(
            report["checks"][1]["detail"],
            "~/.config/retroarch/cores/np2kai_libretro.so"
        );
        assert!(report["d3dx11"]["path"].as_str().unwrap().starts_with("~/"));
    }

    #[test]
    fn test_th175_ready_no_depende_de_all_required_ok() {
        let distro = DistroInfo {
            id: "arch".to_string(),
            name: "Arch Linux".to_string(),
            package_manager: "pacman".to_string(),
        };
        let checks = vec![Check {
            id: "wine".to_string(),
            label: "Wine".to_string(),
            required: true,
            present: true,
            detail: "/usr/bin/wine".to_string(),
            fix: "sudo pacman -S --needed --noconfirm wine".to_string(),
        }];
        let d3dx11 = D3dx11Status {
            present: false,
            path: None,
            prefix: PathBuf::from("/tmp/proyecto/pfx"),
        };

        let report = build_report(&distro, &checks, &d3dx11, Path::new("/tmp/proyecto"));
        // Las dependencias globales están completas, pero th175 aún no.
        assert_eq!(report["all_required_ok"], true);
        assert_eq!(report["th175_ready"], false);

        let d3dx11_ok = D3dx11Status {
            present: true,
            path: Some(PathBuf::from(
                "/tmp/proyecto/pfx/drive_c/windows/system32/d3dx11_43.dll",
            )),
            prefix: PathBuf::from("/tmp/proyecto/pfx"),
        };
        let report = build_report(&distro, &checks, &d3dx11_ok, Path::new("/tmp/proyecto"));
        assert_eq!(report["th175_ready"], true);
    }
}
