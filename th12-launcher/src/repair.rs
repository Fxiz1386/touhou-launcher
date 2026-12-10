//! Reparación asistida de dependencias del sistema y de D3DX11.
//!
//! `cli repair` construye un plan determinista (sin ejecutar nada) a partir del
//! estado que ya calcula [`crate::doctor`]. `cli repair --apply` ejecuta ese
//! plan usando arrays de argumentos (nunca `sh -c`) y JSON como salida.
//!
//! Uso:
//! - `touhou-launcher cli repair`         → plan JSON, no modifica el sistema.
//! - `touhou-launcher cli repair --apply` → ejecuta el plan y reporta resultados.
//!
//! El ejecutor recibe un runner inyectable para que los tests no lancen
//! procesos reales.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::doctor::{self, Check, DistroInfo};

/// Herramientas obligatorias para el launcher (mismo orden que `doctor`).
const REQUIRED_TOOLS: &[(&str, &str)] = &[
    ("wine", "Wine"),
    ("winetricks", "Winetricks"),
    ("cabextract", "cabextract"),
];

/// Herramientas recomendadas: se instalan junto a las obligatorias cuando el
/// diagnóstico las reporta ausentes y el gestor tiene un paquete conocido.
/// Sin ellas los juegos no van a pantalla completa (gamescope) ni arrancan
/// los PC-98 (RetroArch), que es lo que más confunde en un sistema limpio.
const RECOMMENDED_TOOLS: &[(&str, &str)] = &[
    ("gamescope", "Gamescope"),
    ("retroarch", "RetroArch"),
    ("7z", "7-Zip"),
];

/// Lista estática de pares (gestor, id de herramienta, nombre de paquete).
///
/// Cualquier nombre de paquete que no esté aquí se rechaza: no se construyen
/// comandos a partir de texto libre.
const PACKAGE_MAP: &[(&str, &str, &str)] = &[
    ("dnf", "wine", "wine"),
    ("dnf", "winetricks", "winetricks"),
    ("dnf", "cabextract", "cabextract"),
    ("dnf", "gamescope", "gamescope"),
    ("dnf", "retroarch", "retroarch"),
    ("dnf", "7z", "7zip"),
    ("zypper", "wine", "wine"),
    ("zypper", "winetricks", "winetricks"),
    ("zypper", "cabextract", "cabextract"),
    ("zypper", "gamescope", "gamescope"),
    ("zypper", "retroarch", "retroarch"),
    ("zypper", "7z", "7zip"),
    ("apt-get", "wine", "wine"),
    ("apt-get", "winetricks", "winetricks"),
    ("apt-get", "cabextract", "cabextract"),
    ("apt-get", "gamescope", "gamescope"),
    ("apt-get", "retroarch", "retroarch"),
    ("apt-get", "7z", "7zip"),
    ("pacman", "wine", "wine"),
    ("pacman", "winetricks", "winetricks"),
    ("pacman", "cabextract", "cabextract"),
    ("pacman", "gamescope", "gamescope"),
    ("pacman", "retroarch", "retroarch"),
    ("pacman", "7z", "7zip"),
    // Vulkan de 32 bits (DXVK en juegos de 32 bits): cargador + driver de la GPU.
    ("dnf", "vulkan32-loader", "vulkan-loader.i686"),
    ("dnf", "vulkan32-amd", "mesa-vulkan-drivers.i686"),
    ("dnf", "vulkan32-intel", "mesa-vulkan-drivers.i686"),
    ("dnf", "vulkan32-nouveau", "mesa-vulkan-drivers.i686"),
    ("dnf", "vulkan32-mesa", "mesa-vulkan-drivers.i686"),
    ("dnf", "vulkan32-nvidia", "xorg-x11-drv-nvidia-libs.i686"),
    ("apt-get", "vulkan32-loader", "libvulkan1:i386"),
    ("apt-get", "vulkan32-amd", "mesa-vulkan-drivers:i386"),
    ("apt-get", "vulkan32-intel", "mesa-vulkan-drivers:i386"),
    ("apt-get", "vulkan32-nouveau", "mesa-vulkan-drivers:i386"),
    ("apt-get", "vulkan32-mesa", "mesa-vulkan-drivers:i386"),
    ("pacman", "vulkan32-loader", "lib32-vulkan-icd-loader"),
    ("pacman", "vulkan32-amd", "lib32-vulkan-radeon"),
    ("pacman", "vulkan32-intel", "lib32-vulkan-intel"),
    ("pacman", "vulkan32-nouveau", "lib32-vulkan-nouveau"),
    ("pacman", "vulkan32-nvidia", "lib32-nvidia-utils"),
    ("zypper", "vulkan32-loader", "libvulkan1-32bit"),
    ("zypper", "vulkan32-amd", "libvulkan_radeon-32bit"),
    ("zypper", "vulkan32-intel", "libvulkan_intel-32bit"),
];

/// Prefijo de las líneas de progreso que `cli repair --apply` emite en stderr.
pub const REPAIR_STEP_MARKER: &str = "TOUHOU_REPAIR_STEP";

/// El núcleo np2kai viene dentro del AppImage; ninguna distro mayor lo
/// empaqueta con un nombre fiable (`libretro-np2kai` no existe en Fedora).
pub const NP2KAI_HINT: &str = "Viene incluido en el AppImage. Si falta, instálalo desde RetroArch: Menú principal → Online Updater → Core Downloader → «NEC - PC-98 (Neko Project II Kai)».";

/// Tipo de acción del plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Packages,
    WinePrefix,
    Winetricks,
    Manual,
}

impl ActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ActionKind::Packages => "packages",
            ActionKind::WinePrefix => "wine_prefix",
            ActionKind::Winetricks => "winetricks",
            ActionKind::Manual => "manual",
        }
    }
}

/// Una acción del plan de reparación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairAction {
    pub id: String,
    pub label: String,
    pub kind: ActionKind,
    pub needed: bool,
    pub available: bool,
    pub requires_root: bool,
    pub needs_network: bool,
    pub packages: Vec<String>,
    pub command: Vec<String>,
    pub note: Option<String>,
}

