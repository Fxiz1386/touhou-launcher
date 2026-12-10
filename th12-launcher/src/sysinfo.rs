//! Información del sistema para diagnosticar problemas de jugadores
//! (`cli sysinfo` y el paquete de `cli export-logs`).
//!
//! Todo es de solo lectura y tolerante a fallos: cada sonda devuelve `None`
//! si no puede averiguar algo, y los comandos externos tienen tiempo límite
//! para que un `vulkaninfo` colgado nunca bloquee al launcher. Los parsers y
//! las reglas de avisos son funciones puras con tests.

use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PROBE_TIMEOUT: Duration = Duration::from_secs(4);

/// Ejecuta un comando con tiempo límite; devuelve stdout (o stderr si stdout
/// está vacío, p. ej. `gamescope --version`). `None` si no existe o se pasa.
pub fn run_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let (Some(mut out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) else {
        // Sin tuberías no se puede leer: no dejar el proceso huérfano.
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let out_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    let text = if stdout.trim().is_empty() { stderr } else { stdout };
    Some(text)
}

fn probe(program: &str, args: &[&str]) -> Option<String> {
    run_with_timeout(program, args, PROBE_TIMEOUT)
}

// ---------------------------------------------------------------- parsers

/// `MemTotal` de `/proc/meminfo`, en kB.
pub fn parse_meminfo_total_kb(content: &str) -> Option<u64> {
    content
        .lines()
        .find(|l| l.starts_with("MemTotal:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Modelo de CPU e hilos lógicos de `/proc/cpuinfo`.
pub fn parse_cpuinfo(content: &str) -> (Option<String>, usize) {
    let model = content
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string());
    let threads = content.lines().filter(|l| l.starts_with("processor")).count();
    (model, threads)
}

#[derive(Debug, Clone, PartialEq)]
pub struct VulkanGpu {
    pub name: String,
    pub driver: String,
    pub driver_info: String,
    pub api_version: String,
    /// Rasterizador por software (llvmpipe): no cuenta como GPU real.
    pub software: bool,
}

/// GPUs de `vulkaninfo --summary` (bloques `GPU0:`, `GPU1:`…).
pub fn parse_vulkan_summary(content: &str) -> Vec<VulkanGpu> {
    let mut gpus = Vec::new();
    let mut current: Option<VulkanGpu> = None;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with("GPU") && t.ends_with(':') {
            if let Some(g) = current.take() {
                gpus.push(g);
            }
            current = Some(VulkanGpu {
                name: String::new(),
                driver: String::new(),
                driver_info: String::new(),
                api_version: String::new(),
                software: false,
            });
            continue;
        }
        let (Some(g), Some((k, v))) = (current.as_mut(), t.split_once('=')) else {
            continue;
        };
        let v = v.trim().to_string();
        match k.trim() {
            "deviceName" => g.name = v,
            "driverName" => g.driver = v,
            "driverInfo" => g.driver_info = v,
            "apiVersion" => g.api_version = v,
            "deviceType" => g.software = v.contains("CPU"),
            _ => {}
        }
    }
    gpus.extend(current);
    gpus
}

pub fn vendor_name(vendor_hex: &str) -> &'static str {
    match vendor_hex.trim().to_ascii_lowercase().as_str() {
        "0x1002" => "AMD",
        "0x10de" => "NVIDIA",
        "0x8086" => "Intel",
        _ => "Otro",
    }
}

/// `library_path` de un manifiesto ICD de Vulkan.
pub fn parse_icd_library(json_text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json_text).ok()?;
    v.get("ICD")?.get("library_path")?.as_str().map(str::to_string)
}

/// Espacio libre (kB) de la última línea de `df -Pk`.
pub fn parse_df_available_kb(content: &str) -> Option<u64> {
    content.lines().last()?.split_whitespace().nth(3)?.parse().ok()
}

/// Servidor de audio de `pactl info`.
pub fn parse_pactl_server(content: &str) -> Option<String> {
    content
        .lines()
        .find_map(|l| l.strip_prefix("Server Name:"))
        .map(|v| v.trim().to_string())
}

