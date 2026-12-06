use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
struct BundleManifest {
    schema_version: u32,
    games: Vec<BundleGame>,
}

#[derive(Debug, Deserialize)]
struct BundleGame {
    id: String,
    package: BundlePackage,
}

#[derive(Debug, Deserialize)]
struct BundlePackage {
    filename: String,
    size_bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone)]
pub struct FailedPackage {
    pub id: Option<String>,
    pub filename: Option<String>,
    pub reason: String,
}

#[derive(Debug)]
pub struct ImportFailure {
    pub error: String,
    pub failed: Vec<FailedPackage>,
}

impl ImportFailure {
    fn new(error: impl Into<String>) -> Self {
        Self {
            error: error.into(),
            failed: Vec::new(),
        }
    }

    fn with_failed(error: impl Into<String>, failed: Vec<FailedPackage>) -> Self {
        Self {
            error: error.into(),
            failed,
        }
    }

    pub fn to_json(&self, bundle: &Path) -> serde_json::Value {
        let failed: Vec<_> = self
            .failed
            .iter()
            .map(|item| {
                json!({
                    "id": item.id,
                    "filename": item.filename,
                    "reason": item.reason,
                })
            })
            .collect();
        json!({
            "success": false,
            "bundle": bundle.to_string_lossy(),
            "error": self.error,
            "failed": failed,
        })
    }
}

#[derive(Debug)]
pub struct GameImport {
    pub id: String,
    pub filename: String,
    pub status: &'static str,
    pub files_extracted: usize,
}

#[derive(Debug)]
pub struct ImportSummary {
    pub bundle: String,
    pub bundle_sha256: String,
    pub installed: usize,
    pub skipped: usize,
    pub games: Vec<GameImport>,
}

impl ImportSummary {
    pub fn to_json(&self) -> serde_json::Value {
        let games: Vec<_> = self
            .games
            .iter()
            .map(|game| {
                json!({
                    "id": game.id,
                    "filename": game.filename,
                    "status": game.status,
                    "files_extracted": game.files_extracted,
                })
            })
            .collect();
        json!({
            "success": true,
            "bundle": self.bundle,
            "bundle_sha256": self.bundle_sha256,
            "installed": self.installed,
            "skipped": self.skipped,
            "games": games,
        })
    }
}

#[derive(Debug)]
struct ExtractOutcome {
    files_extracted: usize,
    default_files: Vec<PathBuf>,
}

/// Importa un bundle `touhou-all-games.tar.zst` a `root/staging/<id>` y crea
/// los symlinks en `root/games/<id>`. No sobrescribe nada sin `force`.
///
/// Todo el trabajo temporal vive bajo `root/.import-tmp-...` (mismo filesystem
/// que `staging/`), porque un bundle completo de ~13 GB no cabe en tmpfs.
pub fn import_bundle(
    bundle_path: &Path,
    root: &Path,
    force: bool,
) -> Result<ImportSummary, ImportFailure> {
    if !bundle_path.is_file() {
        return Err(ImportFailure::new(format!(
            "No existe el archivo de bundle: {}",
            bundle_path.display()
        )));
    }

    let bundle_sha256 = sha256_file(bundle_path)
        .map_err(|e| ImportFailure::new(format!("No se pudo leer el bundle: {}", e)))?;

    let mut sidecar_os = bundle_path.as_os_str().to_os_string();
    sidecar_os.push(".sha256");
    let sidecar_path = PathBuf::from(sidecar_os);
    if sidecar_path.is_file() {
        let text = fs::read_to_string(&sidecar_path).map_err(|e| {
            ImportFailure::new(format!(
                "No se pudo leer el sidecar {}: {}",
                sidecar_path.display(),
                e
            ))
        })?;
        let expected = text.split_whitespace().next().unwrap_or("");
        if !expected.eq_ignore_ascii_case(&bundle_sha256) {
            return Err(ImportFailure::new(format!(
                "El sha256 del bundle no coincide con su sidecar (esperado {}, obtenido {}).",
                expected, bundle_sha256
            )));
        }
    }

    fs::create_dir_all(root).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo crear la raíz del proyecto {}: {}",
            root.display(),
            e
        ))
    })?;
    let work_dir = unique_work_dir(root);
    let result = import_inner(bundle_path, &bundle_sha256, root, force, &work_dir);
    let _ = fs::remove_dir_all(&work_dir);
    result
}