impl RepairAction {
    fn to_json(&self) -> Value {
        let mut object = serde_json::Map::new();
        object.insert("id".to_string(), json!(self.id));
        object.insert("label".to_string(), json!(self.label));
        object.insert("kind".to_string(), json!(self.kind.as_str()));
        object.insert("needed".to_string(), json!(self.needed));
        object.insert("available".to_string(), json!(self.available));
        object.insert("requires_root".to_string(), json!(self.requires_root));
        object.insert("needs_network".to_string(), json!(self.needs_network));
        if self.kind == ActionKind::Packages {
            object.insert("packages".to_string(), json!(self.packages));
        }
        object.insert("command".to_string(), json!(self.command));
        if let Some(note) = &self.note {
            object.insert("note".to_string(), json!(note));
        }
        Value::Object(object)
    }
}

/// Plan completo de reparación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPlan {
    pub distro: DistroInfo,
    pub actions: Vec<RepairAction>,
}

impl RepairPlan {
    pub fn to_json(&self) -> Value {
        json!({
            "success": true,
            "distro": {
                "id": self.distro.id,
                "name": self.distro.name,
                "package_manager": self.distro.package_manager,
            },
            "actions": self.actions.iter().map(RepairAction::to_json).collect::<Vec<_>>(),
        })
    }
}

/// Resultado de un comando ejecutado por el runner inyectable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

fn package_for(manager: &str, tool_id: &str) -> Option<&'static str> {
    PACKAGE_MAP
        .iter()
        .find(|(m, tool, _)| *m == manager && *tool == tool_id)
        .map(|(_, _, package)| *package)
}

fn is_allowed_package(manager: &str, package: &str) -> bool {
    PACKAGE_MAP
        .iter()
        .any(|(m, _, p)| *m == manager && *p == package)
}

/// Construye el array de argumentos para instalar `packages` con `manager`.
///
/// Devuelve `None` si el gestor no está reconocido o si algún nombre no está
/// en la lista estática. Nunca usa `sh -c`.
fn install_args(manager: &str, packages: &[String]) -> Option<Vec<String>> {
    let base: &[&str] = match manager {
        // `--refresh`: con metadatos en caché viejos dnf pide RPMs que los
        // mirrors ya borraron (404 en todos) y aborta la transacción entera.
        // `skip_if_unavailable`: un repo de terceros roto no bloquea.
        "dnf" => &[
            "pkexec",
            "dnf",
            "install",
            "-y",
            "--refresh",
            "--setopt=skip_if_unavailable=True",
        ],
        "zypper" => &["pkexec", "zypper", "install", "-y"],
        "apt-get" => &["pkexec", "apt-get", "install", "-y"],
        "pacman" => &["pkexec", "pacman", "-S", "--needed", "--noconfirm"],
        _ => return None,
    };

    if packages.is_empty() || packages.iter().any(|p| !is_allowed_package(manager, p)) {
        return None;
    }

    let mut command: Vec<String> = base.iter().map(|arg| (*arg).to_string()).collect();
    command.extend(packages.iter().cloned());
    Some(command)
}

fn check_present(checks: &[Check], id: &str) -> bool {
    checks
        .iter()
        .find(|check| check.id == id)
        .map(|check| check.present)
        .unwrap_or(false)
}

fn manual_action(manager: &str, tool_id: &str, id: &str, label: &str, note: &str) -> RepairAction {
    let package = package_for(manager, tool_id);
    let command = package
        .and_then(|pkg| install_args(manager, &[pkg.to_string()]))
        .unwrap_or_default();
    RepairAction {
        id: id.to_string(),
        label: label.to_string(),
        kind: ActionKind::Manual,
        needed: true,
        available: false,
        requires_root: true,
        needs_network: true,
        packages: package.map(|pkg| vec![pkg.to_string()]).unwrap_or_default(),
        command,
        note: Some(note.to_string()),
    }
}

/// Construye el plan de reparación de forma pura (sin tocar el sistema).
///
/// `d3dx11_present` indica si la DLL ya existe en el prefijo; `pkexec_present`
/// e `is_root` controlan la disponibilidad de las acciones que requieren root.
pub fn build_plan(
    distro: &DistroInfo,
    checks: &[Check],
    d3dx11_present: bool,
    pkexec_present: bool,
    is_root: bool,
) -> RepairPlan {
    let manager = distro.package_manager.as_str();
    let can_root = pkexec_present || is_root;
    let winetricks_present = check_present(checks, "winetricks");
    let mut actions = Vec::new();

    let missing_tools: Vec<&str> = REQUIRED_TOOLS
        .iter()
        .filter(|(tool_id, _)| !check_present(checks, tool_id))
        .map(|(tool_id, _)| *tool_id)
        .collect();

    // Recomendadas: solo si el diagnóstico las reporta (check presente y en
    // falso) y existe un paquete conocido para este gestor.
    let missing_recommended: Vec<&str> = RECOMMENDED_TOOLS
        .iter()
        .filter(|(tool_id, _)| {
            checks.iter().any(|c| c.id == *tool_id && !c.present)
                && package_for(manager, tool_id).is_some()
        })
        .map(|(tool_id, _)| *tool_id)
        .collect();

    if !missing_tools.is_empty() || !missing_recommended.is_empty() {
        let packages: Vec<String> = missing_tools
            .iter()
            .filter_map(|tool_id| package_for(manager, tool_id).map(str::to_string))
            .collect();
        let complete = packages.len() == missing_tools.len();
        let mut packages = packages;
        packages.extend(
            missing_recommended
                .iter()
                .filter_map(|tool_id| package_for(manager, tool_id).map(str::to_string)),
        );
        let mut all_missing: Vec<&str> = missing_tools.clone();
        all_missing.extend(missing_recommended.iter().copied());
        let command = if complete {
            install_args(manager, &packages).unwrap_or_default()
        } else {
            Vec::new()
        };

        let mut notes: Vec<String> = Vec::new();
        if !pkexec_present && !is_root {
            notes
                .push("Se necesita pkexec/polkit para pedir permiso de administrador.".to_string());
        } else if is_root && !pkexec_present {
            notes.push("Se ejecutará directamente como root (sin pkexec).".to_string());
        }
        if manager == "apt-get" {
            notes.push(
                "Puede requerir `apt-get update` antes si el índice está desactualizado."
                    .to_string(),
            );
        }
        if manager == "unknown" {
            notes.push(
                "Gestor de paquetes no reconocido; instala manualmente los paquetes.".to_string(),
            );
        } else if !complete {
            notes.push(
                "Algún paquete no tiene un nombre confirmado para este gestor; revisa la instalación manual."
                    .to_string(),
            );
        }

        let available = can_root && complete && !command.is_empty();
        actions.push(RepairAction {
            id: "install_packages".to_string(),
            label: format!(
                "Instalar dependencias del sistema: {}",
                all_missing.join(", ")
            ),
            kind: ActionKind::Packages,
            needed: true,
            available,
            requires_root: true,
            needs_network: true,
            packages,
            command,
            note: (!notes.is_empty()).then(|| notes.join(" ")),
        });
    }

    if !d3dx11_present {
        let winetricks_will_install = missing_tools.contains(&"winetricks");
        let note = if winetricks_present {
            None
        } else if winetricks_will_install {
            Some(
                "Winetricks se instalará en el paso anterior; esta acción quedará disponible después."
                    .to_string(),
            )
        } else {
            Some(
                "Winetricks no está instalado; instálalo antes de ejecutar esta acción."
                    .to_string(),
            )
        };

        actions.push(RepairAction {
            id: "d3dx11".to_string(),
            label: "Instalar D3DX11 (necesario para th175)".to_string(),
            kind: ActionKind::Winetricks,
            needed: true,
            available: winetricks_present,
            requires_root: false,
            needs_network: true,
            packages: Vec::new(),
            command: vec![
                "winetricks".to_string(),
                "-q".to_string(),
                "d3dx11_43".to_string(),
            ],
            note,
        });
    }

    if !check_present(checks, "retroarch") && !missing_recommended.contains(&"retroarch") {
        actions.push(manual_action(
            manager,
            "retroarch",
            "retroarch",
            "Instalar RetroArch (solo PC-98)",
            "El nombre del paquete puede variar según la distribución; instálalo manualmente si tu gestor no lo ofrece.",
        ));
    }

    if !check_present(checks, "np2kai_core") {
        actions.push(manual_action(
            manager,
            "np2kai_core",
            "np2kai",
            "Instalar core np2kai (solo PC-98)",
            NP2KAI_HINT,
        ));
    }

    RepairPlan {
        distro: distro.clone(),
        actions,
    }
}