/// Número de `gamescope --version` («gamescope version 3.16.1 (gcc …)»).
/// Algunas distros compilan sin número: entonces `None`.
pub fn parse_gamescope_version(text: &str) -> Option<String> {
    let line = text.lines().find(|l| l.contains("gamescope version"))?;
    let rest = line.split("gamescope version").nth(1)?.trim();
    let first = rest.split_whitespace().next()?;
    first
        .trim_start_matches('v')
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| first.to_string())
}

/// Arquitectura del prefijo (`#arch=win64` en `system.reg`).
pub fn parse_prefix_arch(system_reg: &str) -> Option<String> {
    system_reg
        .lines()
        .find_map(|l| l.strip_prefix("#arch="))
        .map(|v| v.trim().to_string())
}

/// Clase ELF de un binario: 1 = 32 bits, 2 = 64 bits.
pub fn elf_class(path: &Path) -> Option<u8> {
    let mut f = fs::File::open(path).ok()?;
    let mut head = [0u8; 5];
    f.read_exact(&mut head).ok()?;
    (head[..4] == [0x7f, b'E', b'L', b'F']).then_some(head[4])
}

// ------------------------------------------------------------- 32 bits

/// Carpetas donde las distros dejan bibliotecas de 32 bits. `/usr/lib` solo
/// es de 32 bits en distros con `/usr/lib64` (Fedora, openSUSE); en Arch y
/// Debian es de 64, así que siempre se confirma con la clase ELF.
const LIB32_DIRS: &[&str] = &["/usr/lib/i386-linux-gnu", "/usr/lib32", "/usr/lib"];

fn find_lib32(name: &str) -> Option<PathBuf> {
    LIB32_DIRS
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| elf_class(p) == Some(1))
}

/// ¿Hay cargador de Vulkan de 32 bits y un driver (ICD) de 32 bits real?
/// Sin esto DXVK no puede arrancar en ningún Touhou (todos son de 32 bits).
pub fn vulkan32_status() -> Value {
    let loader = find_lib32("libvulkan.so.1");
    let mut drivers = Vec::new();
    for dir in ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"] {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let Ok(text) = fs::read_to_string(entry.path()) else { continue };
            let Some(lib) = parse_icd_library(&text) else { continue };
            let lib_path = if lib.starts_with('/') {
                Some(PathBuf::from(&lib))
            } else {
                find_lib32(&lib)
            };
            if lib_path.as_deref().and_then(elf_class) == Some(1) {
                drivers.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    drivers.sort();
    // Lo que cuenta es el driver de 32 bits de la GPU real (no llvmpipe ni
    // los de otros fabricantes que Mesa instala a la vez).
    let wanted: Vec<&str> = drm_gpus()
        .iter()
        .filter_map(|g| g["kernel_driver"].as_str().and_then(icd_prefix_for_kernel_driver))
        .collect();
    let for_gpu: Vec<String> = drivers
        .iter()
        .filter(|d| wanted.iter().any(|w| d.starts_with(w)))
        .cloned()
        .collect();
    let ok = loader.is_some() && if wanted.is_empty() { !drivers.is_empty() } else { !for_gpu.is_empty() };
    json!({
        "loader": loader.is_some(),
        "drivers_for_gpu": for_gpu,
        "ok": ok,
    })
}

/// Resuelve un binario sin ruta (p. ej. `wine`) contra el PATH.
fn resolve_in_path(bin: &Path) -> Option<PathBuf> {
    if bin.components().count() > 1 {
        return fs::canonicalize(bin).ok();
    }
    env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|d| Path::new(d).join(bin))
        .find(|p| p.is_file())
        .and_then(|p| fs::canonicalize(p).ok())
}

/// Carpetas `i386-windows` candidatas bajo `base`: `base/wine/…` y cualquier
/// `base/wine*/…` (Fedora WoW64: `/usr/lib64/wine-wow64/wine/i386-windows`).
pub fn wine_i386_candidates(base: &Path) -> Vec<PathBuf> {
    let mut out = vec![base.join("wine/i386-windows"), base.join("i386-windows")];
    if let Ok(rd) = fs::read_dir(base) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("wine") {
                out.push(e.path().join("i386-windows"));
                out.push(e.path().join("wine/i386-windows"));
            }
        }
    }
    out
}