fn import_inner(
    bundle_path: &Path,
    bundle_sha256: &str,
    root: &Path,
    force: bool,
    work_dir: &Path,
) -> Result<ImportSummary, ImportFailure> {
    fs::create_dir_all(work_dir).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo crear el directorio temporal {}: {}",
            work_dir.display(),
            e
        ))
    })?;

    // El bundle se descomprime dentro del proyecto, no en /tmp.
    let bundle_dir = work_dir.join("bundle");
    fs::create_dir_all(&bundle_dir).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo crear {}: {}",
            bundle_dir.display(),
            e
        ))
    })?;
    extract_tar_zst_to(bundle_path, &bundle_dir).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo descomprimir el bundle {}: {}",
            bundle_path.display(),
            e
        ))
    })?;

    let manifest_path = bundle_dir.join("manifest.json");
    let manifest_bytes = fs::read(&manifest_path).map_err(|e| {
        ImportFailure::new(format!(
            "El bundle no contiene manifest.json legible: {}",
            e
        ))
    })?;
    let manifest: BundleManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| ImportFailure::new(format!("manifest.json inválido: {}", e)))?;

    if manifest.schema_version != 1 {
        return Err(ImportFailure::new(format!(
            "schema_version no soportado: {} (se esperaba 1).",
            manifest.schema_version
        )));
    }

    // Todo-o-nada: validar cada paquete antes de extraer nada en staging/.
    let mut failures = Vec::new();
    let mut validated: Vec<(usize, PathBuf)> = Vec::new();
    for (index, game) in manifest.games.iter().enumerate() {
        if normalize_single_component(&game.id).is_none() {
            failures.push(FailedPackage {
                id: Some(game.id.clone()),
                filename: Some(game.package.filename.clone()),
                reason: "id de juego inválido (debe ser un componente simple).".to_string(),
            });
            continue;
        }
        let Some(member_name) = normalize_single_component(&game.package.filename) else {
            failures.push(FailedPackage {
                id: Some(game.id.clone()),
                filename: Some(game.package.filename.clone()),
                reason: "nombre de paquete inválido (debe ser un nombre simple).".to_string(),
            });
            continue;
        };
        let member_path = bundle_dir.join(&member_name);
        if !member_path.is_file() {
            failures.push(FailedPackage {
                id: Some(game.id.clone()),
                filename: Some(game.package.filename.clone()),
                reason: "el paquete no existe dentro del bundle.".to_string(),
            });
            continue;
        }
        let metadata = match fs::metadata(&member_path) {
            Ok(metadata) => metadata,
            Err(e) => {
                failures.push(FailedPackage {
                    id: Some(game.id.clone()),
                    filename: Some(game.package.filename.clone()),
                    reason: format!("no se pudo leer el paquete: {}", e),
                });
                continue;
            }
        };
        if metadata.len() != game.package.size_bytes {
            failures.push(FailedPackage {
                id: Some(game.id.clone()),
                filename: Some(game.package.filename.clone()),
                reason: format!(
                    "size_bytes no coincide (manifest {}, real {}).",
                    game.package.size_bytes,
                    metadata.len()
                ),
            });
            continue;
        }
        match sha256_file(&member_path) {
            Ok(actual) if actual.eq_ignore_ascii_case(&game.package.sha256) => {}
            Ok(actual) => {
                failures.push(FailedPackage {
                    id: Some(game.id.clone()),
                    filename: Some(game.package.filename.clone()),
                    reason: format!(
                        "sha256 no coincide (manifest {}, real {}).",
                        game.package.sha256, actual
                    ),
                });
                continue;
            }
            Err(e) => {
                failures.push(FailedPackage {
                    id: Some(game.id.clone()),
                    filename: Some(game.package.filename.clone()),
                    reason: format!("no se pudo hashear el paquete: {}", e),
                });
                continue;
            }
        }
        validated.push((index, member_path));
    }

    if !failures.is_empty() {
        return Err(ImportFailure::with_failed(
            format!(
                "{} paquete(s) del bundle no pasaron la validación; no se extrajo nada.",
                failures.len()
            ),
            failures,
        ));
    }

    let staging_root = root.join("staging");
    let games_root = root.join("games");
    fs::create_dir_all(&staging_root).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo crear {}: {}",
            staging_root.display(),
            e
        ))
    })?;
    fs::create_dir_all(&games_root).map_err(|e| {
        ImportFailure::new(format!("No se pudo crear {}: {}", games_root.display(), e))
    })?;

    let staged_root = work_dir.join("staged");
    let prev_root = work_dir.join("prev");
    fs::create_dir_all(&staged_root).map_err(|e| {
        ImportFailure::new(format!(
            "No se pudo crear {}: {}",
            staged_root.display(),
            e
        ))
    })?;
    fs::create_dir_all(&prev_root).map_err(|e| {
        ImportFailure::new(format!("No se pudo crear {}: {}", prev_root.display(), e))
    })?;

    struct PendingInstall {
        index: usize,
        target: PathBuf,
        staged: PathBuf,
        existed: bool,
        outcome: ExtractOutcome,
    }

    let mut results: Vec<Option<GameImport>> = (0..manifest.games.len()).map(|_| None).collect();
    let mut pending: Vec<PendingInstall> = Vec::new();
    let mut skipped = 0usize;

    // Fase 1: extraer TODOS los paquetes a staged/<id>. Si alguno falla, no se
    // renombra nada en staging/ y los juegos viejos quedan intactos.
    for (index, member_path) in validated {
        let game = &manifest.games[index];
        let target = staging_root.join(&game.id);
        let existed = fs::symlink_metadata(&target).is_ok();
        // Installed by another route (a ZIP via `cli install`): games/<id> is a
        // real folder, not our symlink. Importing would leave an unused
        // duplicate in staging/ (QA 2026-12-06), so it is always skipped,
        // even with --force; uninstalling first switches it to the bundle.
        let installed_elsewhere = fs::symlink_metadata(games_root.join(&game.id))
            .map(|meta| !meta.file_type().is_symlink())
            .unwrap_or(false);

        if (existed && !force) || installed_elsewhere {
            skipped += 1;
            results[index] = Some(GameImport {
                id: game.id.clone(),
                filename: game.package.filename.clone(),
                status: "skipped",
                files_extracted: 0,
            });
            continue;
        }

        let staged = staged_root.join(&game.id);
        if fs::symlink_metadata(&staged).is_ok() {
            remove_path(&staged).map_err(|e| {
                ImportFailure::new(format!(
                    "No se pudo limpiar el staging temporal {}: {}",
                    staged.display(),
                    e
                ))
            })?;
        }
        fs::create_dir_all(&staged).map_err(|e| {
            ImportFailure::new(format!("No se pudo crear {}: {}", staged.display(), e))
        })?;

        let outcome = match extract_package(&member_path, &staged) {
            Ok(outcome) => outcome,
            Err(e) => {
                let _ = fs::remove_dir_all(&staged);
                return Err(ImportFailure::new(format!(
                    "Error extrayendo {}: {}",
                    game.package.filename, e
                )));
            }
        };

        pending.push(PendingInstall {
            index,
            target,
            staged,
            existed,
            outcome,
        });
    }

    // Fase 2: instalar con renombrados atómicos en el mismo filesystem.
    let mut installed = 0usize;
    for item in pending {
        let game = &manifest.games[item.index];
        let prev = prev_root.join(&game.id);

        if item.existed {
            if fs::symlink_metadata(&prev).is_ok() {
                let _ = remove_path(&prev);
            }
            fs::rename(&item.target, &prev).map_err(|e| {
                ImportFailure::new(format!(
                    "No se pudo apartar el juego viejo {}: {}",
                    item.target.display(),
                    e
                ))
            })?;
        }

        if let Err(e) = fs::rename(&item.staged, &item.target) {
            if item.existed {
                let _ = fs::rename(&prev, &item.target);
            }
            return Err(ImportFailure::new(format!(
                "No se pudo instalar {}: {}",
                item.target.display(),
                e
            )));
        }

        if item.existed {
            let backup_dir = work_dir.join("saves").join(&game.id);
            let migration = (|| -> Result<(), String> {
                backup_saves(&prev, &backup_dir)?;
                restore_saves(&backup_dir, &item.target)?;
                restore_user_defaults(&prev, &item.target, &item.outcome.default_files)?;
                Ok(())
            })();

            if let Err(e) = migration {
                let _ = fs::remove_dir_all(&item.target);
                let _ = fs::rename(&prev, &item.target);
                return Err(ImportFailure::new(format!(
                    "No se pudieron migrar saves/config de {}: {}",
                    game.id, e
                )));
            }
            let _ = remove_path(&prev);
        }

        installed += 1;
        results[item.index] = Some(GameImport {
            id: game.id.clone(),
            filename: game.package.filename.clone(),
            status: "installed",
            files_extracted: item.outcome.files_extracted,
        });
    }

    // Fase 3: symlinks, solo cuando todas las instalaciones terminaron bien.
    for game in &manifest.games {
        ensure_game_symlink(&games_root, &game.id, &staging_root.join(&game.id)).map_err(|e| {
            ImportFailure::new(format!(
                "No se pudo crear el symlink games/{}: {}",
                game.id, e
            ))
        })?;
    }

    let imported_games: Vec<GameImport> = results.into_iter().flatten().collect();
    Ok(ImportSummary {
        bundle: bundle_path.to_string_lossy().to_string(),
        bundle_sha256: bundle_sha256.to_string(),
        installed,
        skipped,
        games: imported_games,
    })
}