fn read_os_release() -> (String, String) {
    match fs::read_to_string("/etc/os-release") {
        Ok(content) => doctor::parse_os_release(&content),
        Err(_) => (
            "unknown".to_string(),
            "Distribución desconocida".to_string(),
        ),
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Busca un ejecutable en `PATH` sin lanzar procesos.
fn tool_in_path(name: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path).any(|dir| is_executable(&dir.join(name)))
}

fn running_as_root() -> bool {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                return rest.split_whitespace().next() == Some("0");
            }
        }
    }
    false
}

/// Añade «Preparar Wine» si el prefijo aún no existe. `wineboot --init` tarda
/// uno o dos minutos la primera vez; hacerlo aquí evita que el primer juego
/// parezca colgado. Va antes de D3DX11, que necesita el prefijo.
pub fn add_prefix_action(plan: &mut RepairPlan, checks: &[Check], prefix_ready: bool) {
    if prefix_ready {
        return;
    }
    let wine_present = check_present(checks, "wine");
    let wine_planned = plan
        .actions
        .iter()
        .any(|a| a.kind == ActionKind::Packages && a.packages.iter().any(|p| p == "wine"));
    let wine_bin = crate::runner::find_wine_bin().to_string_lossy().to_string();
    let action = RepairAction {
        id: "wine_prefix".to_string(),
        label: "Preparar Wine (primer arranque, puede tardar un par de minutos)".to_string(),
        kind: ActionKind::WinePrefix,
        needed: true,
        available: wine_present,
        requires_root: false,
        needs_network: false,
        packages: Vec::new(),
        command: vec![wine_bin, "wineboot".to_string(), "--init".to_string()],
        note: (!wine_present && wine_planned).then(|| {
            "Wine se instalará en el paso anterior; esta acción quedará disponible después."
                .to_string()
        }),
    };
    let at = plan
        .actions
        .iter()
        .position(|a| a.kind != ActionKind::Packages)
        .unwrap_or(plan.actions.len());
    plan.actions.insert(at, action);
}

/// Variables de la inicialización silenciosa del prefijo (sin ventanas de
/// Mono/Gecko ni diálogos: misma receta que `runner::ensure_wine_prefix_initialized`).
fn prefix_envs(prefix: &Path) -> Vec<(String, String)> {
    vec![
        ("WINEPREFIX".to_string(), prefix.to_string_lossy().to_string()),
        ("WINEDEBUG".to_string(), "-all".to_string()),
        ("WINEDLLOVERRIDES".to_string(), "mscoree,mshtml=".to_string()),
        ("DISPLAY".to_string(), String::new()),
        ("WAYLAND_DISPLAY".to_string(), String::new()),
    ]
}

/// Paquetes del cargador y del driver Vulkan de 32 bits para `manager` y la
/// familia de GPU (`None` = desconocida: en dnf/apt vale el Mesa genérico).
/// `None` si no hay un nombre fiable (p. ej. NVIDIA en Debian).
pub fn vulkan32_packages(manager: &str, gpu_group: Option<&str>) -> Option<Vec<String>> {
    let driver_id = format!("vulkan32-{}", gpu_group.unwrap_or("mesa"));
    let driver = package_for(manager, &driver_id)?;
    let loader = package_for(manager, "vulkan32-loader")?;
    let mut packages = vec![loader.to_string(), driver.to_string()];
    packages.dedup();
    Some(packages)
}

