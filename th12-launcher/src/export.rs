//! `cli export-logs <archivo.zip>`: paquete completo para pedir ayuda.
//!
//! Junta en un zip todo lo que sirve para diagnosticar un problema sin tener
//! acceso al equipo: informe del sistema, diagnóstico, registros del launcher
//! y de cada juego, estado de las DLL del prefijo y ajustes. Todo el texto se
//! anonimiza (carpeta personal → `~`, nombre de usuario → `<usuario>`) para
//! que se pueda compartir en un foro o Discord.

use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Tope por registro: se conserva el final, que es donde está el fallo.
const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;

/// Sustituye la carpeta personal y el nombre de usuario en un texto.
pub fn sanitize(text: &str, home: Option<&str>, user: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(home) = home.filter(|h| h.len() > 1) {
        out = out.replace(home, "~");
    }
    // El usuario suelto (p. ej. «usuario@equipo» en un registro) solo se
    // sustituye como palabra completa y si no es demasiado corto.
    if let Some(user) = user.filter(|u| u.len() >= 3) {
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '.';
        while let Some(pos) = rest.find(user) {
            let before_ok = rest[..pos].chars().last().is_none_or(|c| !is_word(c));
            let after_ok = rest[pos + user.len()..].chars().next().is_none_or(|c| !is_word(c));
            result.push_str(&rest[..pos]);
            result.push_str(if before_ok && after_ok { "<usuario>" } else { user });
            rest = &rest[pos + user.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// Final de un archivo de texto, como mucho `max` bytes (cortado en una línea).
pub fn tail_text(bytes: &[u8], max: usize) -> String {
    if bytes.len() <= max {
        return String::from_utf8_lossy(bytes).to_string();
    }
    let cut = &bytes[bytes.len() - max..];
    let start = cut.iter().position(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
    format!(
        "[… recortado: se conservan los últimos {} KB de {} KB …]\n{}",
        max / 1024,
        bytes.len() / 1024,
        String::from_utf8_lossy(&cut[start..])
    )
}

/// Clasifica las DLL gráficas y de entrada del prefijo (DXVK, Wine u otra).
fn prefix_report(pfx: &Path) -> String {
    let mut out = String::from("DLL del prefijo (32 bits = syswow64; 64 bits = system32)\n\n");
    for dir in ["syswow64", "system32"] {
        let base = pfx.join("drive_c/windows").join(dir);
        if !base.exists() {
            continue;
        }
        out.push_str(&format!("[{}]\n", dir));
        for dll in ["d3d8.dll", "d3d9.dll", "d3d10core.dll", "d3d11.dll", "dxgi.dll", "dinput8.dll", "d3dx11_43.dll"] {
            let p = base.join(dll);
            let kind = match crate::runner::dll_kind(&p) {
                crate::runner::DllKind::Missing => "no existe".to_string(),
                crate::runner::DllKind::Dxvk => "DXVK".to_string(),
                crate::runner::DllKind::WineBuiltin => "builtin de Wine".to_string(),
                crate::runner::DllKind::Native => {
                    let kb = fs::metadata(&p).map(|m| m.len() / 1024).unwrap_or(0);
                    // DXVK 2.x trae un d3d10core.dll sin la cadena «dxvk».
                    if dll == "d3d10core.dll" && crate::runner::is_dxvk_dll(&base.join("d3d11.dll")) {
                        format!("nativa ({} KB; con d3d11 de DXVK, es el módulo de DXVK)", kb)
                    } else {
                        format!("nativa/otra ({} KB)", kb)
                    }
                }
            };
            out.push_str(&format!("  {:<16} {}\n", dll, kind));
        }
        out.push('\n');
    }
    // Overrides de DLL guardados en el prefijo (winecfg / winetricks).
    let user_reg = fs::read_to_string(pfx.join("user.reg")).unwrap_or_default();
    out.push_str("[DllOverrides en user.reg]\n");
    let mut in_section = false;
    let mut any = false;
    for line in user_reg.lines() {
        if line.starts_with('[') {
            in_section = line.starts_with("[Software\\\\Wine\\\\DllOverrides]");
            continue;
        }
        if in_section && line.starts_with('"') {
            out.push_str(&format!("  {}\n", line));
            any = true;
        }
    }
    if !any {
        out.push_str("  (ninguno)\n");
    }
    out
}

/// Archivos de primer nivel de cada juego instalado (sin contenido).
fn games_report(games_dir: &Path) -> String {
    let mut out = String::from("Juegos instalados (archivos de primer nivel)\n\n");
    let Ok(entries) = fs::read_dir(games_dir) else {
        return out + "(sin carpeta games)\n";
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs {
        let mut files: Vec<String> = fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        if e.path().is_dir() { format!("{}/", name) } else { name }
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        let total = files.len();
        files.truncate(60);
        out.push_str(&format!(
            "[{}] {} entradas\n  {}{}\n\n",
            dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            total,
            files.join(", "),
            if total > 60 { ", …" } else { "" }
        ));
    }
    out
}

/// Crea el zip en `dest`. Devuelve el JSON de resultado para la GUI.
pub fn export_logs(root: &Path, dest: &Path) -> Result<Value, String> {
    let home = env::var("HOME").ok();
    let user = env::var("USER").ok().or_else(|| env::var("LOGNAME").ok());
    let clean = |text: &str| sanitize(text, home.as_deref(), user.as_deref());

    let info = crate::sysinfo::collect(root);
    let doctor = crate::doctor::diagnose(root).unwrap_or_else(|e| json!({ "success": false, "error": e }));
    let pfx = crate::doctor::resolve_prefix(root);

    let mut entries: Vec<(String, String)> = vec![
        ("sistema.txt".into(), crate::sysinfo::to_text(&info)),
        ("sistema.json".into(), serde_json::to_string_pretty(&info).unwrap_or_default()),
        ("diagnostico.json".into(), serde_json::to_string_pretty(&doctor).unwrap_or_default()),
        ("prefijo.txt".into(), prefix_report(&pfx)),
        ("juegos.txt".into(), games_report(&root.join("games"))),
    ];
    if let Ok(settings) = fs::read_to_string(root.join("launcher_settings.json")) {
        entries.push(("ajustes.json".into(), settings));
    }
    let logs_dir = root.join("logs");
    let mut log_names: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir(&logs_dir) {
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        files.sort();
        for path in files {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if name.starts_with('.') {
                continue; // marcas internas (p. ej. .stop-requested)
            }
            let bytes = fs::read(&path).unwrap_or_default();
            log_names.push(name.clone());
            entries.push((format!("logs/{}", name), tail_text(&bytes, MAX_LOG_BYTES)));
        }
    }

    let readme = format!(
        "Registros de Touhou Launcher\n============================\n\n\
Generado: {}\nVersión: {}\n\n\
Contenido:\n\
  sistema.txt / .json  distro, GPU, Vulkan (incl. 32 bits), Wine, DXVK, avisos\n\
  diagnostico.json     dependencias comprobadas por «Sistema»\n\
  prefijo.txt          DLL del prefijo Wine (DXVK / builtin) y overrides\n\
  juegos.txt           archivos de cada juego instalado (solo nombres)\n\
  ajustes.json         ajustes del launcher\n\
  logs/                registro del launcher y de cada juego ({} archivos)\n\n\
Tu carpeta personal aparece como ~ y tu usuario como <usuario>.\n\
No incluye juegos, partidas ni capturas.\n",
        crate::sysinfo::run_with_timeout("date", &["-Iseconds"], std::time::Duration::from_secs(2))
            .unwrap_or_default()
            .trim(),
        info["launcher"]["version"].as_str().unwrap_or("desconocida"),
        log_names.len()
    );
    entries.insert(0, ("LEEME.txt".into(), readme));

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear la carpeta destino: {}", e))?;
    }
    let file = fs::File::create(dest).map_err(|e| format!("No se pudo crear {}: {}", dest.display(), e))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, text) in &entries {
        zip.start_file(format!("touhou-launcher-registros/{}", name), options)
            .map_err(|e| format!("Error escribiendo {}: {}", name, e))?;
        zip.write_all(clean(text).as_bytes())
            .map_err(|e| format!("Error escribiendo {}: {}", name, e))?;
    }
    zip.finish().map_err(|e| format!("Error cerrando el zip: {}", e))?;

    let bytes = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "success": true,
        "path": dest.to_string_lossy(),
        "files": entries.len(),
        "logs": log_names,
        "bytes": bytes,
        "warnings": info["warnings"],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn test_sanitize_home_y_usuario() {
        let text = "ruta /home/fxiz/Documents/x y prompt fxiz@1386; fxizz no; nombre fxiz.";
        let out = sanitize(text, Some("/home/fxiz"), Some("fxiz"));
        assert_eq!(out, "ruta ~/Documents/x y prompt <usuario>@1386; fxizz no; nombre fxiz.");
        // Usuarios muy cortos no se sustituyen sueltos (romperían texto normal).
        assert_eq!(sanitize("/home/al/x al", Some("/home/al"), Some("al")), "~/x al");
    }

    #[test]
    fn test_tail_text_conserva_el_final_por_lineas() {
        let data = b"uno\ndos\ntres\ncuatro\n";
        assert_eq!(tail_text(data, 100), "uno\ndos\ntres\ncuatro\n");
        let cut = tail_text(data, 9);
        assert!(cut.starts_with("[… recortado"));
        assert!(cut.ends_with("cuatro\n"));
        assert!(!cut.contains("dos"));
    }

    #[test]
    fn test_export_crea_zip_con_registros_anonimizados() {
        let root = env::temp_dir().join(format!("export-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("logs")).unwrap();
        fs::create_dir_all(root.join("games/th07")).unwrap();
        fs::write(root.join("games/th07/th07.exe"), b"MZ").unwrap();
        let home = env::var("HOME").unwrap_or_default();
        fs::write(root.join("logs/th07.log"), format!("[launcher] Render: WineD3D en {}/x\n", home)).unwrap();
        fs::write(root.join("logs/.stop-requested"), b"").unwrap();
        let dest = root.join("out/registros.zip");

        let res = export_logs(&root, &dest).expect("export");
        assert_eq!(res["success"], true);
        assert_eq!(res["logs"], json!(["th07.log"]));

        let mut zip = zip::ZipArchive::new(fs::File::open(&dest).unwrap()).unwrap();
        let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().to_string()).collect();
        for expected in ["LEEME.txt", "sistema.txt", "sistema.json", "diagnostico.json", "prefijo.txt", "juegos.txt", "logs/th07.log"] {
            assert!(names.iter().any(|n| n.ends_with(expected)), "falta {expected}: {names:?}");
        }
        let mut log = String::new();
        zip.by_name("touhou-launcher-registros/logs/th07.log").unwrap().read_to_string(&mut log).unwrap();
        assert!(log.contains("Render: WineD3D"));
        if home.len() > 1 {
            assert!(!log.contains(&home), "la carpeta personal no se anonimizó: {log}");
        }
        let mut games = String::new();
        zip.by_name("touhou-launcher-registros/juegos.txt").unwrap().read_to_string(&mut games).unwrap();
        assert!(games.contains("[th07] 1 entradas") && games.contains("th07.exe"));
        let _ = fs::remove_dir_all(&root);
    }
}