fn extract_tar_zst_to(archive_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| e.to_string())?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(file).map_err(|e| e.to_string())?;
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(dest).map_err(|e| e.to_string())
}

/// Extrae `files/` (y copia `defaults/` sin pisar) de un paquete .tar.zst.
/// Devuelve la cantidad de archivos regulares extraídos desde `files/` y la
/// lista de rutas relativas provistas por `defaults/`.
fn extract_package(package_path: &Path, target: &Path) -> Result<ExtractOutcome, String> {
    let file = File::open(package_path).map_err(|e| format!("abriendo paquete: {}", e))?;
    let decoder = ruzstd::decoding::StreamingDecoder::new(file)
        .map_err(|e| format!("descomprimiendo paquete: {}", e))?;
    let mut archive = tar::Archive::new(decoder);
    let mut extracted = 0usize;
    let mut default_files = Vec::new();

    let entries = archive
        .entries()
        .map_err(|e| format!("leyendo entradas del paquete: {}", e))?;
    for entry_result in entries {
        let mut entry = entry_result.map_err(|e| format!("leyendo entrada: {}", e))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("ruta inválida en paquete: {}", e))?
            .into_owned();
        let parts = normalize_parts(&raw_path)?;
        if parts.len() < 2 {
            continue;
        }
        let root_name = parts[0].to_string_lossy().to_string();
        if root_name != "files" && root_name != "defaults" {
            continue;
        }
        let relative: PathBuf = parts[1..].iter().collect();
        let out_path = target.join(&relative);
        let entry_type = entry.header().entry_type();
        let mode = entry.header().mode().unwrap_or(0o644);

        if root_name == "files" {
            match entry_type {
                tar::EntryType::Directory => {
                    fs::create_dir_all(&out_path)
                        .map_err(|e| format!("creando {}: {}", out_path.display(), e))?;
                }
                tar::EntryType::Symlink => {
                    let link_name = read_link_name(&mut entry)?;
                    validate_symlink_target(&relative, &link_name)?;
                    create_symlink_entry(&out_path, &link_name)?;
                }
                tar::EntryType::Link => {
                    let link_name = read_link_name(&mut entry)?;
                    let link_parts = normalize_parts(&link_name)?;
                    let is_files = link_parts
                        .first()
                        .map(|part| part.to_string_lossy() == "files")
                        .unwrap_or(false);
                    if !is_files || link_parts.len() < 2 {
                        return Err(format!(
                            "hardlink rechazado (debe apuntar dentro de files/): {} -> {}",
                            relative.display(),
                            link_name.display()
                        ));
                    }
                    let link_rel: PathBuf = link_parts[1..].iter().collect();
                    let link_target = target.join(&link_rel);
                    if !link_target.starts_with(target) {
                        return Err(format!(
                            "hardlink rechazado (escapa del juego): {} -> {}",
                            relative.display(),
                            link_name.display()
                        ));
                    }
                    if let Some(parent) = out_path.parent() {
                        fs::create_dir_all(parent)
                            .map_err(|e| format!("creando {}: {}", parent.display(), e))?;
                    }
                    if fs::symlink_metadata(&out_path).is_ok() {
                        remove_path(&out_path)?;
                    }
                    if fs::hard_link(&link_target, &out_path).is_err() {
                        fs::copy(&link_target, &out_path).map_err(|e| {
                            format!(
                                "creando hardlink {} -> {}: {}",
                                out_path.display(),
                                link_target.display(),
                                e
                            )
                        })?;
                    }
                    extracted += 1;
                }
                _ => {
                    if let Some(parent) = out_path.parent() {
                        fs::create_dir_all(parent)
                            .map_err(|e| format!("creando {}: {}", parent.display(), e))?;
                    }
                    let mut out_file = File::create(&out_path)
                        .map_err(|e| format!("creando {}: {}", out_path.display(), e))?;
                    std::io::copy(&mut entry, &mut out_file)
                        .map_err(|e| format!("escribiendo {}: {}", out_path.display(), e))?;
                    apply_mode(&out_path, mode);
                    extracted += 1;
                }
            }
        } else {
            // defaults/: copiar solo si no existe en destino (política del schema).
            match entry_type {
                tar::EntryType::Directory => {
                    fs::create_dir_all(&out_path)
                        .map_err(|e| format!("creando {}: {}", out_path.display(), e))?;
                }
                tar::EntryType::Symlink => {
                    let link_name = read_link_name(&mut entry)?;
                    validate_symlink_target(&relative, &link_name)?;
                    if fs::symlink_metadata(&out_path).is_err() {
                        create_symlink_entry(&out_path, &link_name)?;
                    }
                    default_files.push(relative.clone());
                }
                _ => {
                    if fs::symlink_metadata(&out_path).is_err() {
                        if let Some(parent) = out_path.parent() {
                            fs::create_dir_all(parent)
                                .map_err(|e| format!("creando {}: {}", parent.display(), e))?;
                        }
                        let mut out_file = File::create(&out_path)
                            .map_err(|e| format!("creando {}: {}", out_path.display(), e))?;
                        std::io::copy(&mut entry, &mut out_file).map_err(|e| {
                            format!("escribiendo {}: {}", out_path.display(), e)
                        })?;
                        apply_mode(&out_path, mode);
                    }
                    default_files.push(relative.clone());
                }
            }
        }
    }

    Ok(ExtractOutcome {
        files_extracted: extracted,
        default_files,
    })
}