/// Añade «Instalar el driver Vulkan de 32 bits» si falta. Sin él DXVK no
/// arranca en ningún Touhou (todos son de 32 bits) y caen a WineD3D.
pub fn add_vulkan32_action(
    plan: &mut RepairPlan,
    manager: &str,
    gpu_group: Option<&str>,
    vulkan32_ok: bool,
    pkexec_present: bool,
    is_root: bool,
) {
    if vulkan32_ok {
        return;
    }
    let label = "Instalar el driver Vulkan de 32 bits (necesario para DXVK)".to_string();
    let packages = vulkan32_packages(manager, gpu_group);
    let command = packages.as_ref().and_then(|p| install_args(manager, p));
    let mut notes: Vec<&str> = Vec::new();
    match manager {
        "apt-get" => notes.push("Requiere la arquitectura i386 activada (la misma que wine32:i386)."),
        "pacman" => notes.push("Requiere el repositorio multilib activado en /etc/pacman.conf."),
        "dnf" if gpu_group == Some("nvidia") => notes.push("El paquete de NVIDIA viene de RPM Fusion."),
        _ => {}
    }
    let action = match (packages, command) {
        (Some(packages), Some(command)) => {
            if !pkexec_present && !is_root {
                notes.push("Se necesita pkexec/polkit para pedir permiso de administrador.");
            }
            RepairAction {
                id: "vulkan32".to_string(),
                label,
                kind: ActionKind::Packages,
                needed: true,
                available: pkexec_present || is_root,
                requires_root: true,
                needs_network: true,
                packages,
                command,
                note: (!notes.is_empty()).then(|| notes.join(" ")),
            }
        }
        _ => {
            notes.insert(
                0,
                "Instala a mano el cargador Vulkan y el driver Vulkan de 32 bits de tu GPU con el gestor de paquetes de tu distro.",
            );
            RepairAction {
                id: "vulkan32".to_string(),
                label,
                kind: ActionKind::Manual,
                needed: true,
                available: false,
                requires_root: true,
                needs_network: true,
                packages: Vec::new(),
                command: Vec::new(),
                note: Some(notes.join(" ")),
            }
        }
    };
    // Antes de preparar el prefijo, DXVK y los pasos manuales.
    let at = plan
        .actions
        .iter()
        .position(|a| matches!(a.kind, ActionKind::WinePrefix | ActionKind::Winetricks | ActionKind::Manual))
        .unwrap_or(plan.actions.len());
    plan.actions.insert(at, action);
}

/// Añade «Instalar DXVK» si el d3d9.dll de 32 bits del prefijo es WineD3D.
/// Las distros solo empaquetan DXVK de 64 bits (Fedora: wine-dxvk), y todos
/// los Touhou son de 32 bits: sin esto corren con WineD3D/OpenGL, más lento
/// y sin el limitador de frames de DXVK.
pub fn add_dxvk_action(plan: &mut RepairPlan, checks: &[Check], dxvk_present: bool) {
    if dxvk_present {
        return;
    }
    let winetricks_present = check_present(checks, "winetricks");
    let winetricks_planned = plan
        .actions
        .iter()
        .any(|a| a.kind == ActionKind::Packages && a.packages.iter().any(|p| p == "winetricks"));
    let action = RepairAction {
        id: "dxvk".to_string(),
        label: "Instalar DXVK de 32 bits (rendimiento y fluidez de los juegos)".to_string(),
        kind: ActionKind::Winetricks,
        needed: true,
        available: winetricks_present,
        requires_root: false,
        needs_network: true,
        packages: Vec::new(),
        command: vec!["winetricks".to_string(), "-q".to_string(), "dxvk".to_string()],
        note: (!winetricks_present && winetricks_planned).then(|| {
            "Winetricks se instalará en el paso anterior; esta acción quedará disponible después."
                .to_string()
        }),
    };
    let at = plan
        .actions
        .iter()
        .position(|a| a.kind == ActionKind::Manual)
        .unwrap_or(plan.actions.len());
    plan.actions.insert(at, action);
}

fn prefix_ready(prefix: &Path) -> bool {
    prefix.join("system.reg").exists()
}

struct Snapshot {
    distro: DistroInfo,
    checks: Vec<Check>,
    d3dx11_present: bool,
    pkexec_present: bool,
    is_root: bool,
    prefix: PathBuf,
    vulkan32_ok: bool,
    gpu_group: Option<&'static str>,
}

fn snapshot(project_root: &Path) -> Snapshot {
    let (id, name) = read_os_release();
    let package_manager = doctor::detect_package_manager();
    let distro = DistroInfo {
        id,
        name,
        package_manager: package_manager.clone(),
    };
    let checks = doctor::build_checks(&package_manager);
    let effective_root = env::var("TOUHOU_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| project_root.to_path_buf());
    let prefix = doctor::resolve_prefix(&effective_root);
    let d3dx11_present = doctor::find_d3dx11_dll(&prefix).is_some();

    Snapshot {
        distro,
        checks,
        d3dx11_present,
        pkexec_present: tool_in_path("pkexec"),
        is_root: running_as_root(),
        prefix,
        vulkan32_ok: crate::sysinfo::vulkan32_status()["ok"].as_bool().unwrap_or(true),
        gpu_group: crate::sysinfo::primary_gpu_group(),
    }
}

/// Punto de entrada de `cli repair` (solo plan, sin ejecutar).
pub fn plan(project_root: &Path) -> Result<Value, String> {
    let snapshot = snapshot(project_root);
    let mut plan = build_plan(
        &snapshot.distro,
        &snapshot.checks,
        snapshot.d3dx11_present,
        snapshot.pkexec_present,
        snapshot.is_root,
    );
    add_vulkan32_action(
        &mut plan,
        &snapshot.distro.package_manager,
        snapshot.gpu_group,
        snapshot.vulkan32_ok,
        snapshot.pkexec_present,
        snapshot.is_root,
    );
    add_prefix_action(&mut plan, &snapshot.checks, prefix_ready(&snapshot.prefix));
    add_dxvk_action(
        &mut plan,
        &snapshot.checks,
        crate::runner::prefix_has_dxvk(&snapshot.prefix),
    );
    Ok(plan.to_json())
}

fn output_text(outcome: &CommandOutcome) -> String {
    outcome.stdout.trim().to_string()
}

fn failure_text(outcome: &CommandOutcome) -> String {
    let stderr = outcome.stderr.trim();
    if !stderr.is_empty() {
        stderr.to_string()
    } else if let Some(code) = outcome.code {
        format!("El comando terminó con código {}", code)
    } else {
        "El comando falló".to_string()
    }
}

/// Traduce la salida de un paso fallido a un motivo comprensible para la GUI.
/// Devuelve (código estable, explicación con qué hacer).
pub fn classify_failure(text: &str) -> (&'static str, &'static str) {
    let t = text.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| t.contains(n));
    if has(&["request dismissed", "not authorized", "no autorizado", "código 126", "authentication failed"]) {
        (
            "cancelled",
            "Se canceló o no se aceptó la contraseña de administrador. Pulsa «Reintentar» y acepta el diálogo de permisos.",
        )
    } else if has(&[
        "could not resolve host",
        "temporary failure in name resolution",
        "network is unreachable",
        "curl error",
        "cannot download",
        "failed to download",
        "no more mirrors",
        "all mirrors were tried",
        "connection timed out",
        "failed to fetch",
    ]) {
        (
            "network",
            "No se pudieron descargar los paquetes: revisa tu conexión a internet y pulsa «Reintentar» (a veces un mirror falla de forma temporal).",
        )
    } else if has(&["could not get lock", "waiting for process", "another instance", "is locked", "database is locked"]) {
        (
            "busy",
            "Otro programa está usando el gestor de paquetes (p. ej. una actualización del sistema). Espera a que termine y pulsa «Reintentar».",
        )
    } else if has(&["no space left", "not enough free space", "espacio insuficiente"]) {
        ("disk", "No hay espacio suficiente en el disco. Libera espacio y pulsa «Reintentar».")
    } else if has(&["no match for argument", "unable to locate package", "target not found", "not found in package names", "no package"]) {
        (
            "package",
            "Tu distribución no encontró alguno de los paquetes. Instálalo manualmente con el comando que muestra el diagnóstico.",
        )
    } else {
        (
            "unknown",
            "El paso falló. Revisa el detalle técnico de abajo y pulsa «Reintentar»; si se repite, comparte ese texto al reportar el problema.",
        )
    }
}