/// ¿Wine puede ejecutar programas de 32 bits? (DLL `i386-windows`).
pub fn wine_has_32bit(wine_bin: &Path) -> bool {
    let mut bases: Vec<PathBuf> = [
        "/usr/lib",
        "/usr/lib64",
        "/usr/lib32",
        "/usr/lib/i386-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    // Wine empaquetado (AppImage, /opt/wine-*): relativo al binario real.
    if let Some(root) = resolve_in_path(wine_bin).and_then(|p| p.parent()?.parent().map(Path::to_path_buf)) {
        bases.push(root.join("lib"));
        bases.push(root.join("lib64"));
    }
    bases
        .iter()
        .flat_map(|b| wine_i386_candidates(b))
        .any(|d| d.join("kernel32.dll").exists())
}

/// Familia de driver de la GPU para elegir paquetes de 32 bits.
pub fn gpu_driver_group(kernel_driver: &str) -> Option<&'static str> {
    match kernel_driver {
        "amdgpu" | "radeon" => Some("amd"),
        "i915" | "xe" => Some("intel"),
        "nouveau" => Some("nouveau"),
        "nvidia" => Some("nvidia"),
        _ => None,
    }
}

/// Familia de la primera GPU con driver conocido.
pub fn primary_gpu_group() -> Option<&'static str> {
    drm_gpus()
        .iter()
        .find_map(|g| g["kernel_driver"].as_str().and_then(gpu_driver_group))
}

/// Prefijo del manifiesto ICD que corresponde al driver del kernel de la GPU.
pub fn icd_prefix_for_kernel_driver(driver: &str) -> Option<&'static str> {
    match driver {
        "amdgpu" | "radeon" => Some("radeon_icd"),
        "i915" | "xe" => Some("intel"),
        "nouveau" => Some("nouveau_icd"),
        "nvidia" => Some("nvidia"),
        _ => None,
    }
}

// ---------------------------------------------------------------- avisos

/// Hechos del sistema que deciden los avisos (separados para poder probarlos).
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub wine_found: bool,
    pub wine_32bit: bool,
    pub vulkan_gpu: bool,
    pub vulkan32_ok: Option<bool>,
    pub prefix_exists: bool,
    pub dxvk: bool,
    pub gamescope: bool,
    pub free_gb: Option<f64>,
}

/// Avisos ordenados por gravedad: `error` impide jugar, `warn` degrada.
pub fn warnings(f: &Facts) -> Vec<Value> {
    let mut out = Vec::new();
    let mut push = |level: &str, message: &str| out.push(json!({ "level": level, "message": message }));
    if !f.wine_found {
        push("error", "Wine no está instalado: ningún juego de Windows puede arrancar.");
    } else if !f.wine_32bit {
        push("error", "Wine no tiene soporte de 32 bits y todos los Touhou son de 32 bits. Instala la parte de 32 bits de Wine (en Debian/Ubuntu: wine32:i386).");
    }
    if !f.vulkan_gpu {
        push("warn", "No se detectó una GPU con Vulkan (o falta vulkaninfo): DXVK no podrá usarse y los juegos irán por OpenGL.");
    }
    if f.vulkan32_ok == Some(false) {
        push("warn", "Falta el driver Vulkan de 32 bits: DXVK no arranca en los juegos de 32 bits y caen a WineD3D (bajones de FPS). Usa «Reparar» en Sistema para instalarlo.");
    }
    if f.prefix_exists && !f.dxvk {
        push("warn", "El prefijo no tiene DXVK de 32 bits: los juegos usan WineD3D (OpenGL), más lento. Usa «Reparar» en Sistema.");
    }
    if let Some(gb) = f.free_gb {
        if gb < 2.0 {
            push("warn", "Queda menos de 2 GB libres en el disco de datos del launcher.");
        }
    }
    if !f.gamescope {
        push("info", "Gamescope no está instalado: la pantalla completa usa el modo ventana del escritorio.");
    }
    out
}