fn read_link_name<R: Read>(entry: &mut tar::Entry<'_, R>) -> Result<PathBuf, String> {
    entry
        .link_name()
        .map_err(|e| format!("link inválido: {}", e))?
        .map(|path| path.into_owned())
        .ok_or_else(|| "link sin destino".to_string())
}

/// Valida que `link_name` sea relativo y que, resuelto desde el directorio
/// padre del link, permanezca dentro del directorio del juego.
fn validate_symlink_target(relative: &Path, link_name: &Path) -> Result<(), String> {
    let mut stack: Vec<OsString> = Vec::new();

    if let Some(parent) = relative.parent() {
        for component in parent.components() {
            match component {
                Component::Normal(part) => stack.push(part.to_os_string()),
                Component::CurDir => {}
                _ => {
                    return Err(format!(
                        "ruta de symlink inválida: {}",
                        relative.display()
                    ));
                }
            }
        }
    }

    for component in link_name.components() {
        match component {
            Component::Normal(part) => stack.push(part.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.pop().is_none() {
                    return Err(format!(
                        "symlink rechazado (escapa del juego): {} -> {}",
                        relative.display(),
                        link_name.display()
                    ));
                }
            }
            _ => {
                return Err(format!(
                    "symlink rechazado (destino absoluto): {} -> {}",
                    relative.display(),
                    link_name.display()
                ));
            }
        }
    }

    Ok(())
}