fn result_json(id: &str, status: &str, output: String, error: String) -> Value {
    let mut value = json!({
        "id": id,
        "status": status,
        "output": output,
        "error": error,
    });
    if status == "failed" {
        let (reason, hint) = classify_failure(&format!("{}\n{}", error, output));
        value["reason"] = json!(reason);
        value["hint"] = json!(hint);
    }
    value
}

/// Ejecuta un plan con un runner inyectable.
///
/// `runner` recibe el comando como array y las variables de entorno. No hay
/// shell ni concatenación de argumentos. Las acciones `manual` siempre se
/// saltan.
pub fn execute_with<F>(
    plan: &RepairPlan,
    prefix: &Path,
    pkexec_present: bool,
    is_root: bool,
    mut runner: F,
) -> Value
where
    F: FnMut(&[String], &[(String, String)]) -> Result<CommandOutcome, String>,
{
    let mut results = Vec::new();
    let mut any_failed = false;
    let mut wine_available = plan
        .actions
        .iter()
        .find(|action| action.kind == ActionKind::WinePrefix)
        .map(|action| action.available)
        .unwrap_or(false);
    let mut winetricks_available = plan
        .actions
        .iter()
        .find(|action| action.kind == ActionKind::Winetricks)
        .map(|action| action.available)
        .unwrap_or(false);

    let total = plan.actions.len();
    for (index, action) in plan.actions.iter().enumerate() {
        // Progreso para la GUI (stderr; stdout queda para el JSON final).
        eprintln!(
            "{} {}",
            REPAIR_STEP_MARKER,
            json!({ "index": index + 1, "total": total, "id": action.id, "label": action.label })
        );
        let (status, output, error) = match action.kind {
            ActionKind::Manual => {
                let note = action
                    .note
                    .clone()
                    .unwrap_or_else(|| "Acción manual; no se ejecuta automáticamente.".to_string());
                ("skipped", note, String::new())
            }
            ActionKind::Packages => {
                if !(pkexec_present || is_root) {
                    (
                        "failed",
                        String::new(),
                        "Se necesita pkexec/polkit para pedir permiso de administrador."
                            .to_string(),
                    )
                } else if action.command.is_empty() {
                    (
                        "failed",
                        String::new(),
                        "No hay un comando de instalación válido para este gestor.".to_string(),
                    )
                } else {
                    let mut command = action.command.clone();
                    if is_root {
                        while command.first().map(|arg| arg == "pkexec").unwrap_or(false) {
                            command.remove(0);
                        }
                    }

                    if command.first().map(|arg| arg == "pkexec").unwrap_or(false)
                        && !pkexec_present
                    {
                        (
                            "failed",
                            String::new(),
                            "Se necesita pkexec/polkit para pedir permiso de administrador."
                                .to_string(),
                        )
                    } else {
                        match runner(&command, &[]) {
                            Ok(outcome) if outcome.success => {
                                ("ok", output_text(&outcome), String::new())
                            }
                            Ok(outcome) => {
                                ("failed", output_text(&outcome), failure_text(&outcome))
                            }
                            Err(e) => ("failed", String::new(), e),
                        }
                    }
                }
            }
            ActionKind::WinePrefix => {
                if !wine_available {
                    (
                        "skipped",
                        String::new(),
                        "Wine no está instalado; se omite la preparación del prefijo.".to_string(),
                    )
                } else {
                    let envs = prefix_envs(prefix);
                    match runner(&action.command, &envs) {
                        Ok(outcome) if outcome.success => {
                            // wineboot vuelve antes de que el servidor termine
                            // de escribir el registro: se espera a que acabe.
                            let wineserver = crate::runner::find_wineserver_bin()
                                .to_string_lossy()
                                .to_string();
                            let _ = runner(&[wineserver, "-w".to_string()], &envs);
                            if prefix_ready(prefix) {
                                ("ok", output_text(&outcome), String::new())
                            } else {
                                (
                                    "failed",
                                    output_text(&outcome),
                                    "wineboot terminó pero el prefijo no quedó creado.".to_string(),
                                )
                            }
                        }
                        Ok(outcome) => ("failed", output_text(&outcome), failure_text(&outcome)),
                        Err(e) => ("failed", String::new(), e),
                    }
                }
            }
            ActionKind::Winetricks => {
                if !winetricks_available {
                    (
                        "skipped",
                        String::new(),
                        "Winetricks no está disponible; se omite este paso.".to_string(),
                    )
                } else if action.command.is_empty() {
                    (
                        "failed",
                        String::new(),
                        "No hay un comando válido para instalar D3DX11.".to_string(),
                    )
                } else {
                    let envs = vec![
                        (
                            "WINEPREFIX".to_string(),
                            prefix.to_string_lossy().to_string(),
                        ),
                        ("WINEDEBUG".to_string(), "-all".to_string()),
                    ];
                    match runner(&action.command, &envs) {
                        Ok(outcome) if outcome.success => {
                            ("ok", output_text(&outcome), String::new())
                        }
                        Ok(outcome) => ("failed", output_text(&outcome), failure_text(&outcome)),
                        Err(e) => ("failed", String::new(), e),
                    }
                }
            }
        };

        if status == "ok"
            && action.kind == ActionKind::Packages
            && action.packages.iter().any(|pkg| pkg == "winetricks")
        {
            winetricks_available = true;
        }
        if status == "ok"
            && action.kind == ActionKind::Packages
            && action.packages.iter().any(|pkg| pkg == "wine")
        {
            wine_available = true;
        }

        if status == "failed" {
            any_failed = true;
        }

        results.push(result_json(&action.id, status, output, error));
    }

    json!({
        "success": !any_failed,
        "results": results,
        "plan": plan.to_json(),
    })
}