// --------------------------------------------------------------- recogida

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

pub fn drm_gpus() -> Vec<Value> {
    let mut gpus = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/drm") else { return gpus };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("card") && !n.contains('-'))
        .collect();
    names.sort();
    for name in names {
        let dev = Path::new("/sys/class/drm").join(&name).join("device");
        let vendor = fs::read_to_string(dev.join("vendor")).unwrap_or_default();
        let driver = fs::read_link(dev.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_default();
        gpus.push(json!({ "card": name, "vendor": vendor_name(&vendor), "kernel_driver": driver }));
    }
    gpus
}

/// Recoge toda la información. `root` es la carpeta de datos del launcher.
pub fn collect(root: &Path) -> Value {
    let (os_id, os_name) = crate::doctor::parse_os_release(&read("/etc/os-release"));
    let (cpu_model, threads) = parse_cpuinfo(&read("/proc/cpuinfo"));
    let ram_gb = parse_meminfo_total_kb(&read("/proc/meminfo")).map(|kb| (kb as f64 / 1_048_576.0 * 10.0).round() / 10.0);

    let vulkan_raw = probe("vulkaninfo", &["--summary"]);
    let vulkan_gpus = vulkan_raw.as_deref().map(parse_vulkan_summary).unwrap_or_default();
    let real_gpus: Vec<&VulkanGpu> = vulkan_gpus.iter().filter(|g| !g.software).collect();
    let vulkan32 = vulkan32_status();

    let wine_bin = crate::runner::find_wine_bin();
    let wine_version = probe(&wine_bin.to_string_lossy(), &["--version"]).map(|v| v.trim().to_string());
    let wine_found = wine_version.as_deref().is_some_and(|v| v.starts_with("wine"));
    let wine_32bit = wine_found && wine_has_32bit(&wine_bin);

    let pfx = crate::doctor::resolve_prefix(root);
    let prefix_exists = pfx.join("system.reg").exists();
    let dxvk = crate::runner::prefix_has_dxvk(&pfx);
    let arch = parse_prefix_arch(&fs::read_to_string(pfx.join("system.reg")).unwrap_or_default());

    let gamescope = crate::runner::find_gamescope_bin();
    let gamescope_version = gamescope
        .as_ref()
        .and_then(|p| probe(&p.to_string_lossy(), &["--version"]))
        .and_then(|t| parse_gamescope_version(&t));
    let free_gb = probe("df", &["-Pk", &root.to_string_lossy()])
        .as_deref()
        .and_then(parse_df_available_kb)
        .map(|kb| (kb as f64 / 1_048_576.0 * 10.0).round() / 10.0);
    let audio = probe("pactl", &["info"]).as_deref().and_then(parse_pactl_server);

    let facts = Facts {
        wine_found,
        wine_32bit,
        vulkan_gpu: !real_gpus.is_empty(),
        vulkan32_ok: vulkan32.get("ok").and_then(Value::as_bool),
        prefix_exists,
        dxvk,
        gamescope: gamescope.is_some(),
        free_gb,
    };
    let redact = |p: &Path| crate::doctor::redact_path(p, None);

    json!({
        "success": true,
        "launcher": {
            "version": env::var("TOUHOU_APP_VERSION").unwrap_or_else(|_| "desconocida".to_string()),
            "backend": env!("CARGO_PKG_VERSION"),
            "appimage": env::var_os("APPIMAGE").is_some(),
            "data_dir": redact(root),
        },
        "system": {
            "os": os_name,
            "os_id": os_id,
            "kernel": read("/proc/sys/kernel/osrelease").trim(),
            "session": env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            "desktop": env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
            "locale": env::var("LANG").unwrap_or_default(),
        },
        "hardware": {
            "cpu": cpu_model,
            "threads": threads,
            "ram_gb": ram_gb,
            "gpus": drm_gpus(),
        },
        "graphics": {
            "vulkan_available": vulkan_raw.is_some(),
            "vulkan_gpus": real_gpus.iter().map(|g| json!({
                "name": g.name, "driver": g.driver, "driver_info": g.driver_info, "api_version": g.api_version,
            })).collect::<Vec<_>>(),
            "vulkan32": vulkan32,
        },
        "wine": {
            "found": wine_found,
            "version": wine_version,
            "path": redact(&wine_bin),
            "support_32bit": wine_32bit,
        },
        "prefix": {
            "path": redact(&pfx),
            "exists": prefix_exists,
            "arch": arch,
            "dxvk": dxvk,
        },
        "tools": {
            "gamescope": gamescope.as_deref().map(redact),
            "gamescope_version": gamescope_version,
            "audio": audio,
        },
        "storage": { "free_gb": free_gb },
        "warnings": warnings(&facts),
    })
}

/// Versión legible para el paquete de registros (`sistema.txt`).
pub fn to_text(info: &Value) -> String {
    let s = |v: &Value| match v {
        Value::Null => "—".to_string(),
        Value::String(x) if x.is_empty() => "—".to_string(),
        Value::String(x) => x.clone(),
        Value::Bool(b) => if *b { "sí" } else { "no" }.to_string(),
        other => other.to_string(),
    };
    let mut out = String::from("Touhou Launcher · informe del sistema\n=====================================\n\n");
    for (section, title) in [
        ("launcher", "Launcher"),
        ("system", "Sistema"),
        ("hardware", "Hardware"),
        ("graphics", "Gráficos"),
        ("wine", "Wine"),
        ("prefix", "Prefijo"),
        ("tools", "Herramientas"),
        ("storage", "Almacenamiento"),
    ] {
        out.push_str(&format!("[{}]\n", title));
        if let Some(obj) = info.get(section).and_then(Value::as_object) {
            for (k, v) in obj {
                let text = match v {
                    Value::Array(_) | Value::Object(_) => serde_json::to_string(v).unwrap_or_default(),
                    _ => s(v),
                };
                out.push_str(&format!("  {:<18} {}\n", k, text));
            }
        }
        out.push('\n');
    }
    out.push_str("[Avisos]\n");
    match info.get("warnings").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => {
            for w in list {
                out.push_str(&format!("  [{}] {}\n", s(&w["level"]).to_uppercase(), s(&w["message"])));
            }
        }
        _ => out.push_str("  Ninguno\n"),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_meminfo_y_cpuinfo() {
        assert_eq!(parse_meminfo_total_kb("MemTotal:       7329744 kB\nMemFree: 1 kB"), Some(7329744));
        assert_eq!(parse_meminfo_total_kb("nada"), None);
        let (model, threads) = parse_cpuinfo("processor\t: 0\nmodel name\t: AMD Ryzen 3 7320U\nprocessor\t: 1\n");
        assert_eq!(model.as_deref(), Some("AMD Ryzen 3 7320U"));
        assert_eq!(threads, 2);
    }

    #[test]
    fn test_vulkaninfo_separa_gpu_real_de_llvmpipe() {
        let text = "Devices:\n========\nGPU0:\n\tapiVersion = 1.4.354\n\tdeviceType = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n\tdeviceName = AMD Radeon 610M (RADV)\n\tdriverName = radv\n\tdriverInfo = Mesa 26.2.8\nGPU1:\n\tdeviceType = PHYSICAL_DEVICE_TYPE_CPU\n\tdeviceName = llvmpipe\n";
        let gpus = parse_vulkan_summary(text);
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "AMD Radeon 610M (RADV)");
        assert_eq!(gpus[0].driver_info, "Mesa 26.2.8");
        assert!(!gpus[0].software);
        assert!(gpus[1].software);
    }

    #[test]
    fn test_parsers_pequenos() {
        assert_eq!(vendor_name("0x1002\n"), "AMD");
        assert_eq!(vendor_name("0x10DE"), "NVIDIA");
        assert_eq!(
            parse_icd_library(r#"{"ICD": {"library_path": "/usr/lib/libvulkan_radeon.so"}}"#).as_deref(),
            Some("/usr/lib/libvulkan_radeon.so")
        );
        assert_eq!(parse_df_available_kb("Filesystem 1024-blocks Used Available\n/dev/x 100 40 64123068 84% /home"), Some(64123068));
        assert_eq!(parse_pactl_server("Server Name: PulseAudio (on PipeWire 1.6.12)\n").as_deref(), Some("PulseAudio (on PipeWire 1.6.12)"));
        assert_eq!(parse_prefix_arch("WINE REGISTRY Version 2\n#arch=win64\n").as_deref(), Some("win64"));
        assert_eq!(parse_gamescope_version("[gamescope] console: gamescope version 3.16.1 (gcc 14)").as_deref(), Some("3.16.1"));
        assert_eq!(parse_gamescope_version("[gamescope] console: gamescope version  (gcc 16.2.1)"), None);
        assert_eq!(icd_prefix_for_kernel_driver("amdgpu"), Some("radeon_icd"));
        assert_eq!(icd_prefix_for_kernel_driver("simpledrm"), None);
        assert_eq!(gpu_driver_group("xe"), Some("intel"));
        assert_eq!(gpu_driver_group("virtio_gpu"), None);
    }

    #[test]
    fn test_wine32_encuentra_carpetas_wine_estilo_wow64() {
        let base = std::env::temp_dir().join(format!("wine32-{}", std::process::id()));
        let dlls = base.join("wine-wow64/wine/i386-windows");
        fs::create_dir_all(&dlls).unwrap();
        fs::write(dlls.join("kernel32.dll"), b"MZ").unwrap();
        assert!(wine_i386_candidates(&base).iter().any(|d| d.join("kernel32.dll").exists()));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_elf_class_distingue_32_y_64() {
        let dir = std::env::temp_dir().join(format!("elf-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let p32 = dir.join("a32");
        let p64 = dir.join("a64");
        fs::write(&p32, [0x7f, b'E', b'L', b'F', 1, 0]).unwrap();
        fs::write(&p64, [0x7f, b'E', b'L', b'F', 2, 0]).unwrap();
        fs::write(dir.join("txt"), b"hola").unwrap();
        assert_eq!(elf_class(&p32), Some(1));
        assert_eq!(elf_class(&p64), Some(2));
        assert_eq!(elf_class(&dir.join("txt")), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_avisos_por_gravedad() {
        let ok = Facts {
            wine_found: true,
            wine_32bit: true,
            vulkan_gpu: true,
            vulkan32_ok: Some(true),
            prefix_exists: true,
            dxvk: true,
            gamescope: true,
            free_gb: Some(50.0),
        };
        assert!(warnings(&ok).is_empty());

        let sin32 = Facts { vulkan32_ok: Some(false), dxvk: false, ..ok.clone() };
        let w = warnings(&sin32);
        assert_eq!(w.len(), 2);
        assert!(w[0]["message"].as_str().unwrap().contains("Vulkan de 32 bits"));
        assert!(w[1]["message"].as_str().unwrap().contains("DXVK"));

        let sin_wine = Facts { wine_found: false, ..ok.clone() };
        assert_eq!(warnings(&sin_wine)[0]["level"], "error");
        // Sin Wine no se repite el aviso de 32 bits.
        assert_eq!(warnings(&Facts { wine_found: false, wine_32bit: false, ..ok.clone() }).len(), 1);
        // Prefijo aún no creado: no se avisa de DXVK.
        assert!(warnings(&Facts { prefix_exists: false, dxvk: false, ..ok }).is_empty());
    }

    #[test]
    fn test_timeout_corta_comandos_colgados() {
        let t = Instant::now();
        assert_eq!(run_with_timeout("sleep", &["5"], Duration::from_millis(200)), None);
        assert!(t.elapsed() < Duration::from_secs(2));
        assert_eq!(run_with_timeout("echo", &["hola"], PROBE_TIMEOUT).as_deref(), Some("hola\n"));
        assert_eq!(run_with_timeout("no-existe-xyz", &[], PROBE_TIMEOUT), None);
    }
}