fn create_symlink_entry(out_path: &Path, link_name: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("creando {}: {}", parent.display(), e))?;
    }
    if fs::symlink_metadata(out_path).is_ok() {
        remove_path(out_path).map_err(|e| format!("reemplazando {}: {}", out_path.display(), e))?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(link_name, out_path)
            .map_err(|e| format!("creando symlink {}: {}", out_path.display(), e))
    }
    #[cfg(not(unix))]
    {
        let _ = (link_name, out_path);
        Err("los symlinks solo están soportados en Unix.".to_string())
    }
}

fn backup_saves(game_dir: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("creando backup: {}", e))?;

    if let Ok(entries) = fs::read_dir(game_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_score = (lower.starts_with("score") && lower.ends_with(".dat"))
                || lower == "score.dat";
            if is_score && entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                fs::copy(entry.path(), dest.join(&name))
                    .map_err(|e| format!("copiando save {}: {}", name, e))?;
            }
        }
    }

    let replay_dir = game_dir.join("replay");
    if replay_dir.is_dir() {
        let dest_replay = dest.join("replay");
        fs::create_dir_all(&dest_replay).map_err(|e| format!("creando backup replay: {}", e))?;
        if let Ok(entries) = fs::read_dir(&replay_dir) {
            for entry in entries.flatten() {
                if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    fs::copy(entry.path(), dest_replay.join(entry.file_name()))
                        .map_err(|e| format!("copiando replay: {}", e))?;
                }
            }
        }
    }

    Ok(())
}

fn restore_saves(backup_dir: &Path, target: &Path) -> Result<(), String> {
    if !backup_dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(backup_dir)
        .map_err(|e| format!("leyendo backup: {}", e))?
        .flatten()
    {
        let path = entry.path();
        if path.is_file() {
            fs::copy(&path, target.join(entry.file_name()))
                .map_err(|e| format!("restaurando save: {}", e))?;
        } else if path.is_dir()
            && entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("replay")
        {
            let target_replay = target.join("replay");
            fs::create_dir_all(&target_replay)
                .map_err(|e| format!("creando replay destino: {}", e))?;
            for replay in fs::read_dir(&path)
                .map_err(|e| format!("leyendo backup replay: {}", e))?
                .flatten()
            {
                if replay.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    fs::copy(replay.path(), target_replay.join(replay.file_name()))
                        .map_err(|e| format!("restaurando replay: {}", e))?;
                }
            }
        }
    }
    Ok(())
}

/// Restaura la versión del usuario de cada archivo que el paquete trae en
/// `defaults/`, si esa ruta existía en el directorio viejo.
fn restore_user_defaults(
    prev: &Path,
    target: &Path,
    default_files: &[PathBuf],
) -> Result<(), String> {
    for relative in default_files {
        let old_path = prev.join(relative);
        let new_path = target.join(relative);
        let Ok(metadata) = fs::symlink_metadata(&old_path) else {
            continue;
        };

        if metadata.file_type().is_symlink() {
            let link_name = fs::read_link(&old_path)
                .map_err(|e| format!("leyendo symlink {}: {}", old_path.display(), e))?;
            if fs::symlink_metadata(&new_path).is_ok() {
                remove_path(&new_path)?;
            }
            create_symlink_entry(&new_path, &link_name)?;
        } else if metadata.is_file() {
            if let Some(parent) = new_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("creando {}: {}", parent.display(), e))?;
            }
            fs::copy(&old_path, &new_path)
                .map_err(|e| format!("restaurando config {}: {}", relative.display(), e))?;
        }
    }
    Ok(())
}

fn ensure_game_symlink(games_root: &Path, game_id: &str, staging_target: &Path) -> Result<(), String> {
    let link_path = games_root.join(game_id);
    if fs::symlink_metadata(&link_path).is_ok() {
        return Ok(());
    }
    let absolute_target = fs::canonicalize(staging_target).unwrap_or_else(|_| {
        if staging_target.is_absolute() {
            staging_target.to_path_buf()
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(staging_target)
        }
    });
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&absolute_target, &link_path)
            .map_err(|e| format!("{}: {}", link_path.display(), e))
    }
    #[cfg(not(unix))]
    {
        let _ = (&absolute_target, &link_path);
        Err("los symlinks solo están soportados en Unix.".to_string())
    }
}