fn system_runner(command: &[String], envs: &[(String, String)]) -> Result<CommandOutcome, String> {
    let Some(program) = command.first() else {
        return Err("Comando vacío".to_string());
    };
    let mut process = Command::new(program);
    process.args(&command[1..]);
    for (key, value) in envs {
        process.env(key, value);
    }
    let output = process
        .output()
        .map_err(|e| format!("No se pudo ejecutar {}: {}", program, e))?;
    Ok(CommandOutcome {
        success: output.status.success(),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

/// Punto de entrada de `cli repair --apply`.
pub fn apply(project_root: &Path) -> Result<Value, String> {
    let snapshot = snapshot(project_root);
    let mut plan = build_plan(
        &snapshot.distro,
        &snapshot.checks,
        snapshot.d3dx11_present,
        snapshot.pkexec_present,
        snapshot.is_root,
    );
    add_vulkan32_action(
        &mut plan,
        &snapshot.distro.package_manager,
        snapshot.gpu_group,
        snapshot.vulkan32_ok,
        snapshot.pkexec_present,
        snapshot.is_root,
    );
    add_prefix_action(&mut plan, &snapshot.checks, prefix_ready(&snapshot.prefix));
    add_dxvk_action(
        &mut plan,
        &snapshot.checks,
        crate::runner::prefix_has_dxvk(&snapshot.prefix),
    );
    Ok(execute_with(
        &plan,
        &snapshot.prefix,
        snapshot.pkexec_present,
        snapshot.is_root,
        system_runner,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distro(manager: &str) -> DistroInfo {
        DistroInfo {
            id: "test".to_string(),
            name: "Test Linux".to_string(),
            package_manager: manager.to_string(),
        }
    }

    fn check(id: &str, present: bool) -> Check {
        Check {
            id: id.to_string(),
            label: id.to_string(),
            required: true,
            present,
            detail: String::new(),
            fix: String::new(),
        }
    }

    fn all_present() -> Vec<Check> {
        vec![
            check("wine", true),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ]
    }

    fn action<'a>(plan: &'a RepairPlan, id: &str) -> &'a RepairAction {
        plan.actions
            .iter()
            .find(|action| action.id == id)
            .unwrap_or_else(|| panic!("falta la acción {id}"))
    }

    fn fake_success(
        command: &[String],
        _envs: &[(String, String)],
    ) -> Result<CommandOutcome, String> {
        Ok(CommandOutcome {
            success: true,
            code: Some(0),
            stdout: format!("ok {}", command.join(" ")),
            stderr: String::new(),
        })
    }

    #[test]
    fn test_plan_sin_dependencias_faltantes_esta_vacio() {
        let plan = build_plan(&distro("dnf"), &all_present(), true, true, false);
        assert!(plan.actions.is_empty());
    }

    #[test]
    fn test_plan_con_winetricks_y_cabextract_faltantes() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", false),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, true, true, false);
        let packages = action(&plan, "install_packages");

        assert_eq!(packages.kind, ActionKind::Packages);
        assert!(packages.needed);
        assert!(packages.available);
        assert!(packages.requires_root);
        assert!(packages.needs_network);
        assert_eq!(packages.packages, vec!["winetricks", "cabextract"]);
        assert_eq!(
            packages.command,
            vec![
                "pkexec",
                "dnf",
                "install",
                "-y",
                "--refresh",
                "--setopt=skip_if_unavailable=True",
                "winetricks",
                "cabextract"
            ]
        );
    }

    #[test]
    fn test_plan_con_d3dx11_faltante() {
        let plan = build_plan(&distro("dnf"), &all_present(), false, true, false);
        let d3dx11 = action(&plan, "d3dx11");

        assert_eq!(d3dx11.kind, ActionKind::Winetricks);
        assert!(d3dx11.needed);
        assert!(d3dx11.available);
        assert!(!d3dx11.requires_root);
        assert!(d3dx11.needs_network);
        assert_eq!(d3dx11.command, vec!["winetricks", "-q", "d3dx11_43"]);
        assert!(d3dx11.note.is_none());
    }

    #[test]
    fn test_plan_sin_pkexec_marca_paquetes_no_disponibles() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("apt-get"), &checks, true, false, false);
        let packages = action(&plan, "install_packages");

        assert!(!packages.available);
        assert!(packages
            .note
            .as_deref()
            .unwrap_or("")
            .contains("pkexec/polkit"));
        assert!(packages
            .note
            .as_deref()
            .unwrap_or("")
            .contains("apt-get update"));
    }

    #[test]
    fn test_plan_d3dx11_avisa_que_winetricks_se_instalara_despues() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("pacman"), &checks, false, true, false);
        let d3dx11 = action(&plan, "d3dx11");

        assert!(!d3dx11.available);
        assert!(d3dx11
            .note
            .as_deref()
            .unwrap_or("")
            .contains("se instalará"));
    }

    #[test]
    fn test_comandos_sin_shell_ni_metacaracteres() {
        let checks = vec![
            check("wine", false),
            check("winetricks", false),
            check("cabextract", false),
            check("retroarch", false),
            check("np2kai_core", false),
        ];
        let plan = build_plan(&distro("dnf"), &checks, false, true, false);

        assert!(!plan.actions.is_empty());
        for action in &plan.actions {
            assert!(!action.command.is_empty() || action.kind == ActionKind::Manual);
            for arg in &action.command {
                assert_ne!(arg, "sh");
                assert_ne!(arg, "bash");
                assert_ne!(arg, "sudo");
                assert_ne!(arg, "-c");
                assert!(
                    !arg.contains(';')
                        && !arg.contains('|')
                        && !arg.contains('&')
                        && !arg.contains('$')
                        && !arg.contains('`')
                        && !arg.contains('>')
                        && !arg.contains('<'),
                    "argumento con metacaracteres: {arg}"
                );
            }
        }
    }

    #[test]
    fn test_ejecutor_fake_exito_recalcula_winetricks() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", false),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, false, true, false);
        let mut calls: Vec<(Vec<String>, Vec<(String, String)>)> = Vec::new();

        let report = execute_with(
            &plan,
            Path::new("/tmp/pfx"),
            true,
            false,
            |command, envs| {
                calls.push((command.to_vec(), envs.to_vec()));
                fake_success(command, envs)
            },
        );

        assert_eq!(report["success"], true);
        assert_eq!(report["results"][0]["id"], "install_packages");
        assert_eq!(report["results"][0]["status"], "ok");
        assert_eq!(report["results"][1]["id"], "d3dx11");
        assert_eq!(report["results"][1]["status"], "ok");
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls[1].1,
            vec![
                ("WINEPREFIX".to_string(), "/tmp/pfx".to_string()),
                ("WINEDEBUG".to_string(), "-all".to_string())
            ]
        );
        assert_eq!(
            calls[1].0,
            vec!["winetricks", "-q", "d3dx11_43"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_ejecutor_fake_fallo_paquetes_marca_failed() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, false, true, false);

        let report = execute_with(
            &plan,
            Path::new("/tmp/pfx"),
            true,
            false,
            |_command, _envs| {
                Ok(CommandOutcome {
                    success: false,
                    code: Some(1),
                    stdout: String::new(),
                    stderr: "boom".to_string(),
                })
            },
        );

        assert_eq!(report["success"], false);
        assert_eq!(report["results"][0]["status"], "failed");
        assert_eq!(report["results"][0]["error"], "boom");
        assert_eq!(report["results"][1]["id"], "d3dx11");
        assert_eq!(report["results"][1]["status"], "skipped");
    }

    #[test]
    fn test_ejecutor_sin_pkexec_ni_root_no_lanza_procesos() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, false, false, false);

        let report = execute_with(
            &plan,
            Path::new("/tmp/pfx"),
            false,
            false,
            |_command, _envs| panic!("no debe ejecutarse ningún proceso sin pkexec/root"),
        );

        assert_eq!(report["success"], false);
        assert_eq!(report["results"][0]["status"], "failed");
        assert!(report["results"][0]["error"]
            .as_str()
            .unwrap_or("")
            .contains("pkexec/polkit"));
        assert_eq!(report["results"][1]["status"], "skipped");
    }

    #[test]
    fn test_clasifica_fallos_frecuentes() {
        let cases = [
            ("Error executing command as another user: Request dismissed", "cancelled"),
            ("El comando terminó con código 126", "cancelled"),
            ("Librepo error: Cannot download Packages/m/x.rpm: All mirrors were tried", "network"),
            ("Curl error (6): Could not resolve host: mirrors.fedoraproject.org", "network"),
            ("E: Could not get lock /var/lib/dpkg/lock-frontend", "busy"),
            ("No space left on device", "disk"),
            ("No match for argument: gamescope", "package"),
            ("algo raro", "unknown"),
        ];
        for (text, expected) in cases {
            assert_eq!(classify_failure(text).0, expected, "{text}");
        }
    }

    #[test]
    fn test_resultado_fallido_incluye_motivo() {
        let v = result_json("install_packages", "failed", String::new(), "Request dismissed".into());
        assert_eq!(v["reason"], "cancelled");
        assert!(v["hint"].as_str().unwrap().contains("Reintentar"));
        let ok = result_json("d3dx11", "ok", String::new(), String::new());
        assert!(ok.get("reason").is_none());
    }

    #[test]
    fn test_vulkan32_paquetes_por_gestor_y_gpu() {
        assert_eq!(
            vulkan32_packages("dnf", Some("amd")).unwrap(),
            vec!["vulkan-loader.i686", "mesa-vulkan-drivers.i686"]
        );
        assert_eq!(
            vulkan32_packages("apt-get", None).unwrap(),
            vec!["libvulkan1:i386", "mesa-vulkan-drivers:i386"]
        );
        assert_eq!(
            vulkan32_packages("pacman", Some("intel")).unwrap(),
            vec!["lib32-vulkan-icd-loader", "lib32-vulkan-intel"]
        );
        assert_eq!(vulkan32_packages("apt-get", Some("nvidia")), None);
        assert_eq!(vulkan32_packages("pacman", None), None);
        assert_eq!(vulkan32_packages("unknown", Some("amd")), None);
    }

    #[test]
    fn test_vulkan32_accion_y_posicion() {
        let dist = distro("dnf");
        let all_ok: Vec<Check> = ["wine", "winetricks", "cabextract"].iter().map(|id| check(id, true)).collect();

        // Ya instalado: nada que hacer.
        let mut plan = build_plan(&dist, &all_ok, true, true, false);
        add_vulkan32_action(&mut plan, "dnf", Some("amd"), true, true, false);
        assert!(plan.actions.iter().all(|a| a.id != "vulkan32"));

        // Falta: acción de paquetes con pkexec, antes de DXVK.
        let mut plan = build_plan(&dist, &all_ok, true, true, false);
        add_vulkan32_action(&mut plan, "dnf", Some("amd"), false, true, false);
        add_dxvk_action(&mut plan, &all_ok, false);
        let ids: Vec<&str> = plan.actions.iter().map(|a| a.id.as_str()).collect();
        let v = ids.iter().position(|i| *i == "vulkan32").unwrap();
        assert!(v < ids.iter().position(|i| *i == "dxvk").unwrap(), "{ids:?}");
        let action = &plan.actions[v];
        assert_eq!(action.kind, ActionKind::Packages);
        assert!(action.available);
        assert_eq!(
            action.command,
            ["pkexec", "dnf", "install", "-y", "--refresh", "--setopt=skip_if_unavailable=True", "vulkan-loader.i686", "mesa-vulkan-drivers.i686"]
        );

        // Sin pkexec ni root: se muestra pero no se puede ejecutar.
        let mut plan = build_plan(&dist, &all_ok, true, false, false);
        add_vulkan32_action(&mut plan, "dnf", Some("amd"), false, false, false);
        assert!(!plan.actions.iter().find(|a| a.id == "vulkan32").unwrap().available);

        // Sin nombre fiable: acción manual con instrucciones.
        let mut plan = build_plan(&distro("apt-get"), &all_ok, true, true, false);
        add_vulkan32_action(&mut plan, "apt-get", Some("nvidia"), false, true, false);
        let manual = plan.actions.iter().find(|a| a.id == "vulkan32").unwrap();
        assert_eq!(manual.kind, ActionKind::Manual);
        assert!(manual.command.is_empty());
        assert!(manual.note.as_deref().unwrap().contains("i386"));
    }

    #[test]
    fn test_dxvk_tras_d3dx11_y_antes_de_manuales() {
        let checks = vec![
            check("wine", true),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", false),
        ];
        let mut plan = build_plan(&distro("dnf"), &checks, false, true, false);
        add_prefix_action(&mut plan, &checks, false);
        add_dxvk_action(&mut plan, &checks, false);
        let ids: Vec<&str> = plan.actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["wine_prefix", "d3dx11", "dxvk", "np2kai"]);
        let dxvk = &plan.actions[2];
        assert!(dxvk.available);
        assert_eq!(dxvk.command, vec!["winetricks", "-q", "dxvk"]);

        let mut ready = build_plan(&distro("dnf"), &checks, true, true, false);
        add_dxvk_action(&mut ready, &checks, true);
        assert!(!ready.actions.iter().any(|a| a.id == "dxvk"));
    }

    #[test]
    fn test_prefijo_listo_no_agrega_accion() {
        let checks = all_present();
        let mut plan = build_plan(&distro("dnf"), &checks, true, true, false);
        add_prefix_action(&mut plan, &checks, true);
        assert!(!plan.actions.iter().any(|a| a.id == "wine_prefix"));
    }

    #[test]
    fn test_prefijo_va_tras_paquetes_y_antes_de_d3dx11() {
        let checks = vec![
            check("wine", false),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let mut plan = build_plan(&distro("dnf"), &checks, false, true, false);
        add_prefix_action(&mut plan, &checks, false);
        let ids: Vec<&str> = plan.actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["install_packages", "wine_prefix", "d3dx11"]);

        let prefix_action = &plan.actions[1];
        assert!(!prefix_action.available, "sin Wine todavía no está disponible");
        assert!(prefix_action.note.as_deref().unwrap_or("").contains("se instalará"));
        assert_eq!(prefix_action.command[1..], ["wineboot", "--init"]);
    }

    #[test]
    fn test_prefijo_se_ejecuta_tras_instalar_wine_y_sin_pantalla() {
        let checks = vec![
            check("wine", false),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let mut plan = build_plan(&distro("dnf"), &checks, true, true, true);
        add_prefix_action(&mut plan, &checks, false);

        let prefix = std::env::temp_dir().join(format!("repair-pfx-{}", std::process::id()));
        std::fs::create_dir_all(&prefix).unwrap();
        let mut calls: Vec<(Vec<String>, Vec<(String, String)>)> = Vec::new();
        let report = execute_with(&plan, &prefix, false, true, |command, envs| {
            calls.push((command.to_vec(), envs.to_vec()));
            if command.iter().any(|a| a == "wineboot") {
                std::fs::write(prefix.join("system.reg"), "").unwrap();
            }
            fake_success(command, envs)
        });

        assert_eq!(report["success"], true);
        assert_eq!(report["results"][1]["id"], "wine_prefix");
        assert_eq!(report["results"][1]["status"], "ok");
        let (wineboot, envs) = &calls[1];
        assert!(wineboot.iter().any(|a| a == "wineboot"));
        let env = |k: &str| envs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        assert_eq!(env("DISPLAY"), Some(""));
        assert_eq!(env("WINEDLLOVERRIDES"), Some("mscoree,mshtml="));
        assert!(calls[2].0.iter().any(|a| a == "-w"), "espera a wineserver -w");
        let _ = std::fs::remove_dir_all(&prefix);
    }

    #[test]
    fn test_prefijo_se_omite_si_wine_no_se_instalo() {
        let checks = vec![
            check("wine", false),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let mut plan = build_plan(&distro("dnf"), &checks, true, true, true);
        add_prefix_action(&mut plan, &checks, false);
        let report = execute_with(&plan, Path::new("/tmp/no-pfx"), false, true, |command, _| {
            Ok(CommandOutcome {
                success: false,
                code: Some(1),
                stdout: String::new(),
                stderr: format!("fallo {}", command.join(" ")),
            })
        });
        assert_eq!(report["results"][1]["id"], "wine_prefix");
        assert_eq!(report["results"][1]["status"], "skipped");
    }

    #[test]
    fn test_recomendadas_se_instalan_con_el_gestor() {
        let mut checks = vec![
            check("wine", true),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", false),
            check("np2kai_core", true),
        ];
        checks.push(Check { id: "gamescope".to_string(), required: false, ..check("gamescope", false) });
        let plan = build_plan(&distro("dnf"), &checks, true, true, false);

        let install = plan.actions.iter().find(|a| a.id == "install_packages").unwrap();
        assert!(install.available);
        assert_eq!(install.packages, vec!["gamescope", "retroarch"]);
        assert_eq!(install.command[..4], ["pkexec", "dnf", "install", "-y"]);
        assert!(!plan.actions.iter().any(|a| a.id == "retroarch"));
    }

    #[test]
    fn test_recomendada_sin_check_no_se_instala() {
        let checks = vec![
            check("wine", true),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, true, true, false);
        assert!(plan.actions.is_empty());
    }

    #[test]
    fn test_apply_no_ejecuta_acciones_manuales() {
        let checks = vec![
            check("wine", true),
            check("winetricks", true),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", false),
        ];
        let plan = build_plan(&distro("dnf"), &checks, true, true, false);
        let mut calls = 0usize;

        let report = execute_with(
            &plan,
            Path::new("/tmp/pfx"),
            true,
            false,
            |command, envs| {
                calls += 1;
                fake_success(command, envs)
            },
        );

        assert_eq!(report["success"], true);
        assert_eq!(calls, 0);
        for result in report["results"].as_array().unwrap() {
            assert_eq!(result["status"], "skipped");
        }
        // RetroArch es recomendada (va en install_packages); aquí solo
        // queda la acción manual del core np2kai.
        assert_eq!(report["results"].as_array().unwrap().len(), 1);
        assert_eq!(report["results"][0]["id"], "np2kai");
    }

    #[test]
    fn test_ejecutor_root_omite_pkexec() {
        let checks = vec![
            check("wine", true),
            check("winetricks", false),
            check("cabextract", true),
            check("retroarch", true),
            check("np2kai_core", true),
        ];
        let plan = build_plan(&distro("dnf"), &checks, true, false, true);
        let mut first_command: Option<Vec<String>> = None;

        let report = execute_with(
            &plan,
            Path::new("/tmp/pfx"),
            false,
            true,
            |command, envs| {
                if first_command.is_none() {
                    first_command = Some(command.to_vec());
                }
                fake_success(command, envs)
            },
        );

        assert_eq!(report["success"], true);
        assert_eq!(
            first_command.unwrap(),
            vec![
                "dnf",
                "install",
                "-y",
                "--refresh",
                "--setopt=skip_if_unavailable=True",
                "winetricks"
            ]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );
    }
}
