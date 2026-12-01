use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};

/// Estructura para registrar una nueva sesión de juego.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaySession {
    pub game_id: String,
    pub play_time_seconds: i64,
    pub high_score: i64,
    pub difficulty: String,
    #[serde(default)]
    pub launched_at: Option<String>,
}

/// Registro completo de una sesión de juego almacenada en SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaySessionRecord {
    pub id: i64,
    pub game_id: String,
    pub play_time_seconds: i64,
    pub high_score: i64,
    pub difficulty: String,
    pub launched_at: String,
}

/// Estadísticas agregadas históricas para un juego específico.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAggregateStats {
    pub game_id: String,
    pub total_play_time_seconds: i64,
    pub total_play_time_minutes: i64,
    pub high_score: i64,
    pub total_sessions: i64,
    pub last_played: Option<String>,
    pub favorite_difficulty: Option<String>,
}

/// Resumen global de telemetría de todos los juegos.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalTelemetryOverview {
    pub total_games_tracked: i64,
    pub total_play_time_seconds: i64,
    pub total_play_time_hours: f64,
    pub total_sessions: i64,
    pub db_path: String,
    pub games: Vec<GameAggregateStats>,
}

/// Genera una marca de tiempo en formato ISO-8601 (UTC).
pub fn current_iso_timestamp() -> String {
    let now = SystemTime::now();
    let duration = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = duration.as_secs();

    // Cálculo de componentes de fecha UTC
    let seconds_in_day = 86400;
    let days = (total_secs / seconds_in_day) as i64;
    let secs_of_day = (total_secs % seconds_in_day) as u32;

    let hours = secs_of_day / 3600;
    let minutes = (secs_of_day % 3600) / 60;
    let seconds = secs_of_day % 60;

    // Algoritmo de calendario civil de días desde 1970-01-01
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, hours, minutes, seconds)
}

/// Gestor de base de datos de telemetría SQLite.
pub struct TelemetryDatabase {
    conn: Connection,
    db_path: PathBuf,
}

impl TelemetryDatabase {
    /// Determina la ruta canónica de la base de datos de usuario respetando XDG.
    pub fn resolve_db_path() -> PathBuf {
        if let Ok(custom) = env::var("TOUHOU_TELEMETRY_DB") {
            let p = PathBuf::from(custom);
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            return p;
        }

        let base_dir = if let Ok(data_dir) = env::var("TOUHOU_DATA_DIR") {
            PathBuf::from(data_dir)
        } else if let Ok(xdg_data) = env::var("XDG_DATA_HOME") {
            PathBuf::from(xdg_data).join("touhou-launcher")
        } else if let Ok(home) = env::var("HOME") {
            PathBuf::from(home).join(".local").join("share").join("touhou-launcher")
        } else {
            env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join("data")
        };

        let _ = fs::create_dir_all(&base_dir);
        base_dir.join("telemetry.db")
    }

    /// Abre o inicializa la base de datos en la ruta predeterminada del usuario.
    pub fn open_default() -> Result<Self> {
        let path = Self::resolve_db_path();
        Self::open(&path)
    }

    /// Abre o inicializa la base de datos en una ruta específica.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let conn = Connection::open(&path_buf)?;

        // Optimizaciones de concurrencia y durabilidad SQLite para aplicaciones de escritorio
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        let _ = conn.pragma_update(None, "foreign_keys", "ON");