fn remove_path(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() || metadata.is_file() {
        fs::remove_file(path).map_err(|e| e.to_string())
    } else {
        fs::remove_dir_all(path).map_err(|e| e.to_string())
    }
}

fn normalize_parts(path: &Path) -> Result<Vec<OsString>, String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_os_string()),
            Component::CurDir => {}
            _ => {
                return Err(format!("ruta insegura rechazada: {}", path.display()));
            }
        }
    }
    Ok(parts)
}

fn normalize_single_component(name: &str) -> Option<OsString> {
    let path = Path::new(name);
    let parts = normalize_parts(path).ok()?;
    if parts.len() == 1 && !name.is_empty() {
        Some(parts.into_iter().next().unwrap())
    } else {
        None
    }
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("{}-{}-{}", prefix, std::process::id(), nanos))
}

/// Directorio temporal en el disco del proyecto (mismo filesystem que staging/).
fn unique_work_dir(root: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    root.join(format!(".import-tmp-{}-{}", std::process::id(), nanos))
}

#[cfg(unix)]
fn apply_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn apply_mode(_path: &Path, _mode: u32) {}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let dir = unique_temp_dir(&format!("th12-bundle-test-{}", label));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn append_file(builder: &mut tar::Builder<Vec<u8>>, path: &str, data: &[u8]) {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, path, data).unwrap();
    }

    fn append_symlink(builder: &mut tar::Builder<Vec<u8>>, path: &str, target: &str) {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_mode(0o777);
        builder.append_link(&mut header, path, target).unwrap();
    }

    fn compress(bytes: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(bytes, ruzstd::encoding::CompressionLevel::Fastest)
    }

    fn make_package(score_content: Option<&[u8]>) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        append_file(&mut builder, "package.json", br#"{"id":"th99","version":"1.0.0"}"#);
        append_file(&mut builder, "files/game.exe", b"EXE");
        append_file(&mut builder, "files/data.txt", b"hello");
        append_file(&mut builder, "files/sub/nested.bin", b"nested");
        append_symlink(&mut builder, "files/link.dat", "data.txt");
        if let Some(score) = score_content {
            append_file(&mut builder, "files/scoreth99.dat", score);
        }
        append_file(&mut builder, "defaults/config.ini", b"golden");
        compress(&builder.into_inner().unwrap())
    }

    fn make_failing_package() -> Vec<u8> {
        // zstd válido, pero el contenido interno no es un tar válido.
        compress(&vec![0xFFu8; 2048])
    }

    fn make_escape_package(outside_dir: &Path) -> Vec<u8> {
        let target = outside_dir.to_str().unwrap();
        let mut builder = tar::Builder::new(Vec::new());
        append_file(&mut builder, "package.json", br#"{"id":"th99","version":"1.0.0"}"#);
        append_symlink(&mut builder, "files/escape", target);
        append_file(&mut builder, "files/escape/pwned.txt", b"pwned");
        compress(&builder.into_inner().unwrap())
    }

    fn sha256_file_bytes(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    fn make_bundle_games(items: &[(&str, &[u8])]) -> Vec<u8> {
        let mut games = Vec::new();
        let mut filenames = Vec::new();
        for (id, package) in items {
            let filename = format!("{}-clean-v1.0.0.tar.zst", id);
            games.push(json!({
                "id": id,
                "era": "modern_win",
                "category": "mainline",
                "title_en": "Fixture",
                "release_year": 2026,
                "package": {
                    "version": "1.0.0",
                    "filename": filename,
                    "url": format!("https://example.com/touhou/packages/{}", filename),
                    "size_bytes": package.len() as u64,
                    "sha256": sha256_file_bytes(package),
                },
                "launch": {"runner": "wine_thcrap", "executable": "game.exe"}
            }));
            filenames.push(filename);
        }
        let manifest = json!({
            "schema_version": 1,
            "updated_at": "2026-12-04T00:00:00Z",
            "games": games,
        });
        let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
        let mut builder = tar::Builder::new(Vec::new());
        append_file(&mut builder, "manifest.json", &manifest_bytes);
        for ((_, package), filename) in items.iter().zip(filenames.iter()) {
            append_file(&mut builder, filename, package);
        }
        compress(&builder.into_inner().unwrap())
    }

    fn make_bundle(package: &[u8], package_sha256: Option<&str>) -> Vec<u8> {
        let filename = "th99-clean-v1.0.0.tar.zst";
        let real_sha = sha256_file_bytes(package);
        let manifest = json!({
            "schema_version": 1,
            "updated_at": "2026-12-04T00:00:00Z",
            "games": [{
                "id": "th99",
                "era": "modern_win",
                "category": "mainline",
                "title_en": "Fixture",
                "release_year": 2026,
                "package": {
                    "version": "1.0.0",
                    "filename": filename,
                    "url": "https://example.com/touhou/packages/th99-clean-v1.0.0.tar.zst",
                    "size_bytes": package.len() as u64,
                    "sha256": package_sha256.unwrap_or(&real_sha),
                },
                "launch": {"runner": "wine_thcrap", "executable": "game.exe"}
            }]
        });
        let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
        let mut builder = tar::Builder::new(Vec::new());
        append_file(&mut builder, "manifest.json", &manifest_bytes);
        append_file(&mut builder, filename, package);
        compress(&builder.into_inner().unwrap())
    }

    fn write_bundle(dir: &Path, bytes: &[u8]) -> PathBuf {
        let path = dir.join("fixture-bundle.tar.zst");
        fs::write(&path, bytes).unwrap();
        path
    }

    fn assert_no_temp_dirs(root: &Path) {
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                assert!(
                    !name.starts_with(".import-tmp-"),
                    "quedó un temporal sin limpiar: {}",
                    name
                );
            }
        }
    }

    #[test]
    fn test_game_installed_from_zip_is_never_duplicated() {
        let temp = TempDir::new("zip-installed");
        let root = temp.path().join("project");
        let bundle = write_bundle(temp.path(), &make_bundle(&make_package(None), None));
        // First learn the fixture's game id from a clean import elsewhere.
        let probe_root = temp.path().join("probe");
        let probe = import_bundle(&bundle, &probe_root, false).expect("import de prueba");
        let id = probe.games[0].id.clone();

        // The same game installed from a ZIP: a real folder in games/<id>.
        let zip_dir = root.join("games").join(&id);
        fs::create_dir_all(&zip_dir).unwrap();
        fs::write(zip_dir.join("from-zip.txt"), b"zip").unwrap();

        for force in [false, true] {
            let summary = import_bundle(&bundle, &root, force).expect("import");
            assert_eq!(summary.installed, 0, "force={force}");
            assert_eq!(summary.skipped, 1, "force={force}");
            assert_eq!(summary.games[0].status, "skipped");
            assert!(!root.join("staging").join(&id).exists(), "sin copia duplicada (force={force})");
            assert_eq!(fs::read(zip_dir.join("from-zip.txt")).unwrap(), b"zip");
            assert!(!fs::symlink_metadata(&zip_dir).unwrap().file_type().is_symlink());
        }
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_import_happy_path_installs_files_and_symlink() {
        let temp = TempDir::new("happy");
        let root = temp.path().join("project");
        let bundle = write_bundle(temp.path(), &make_bundle(&make_package(None), None));

        let summary = import_bundle(&bundle, &root, false).expect("import debe funcionar");

        assert_eq!(summary.installed, 1);
        assert_eq!(summary.skipped, 0);
        assert_eq!(summary.games.len(), 1);
        assert_eq!(summary.games[0].status, "installed");
        assert_eq!(summary.games[0].files_extracted, 3);

        let game_dir = root.join("staging/th99");
        assert_eq!(fs::read(game_dir.join("game.exe")).unwrap(), b"EXE");
        assert_eq!(fs::read(game_dir.join("data.txt")).unwrap(), b"hello");
        assert_eq!(
            fs::read(game_dir.join("sub/nested.bin")).unwrap(),
            b"nested"
        );
        assert_eq!(
            fs::read_link(game_dir.join("link.dat")).unwrap(),
            PathBuf::from("data.txt")
        );
        assert_eq!(fs::read(game_dir.join("config.ini")).unwrap(), b"golden");

        let link = root.join("games/th99");
        let link_meta = fs::symlink_metadata(&link).expect("debe existir games/th99");
        assert!(link_meta.file_type().is_symlink());
        let link_target = fs::read_link(&link).unwrap();
        assert!(link_target.ends_with(Path::new("staging/th99")));
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_import_existing_game_is_skipped() {
        let temp = TempDir::new("skip");
        let root = temp.path().join("project");
        let bundle = write_bundle(temp.path(), &make_bundle(&make_package(None), None));

        import_bundle(&bundle, &root, false).expect("primer import");
        fs::write(root.join("staging/th99/keep.txt"), b"no tocar").unwrap();

        let summary = import_bundle(&bundle, &root, false).expect("segundo import");

        assert_eq!(summary.installed, 0);
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.games[0].status, "skipped");
        assert_eq!(summary.games[0].files_extracted, 0);
        assert_eq!(
            fs::read(root.join("staging/th99/keep.txt")).unwrap(),
            b"no tocar"
        );
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_corrupt_package_sha_aborts_without_extracting() {
        let temp = TempDir::new("corrupt");
        let root = temp.path().join("project");
        let bad_sha = "0".repeat(64);
        let bundle = write_bundle(
            temp.path(),
            &make_bundle(&make_package(None), Some(&bad_sha)),
        );

        let failure = import_bundle(&bundle, &root, false).expect_err("debe fallar");

        assert!(!failure.failed.is_empty());
        assert!(failure.error.contains("no se extrajo nada"));
        assert!(
            !root.join("staging/th99").exists(),
            "no debe existir staging/th99 tras un fallo de validación"
        );
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_force_preserves_user_saves_and_replays() {
        let temp = TempDir::new("force");
        let root = temp.path().join("project");
        let package = make_package(Some(b"package-score"));
        let bundle = write_bundle(temp.path(), &make_bundle(&package, None));

        import_bundle(&bundle, &root, false).expect("primer import");
        let game_dir = root.join("staging/th99");
        fs::write(game_dir.join("scoreth99.dat"), b"user-score").unwrap();
        fs::create_dir_all(game_dir.join("replay")).unwrap();
        fs::write(game_dir.join("replay/r1.rpy"), b"user-replay").unwrap();

        let summary = import_bundle(&bundle, &root, true).expect("import con --force");

        assert_eq!(summary.installed, 1);
        assert_eq!(summary.skipped, 0);
        assert_eq!(
            fs::read(game_dir.join("scoreth99.dat")).unwrap(),
            b"user-score",
            "el save del usuario debe ganar sobre el del paquete"
        );
        assert_eq!(
            fs::read(game_dir.join("replay/r1.rpy")).unwrap(),
            b"user-replay"
        );
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_symlink_escape_is_rejected_before_writing_outside() {
        let temp = TempDir::new("escape");
        let outside = TempDir::new("escape-outside");
        let root = temp.path().join("project");
        let bundle = write_bundle(
            temp.path(),
            &make_bundle(&make_escape_package(outside.path()), None),
        );

        let failure = import_bundle(&bundle, &root, false).expect_err("debe fallar");

        assert!(
            failure.error.contains("symlink") || failure.error.contains("escapa"),
            "error inesperado: {}",
            failure.error
        );
        assert!(
            !outside.path().join("pwned.txt").exists(),
            "el symlink no debe escribir fuera del proyecto"
        );
        assert!(!root.join("staging/th99").exists());
        assert_no_temp_dirs(&root);

        // El validador también rechaza rutas relativas que escapan.
        assert!(validate_symlink_target(Path::new("escape"), Path::new("../../x")).is_err());
        assert!(validate_symlink_target(Path::new("dir/escape"), Path::new("../ok.txt")).is_ok());
    }

    #[test]
    fn test_force_preserves_user_defaults_but_clean_install_uses_golden() {
        let temp = TempDir::new("defaults");
        let root = temp.path().join("project");
        let bundle = write_bundle(temp.path(), &make_bundle(&make_package(None), None));

        import_bundle(&bundle, &root, false).expect("instalación limpia");
        let game_dir = root.join("staging/th99");
        assert_eq!(
            fs::read(game_dir.join("config.ini")).unwrap(),
            b"golden",
            "en instalación limpia debe entrar el default dorado"
        );

        fs::write(game_dir.join("config.ini"), b"USER-CONFIG").unwrap();
        import_bundle(&bundle, &root, true).expect("import con --force");

        assert_eq!(
            fs::read(game_dir.join("config.ini")).unwrap(),
            b"USER-CONFIG",
            "la configuración personalizada del usuario debe sobrevivir a --force"
        );
        assert_eq!(fs::read(game_dir.join("game.exe")).unwrap(), b"EXE");
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_multi_bundle_inner_extraction_failure_installs_nothing() {
        let temp = TempDir::new("multi-fail");
        let root = temp.path().join("project");
        let good = make_package(None);
        let bad = make_failing_package();
        let bundle = write_bundle(
            temp.path(),
            &make_bundle_games(&[("th98", &good), ("th99", &bad)]),
        );

        let failure = import_bundle(&bundle, &root, false).expect_err("debe fallar");

        assert!(failure.error.contains("Error extrayendo"));
        assert!(
            !root.join("staging/th98").exists(),
            "el primer juego no debe quedar instalado si el segundo falla"
        );
        assert!(!root.join("staging/th99").exists());
        assert_no_temp_dirs(&root);
    }

    #[test]
    fn test_force_extraction_failure_keeps_old_game_intact() {
        let temp = TempDir::new("force-fail");
        let root = temp.path().join("project");
        let old_dir = root.join("staging/th99");
        fs::create_dir_all(&old_dir).unwrap();
        fs::write(old_dir.join("old.txt"), b"OLD-GAME").unwrap();

        let bundle = write_bundle(
            temp.path(),
            &make_bundle(&make_failing_package(), None),
        );

        let failure = import_bundle(&bundle, &root, true).expect_err("debe fallar");

        assert!(failure.error.contains("Error extrayendo"));
        assert_eq!(
            fs::read(old_dir.join("old.txt")).unwrap(),
            b"OLD-GAME",
            "el juego viejo debe quedar intacto si la extracción falla"
        );
        assert_no_temp_dirs(&root);
    }
}