        let db = Self {
            conn,
            db_path: path_buf,
        };
        db.init_schema()?;
        Ok(db)
    }

    /// Crea las tablas e índices necesarios si no existen.
    pub fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS play_stats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id TEXT NOT NULL,
                play_time_seconds INTEGER NOT NULL DEFAULT 0,
                high_score INTEGER NOT NULL DEFAULT 0,
                difficulty TEXT NOT NULL DEFAULT 'Normal',
                launched_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_play_stats_game_id ON play_stats(game_id);
            CREATE INDEX IF NOT EXISTS idx_play_stats_launched ON play_stats(launched_at DESC);
            CREATE INDEX IF NOT EXISTS idx_play_stats_game_score ON play_stats(game_id, high_score DESC);
            "
        )?;
        Ok(())
    }

    /// Obtiene la ruta física donde se encuentra la base de datos.
    pub fn get_db_path(&self) -> &Path {
        &self.db_path
    }

    /// Inserta una nueva sesión de juego de manera atómica y segura.
    pub fn record_session(&self, session: &PlaySession) -> Result<PlaySessionRecord> {
        let launched_at = match &session.launched_at {
            Some(t) if !t.trim().is_empty() => t.clone(),
            _ => current_iso_timestamp(),
        };

        self.conn.execute(
            "INSERT INTO play_stats (game_id, play_time_seconds, high_score, difficulty, launched_at)
             VALUES (?1, ?2, ?3, ?4, ?5);",
            params![
                session.game_id,
                session.play_time_seconds,
                session.high_score,
                session.difficulty,
                launched_at,
            ],
        )?;

        let id = self.conn.last_insert_rowid();

        Ok(PlaySessionRecord {
            id,
            game_id: session.game_id.clone(),
            play_time_seconds: session.play_time_seconds,
            high_score: session.high_score,
            difficulty: session.difficulty.clone(),
            launched_at,
        })
    }

    /// Consulta estadísticas agregadas para un juego específico (tiempo total, high score histórico, etc.).
    pub fn get_game_stats(&self, game_id: &str) -> Result<Option<GameAggregateStats>> {
        let mut stmt = self.conn.prepare(
            "SELECT 
                COALESCE(SUM(play_time_seconds), 0) AS total_time,
                COALESCE(MAX(high_score), 0) AS max_score,
                COUNT(*) AS session_count,
                MAX(launched_at) AS last_time
             FROM play_stats
             WHERE game_id = ?1;",
        )?;

        let row_result = stmt.query_row(params![game_id], |row| {
            let total_time: i64 = row.get(0)?;
            let max_score: i64 = row.get(1)?;
            let session_count: i64 = row.get(2)?;
            let last_time: Option<String> = row.get(3)?;
            Ok((total_time, max_score, session_count, last_time))
        })?;

        let (total_time, max_score, session_count, last_time) = row_result;

        if session_count == 0 {
            return Ok(None);
        }

        // Obtener la dificultad más jugada o con mayor puntuación para este juego
        let mut diff_stmt = self.conn.prepare(
            "SELECT difficulty
             FROM play_stats
             WHERE game_id = ?1
             GROUP BY difficulty
             ORDER BY COUNT(*) DESC, MAX(high_score) DESC
             LIMIT 1;",
        )?;

        let favorite_difficulty: Option<String> = diff_stmt
            .query_row(params![game_id], |row| row.get(0))
            .optional()?;

        Ok(Some(GameAggregateStats {
            game_id: game_id.to_string(),
            total_play_time_seconds: total_time,
            total_play_time_minutes: total_time / 60,
            high_score: max_score,
            total_sessions: session_count,
            last_played: last_time,
            favorite_difficulty,
        }))
    }

    /// Consulta las estadísticas agregadas de todos los juegos registrados en la base de datos.
    pub fn get_all_game_stats(&self) -> Result<Vec<GameAggregateStats>> {
        let mut stmt = self.conn.prepare(
            "SELECT 
                game_id,
                COALESCE(SUM(play_time_seconds), 0) AS total_time,
                COALESCE(MAX(high_score), 0) AS max_score,
                COUNT(*) AS session_count,
                MAX(launched_at) AS last_time
             FROM play_stats
             GROUP BY game_id
             ORDER BY total_time DESC, max_score DESC;",
        )?;

        let rows = stmt.query_map([], |row| {
            let game_id: String = row.get(0)?;
            let total_time: i64 = row.get(1)?;
            let max_score: i64 = row.get(2)?;
            let session_count: i64 = row.get(3)?;
            let last_time: Option<String> = row.get(4)?;
            Ok((game_id, total_time, max_score, session_count, last_time))
        })?;

        let mut results = Vec::new();
        for r in rows {
            let (game_id, total_time, max_score, session_count, last_time) = r?;

            let mut diff_stmt = self.conn.prepare(
                "SELECT difficulty
                 FROM play_stats
                 WHERE game_id = ?1
                 GROUP BY difficulty
                 ORDER BY COUNT(*) DESC, MAX(high_score) DESC
                 LIMIT 1;",
            )?;

            let favorite_difficulty: Option<String> = diff_stmt
                .query_row(params![&game_id], |row| row.get(0))
                .optional()?;

            results.push(GameAggregateStats {
                game_id,
                total_play_time_seconds: total_time,
                total_play_time_minutes: total_time / 60,
                high_score: max_score,
                total_sessions: session_count,
                last_played: last_time,
                favorite_difficulty,
            });
        }

        Ok(results)
    }

    /// Obtiene las sesiones más recientes registradas, opcionalmente filtradas por `game_id`.
    pub fn get_recent_sessions(
        &self,
        game_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<PlaySessionRecord>> {
        let limit_val = limit as i64;
        let mut results = Vec::new();

        if let Some(gid) = game_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, game_id, play_time_seconds, high_score, difficulty, launched_at
                 FROM play_stats
                 WHERE game_id = ?1
                 ORDER BY id DESC
                 LIMIT ?2;",
            )?;
            let rows = stmt.query_map(params![gid, limit_val], |row| {
                Ok(PlaySessionRecord {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    play_time_seconds: row.get(2)?,
                    high_score: row.get(3)?,
                    difficulty: row.get(4)?,
                    launched_at: row.get(5)?,
                })
            })?;
            for r in rows {
                results.push(r?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, game_id, play_time_seconds, high_score, difficulty, launched_at
                 FROM play_stats
                 ORDER BY id DESC
                 LIMIT ?1;",
            )?;
            let rows = stmt.query_map(params![limit_val], |row| {
                Ok(PlaySessionRecord {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    play_time_seconds: row.get(2)?,
                    high_score: row.get(3)?,
                    difficulty: row.get(4)?,
                    launched_at: row.get(5)?,
                })
            })?;
            for r in rows {
                results.push(r?);
            }
        }

        Ok(results)
    }

    /// Retorna una vista general completa de la telemetría del launcher.
    pub fn get_overview(&self) -> Result<GlobalTelemetryOverview> {
        let games = self.get_all_game_stats()?;
        let total_games = games.len() as i64;
        let total_seconds: i64 = games.iter().map(|g| g.total_play_time_seconds).sum();
        let total_sessions: i64 = games.iter().map(|g| g.total_sessions).sum();
        let total_hours = (total_seconds as f64) / 3600.0;

        Ok(GlobalTelemetryOverview {
            total_games_tracked: total_games,
            total_play_time_seconds: total_seconds,
            total_play_time_hours: (total_hours * 100.0).round() / 100.0,
            total_sessions,
            db_path: self.get_db_path().to_string_lossy().to_string(),
            games,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_in_memory_telemetry() {
        let conn = Connection::open_in_memory().unwrap();
        let db = TelemetryDatabase {
            conn,
            db_path: PathBuf::from(":memory:"),
        };
        db.init_schema().unwrap();

        // 1. Insertar sesiones de juego
        let s1 = PlaySession {
            game_id: "th06".into(),
            play_time_seconds: 300,
            high_score: 50_000_000,
            difficulty: "Normal".into(),
            launched_at: Some("2026-11-16T12:00:00Z".into()),
        };
        let r1 = db.record_session(&s1).unwrap();
        assert_eq!(r1.id, 1);

        let s2 = PlaySession {
            game_id: "th06".into(),
            play_time_seconds: 600,
            high_score: 120_000_000,
            difficulty: "Hard".into(),
            launched_at: Some("2026-11-16T13:00:00Z".into()),
        };
        db.record_session(&s2).unwrap();

        let s3 = PlaySession {
            game_id: "th12".into(),
            play_time_seconds: 1200,
            high_score: 350_000_000,
            difficulty: "Lunatic".into(),
            launched_at: None,
        };
        db.record_session(&s3).unwrap();

        // 2. Verificar estadísticas agregadas por juego
        let stats_th06 = db.get_game_stats("th06").unwrap().expect("th06 stats");
        assert_eq!(stats_th06.total_play_time_seconds, 900);
        assert_eq!(stats_th06.high_score, 120_000_000);
        assert_eq!(stats_th06.total_sessions, 2);

        let stats_th12 = db.get_game_stats("th12").unwrap().expect("th12 stats");
        assert_eq!(stats_th12.total_play_time_seconds, 1200);
        assert_eq!(stats_th12.high_score, 350_000_000);
        assert_eq!(stats_th12.total_sessions, 1);

        // 3. Verificar juego inexistente
        let empty = db.get_game_stats("th99").unwrap();
        assert!(empty.is_none());

        // 4. Verificar resumen global
        let overview = db.get_overview().unwrap();
        assert_eq!(overview.total_games_tracked, 2);
        assert_eq!(overview.total_play_time_seconds, 2100);
        assert_eq!(overview.total_sessions, 3);

        // 5. Verificar sesiones recientes
        let recent = db.get_recent_sessions(Some("th06"), 5).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].high_score, 120_000_000);
    }
}
