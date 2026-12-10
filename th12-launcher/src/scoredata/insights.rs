//! Frases de resumen derivadas solo de los datos (sin valoraciones inventadas)
//! y agregación de las sesiones del launcher por semana.

use super::th10_family::{ScoreData, LEVELS};
use serde::Serialize;

/// Partidas mínimas para hablar de preferencias.
const MIN_PLAYS: u32 = 5;
/// Intentos mínimos para considerar difícil una carta.
const MIN_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Insight {
    pub kind: &'static str,
    pub text: String,
}

fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn format_duration(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    match (h, m) {
        (0, m) => format!("{} min", m),
        (h, 0) => format!("{} h", h),
        (h, m) => format!("{} h {} min", h, m),
    }
}

pub fn insights(d: &ScoreData) -> Vec<Insight> {
    let mut out = Vec::new();
    let mut push = |kind: &'static str, text: String| out.push(Insight { kind, text });

    if let Some(best) = d
        .rankings
        .iter()
        .flat_map(|r| r.entries.iter().map(move |e| (e, r)))
        .max_by_key(|(e, _)| e.score)
    {
        push(
            "best",
            format!("Tu mejor puntuación: {} ({}, {}).", group_thousands(best.0.score), best.1.level, best.1.character),
        );
    }

    let plays: u32 = d.per_character.iter().map(|c| c.plays).sum();
    if plays >= MIN_PLAYS {
        if let Some(fav) = d.per_character.iter().max_by_key(|c| c.plays) {
            let pct = fav.plays * 100 / plays;
            if pct >= 40 {
                push("character", format!("Juegas sobre todo con {} ({} % de tus {} partidas).", fav.character, pct, plays));
            }
        }
    }

    let clears: Vec<String> = LEVELS
        .iter()
        .zip(d.total.clears.iter())
        .filter(|(_, n)| **n > 0)
        .map(|(lv, n)| format!("{} ×{}", lv, n))
        .collect();
    if !clears.is_empty() {
        push("clears", format!("Juegos completados: {}.", clears.join(", ")));
    } else if d.total.plays >= MIN_PLAYS {
        push("clears", format!("Aún no hay ningún juego completado en {} partidas.", d.total.plays));
    }

    let mut hard: Vec<_> = d.spellcards.iter().filter(|c| c.attempts >= MIN_ATTEMPTS).collect();
    hard.sort_by(|a, b| {
        (a.captures as f64 / a.attempts as f64)
            .partial_cmp(&(b.captures as f64 / b.attempts as f64))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.attempts.cmp(&a.attempts))
    });
    if let Some(c) = hard.first() {
        push(
            "spellcard",
            format!("Carta con menos capturas: {} ({} de {} intentos).", c.name, c.captures, c.attempts),
        );
    }

    if d.total.play_time_seconds >= 60 {
        push("time", format!("Tiempo en partida según el juego: {}.", format_duration(d.total.play_time_seconds)));
    }
    out
}

/// Segundos desde 1970 de una fecha ISO `AAAA-MM-DDTHH:MM:SS…` (UTC).
pub fn parse_iso_utc(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (h, mi, se) = (n(11..13).unwrap_or(0), n(14..16).unwrap_or(0), n(17..19).unwrap_or(0));
    // Días desde la época (algoritmo civil de Howard Hinnant).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3_600 + mi * 60 + se)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeekBucket {
    /// 0 = últimos 7 días, 1 = la semana anterior…
    pub weeks_ago: u32,
    pub seconds: u64,
    pub sessions: u32,
}

/// Sesiones del launcher `(inicio ISO, segundos)` agrupadas en `weeks` semanas.
pub fn weekly(sessions: &[(String, i64)], now: i64, weeks: u32) -> Vec<WeekBucket> {
    let mut out: Vec<WeekBucket> = (0..weeks).map(|w| WeekBucket { weeks_ago: w, seconds: 0, sessions: 0 }).collect();
    for (when, secs) in sessions {
        let Some(t) = parse_iso_utc(when) else { continue };
        let age = now - t;
        if age < 0 {
            continue;
        }
        let w = (age / (7 * 86_400)) as u32;
        if let Some(b) = out.get_mut(w as usize) {
            b.seconds += (*secs).max(0) as u64;
            b.sessions += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scoredata::th10_family::{CharacterSummary, Ranking, RankingEntry, SpellCard};

    fn chara(name: &str, plays: u32) -> CharacterSummary {
        CharacterSummary { character: name.into(), plays, clears: [0; 5], play_time_seconds: 0 }
    }

    fn data() -> ScoreData {
        ScoreData {
            game_id: "th12",
            characters: vec![],
            rankings: vec![Ranking {
                character: "Sanae A".into(),
                level: "Normal",
                entries: vec![RankingEntry { score: 12_345_670, name: "FXIZ".into(), stage_progress: 8, continues: 0, date: 1, slow_rate: 0.0 }],
            }],
            per_character: vec![chara("Reimu A", 2), chara("Sanae A", 8), chara("Marisa B", 0)],
            total: CharacterSummary { character: "Total".into(), plays: 10, clears: [0, 3, 1, 0, 0], play_time_seconds: 4_500 },
            spellcards: vec![
                SpellCard { id: 1, name: "Fácil".into(), level: "Normal", attempts: 10, captures: 9 },
                SpellCard { id: 2, name: "Difícil".into(), level: "Normal", attempts: 12, captures: 1 },
                SpellCard { id: 3, name: "Pocos intentos".into(), level: "Hard", attempts: 2, captures: 0 },
            ],
            practice: vec![],
        }
    }

    #[test]
    fn test_frases_solo_con_hechos() {
        let t: Vec<String> = insights(&data()).into_iter().map(|i| i.text).collect();
        assert_eq!(
            t,
            vec![
                "Tu mejor puntuación: 12.345.670 (Normal, Sanae A).",
                "Juegas sobre todo con Sanae A (80 % de tus 10 partidas).",
                "Juegos completados: Normal ×3, Hard ×1.",
                "Carta con menos capturas: Difícil (1 de 12 intentos).",
                "Tiempo en partida según el juego: 1 h 15 min.",
            ]
        );
    }

    #[test]
    fn test_sin_datos_suficientes_no_se_concluye() {
        let mut d = data();
        d.per_character = vec![chara("Reimu A", 2), chara("Sanae A", 1)];
        d.total.plays = 3;
        d.total.clears = [0; 5];
        d.spellcards.retain(|c| c.attempts < 5);
        d.rankings.clear();
        d.total.play_time_seconds = 30;
        assert!(insights(&d).is_empty());
    }

    #[test]
    fn test_fechas_y_semanas() {
        assert_eq!(parse_iso_utc("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(parse_iso_utc("2026-12-06T13:26:30Z"), Some(1_796_563_590));
        assert_eq!(parse_iso_utc("basura"), None);
        let now = parse_iso_utc("2026-12-10T12:00:00Z").unwrap();
        let s = vec![
            ("2026-12-09T10:00:00Z".to_string(), 600),
            ("2026-12-08T10:00:00Z".to_string(), 300),
            ("2026-12-01T10:00:00Z".to_string(), 120),
            ("2025-01-01T10:00:00Z".to_string(), 999),
        ];
        let w = weekly(&s, now, 8);
        assert_eq!((w[0].seconds, w[0].sessions), (900, 2));
        assert_eq!((w[1].seconds, w[1].sessions), (120, 1));
        assert_eq!(w.iter().map(|b| b.sessions).sum::<u32>(), 3);
    }

    #[test]
    fn test_formatos() {
        assert_eq!(group_thousands(1_234_560), "1.234.560");
        assert_eq!(format_duration(59 * 60), "59 min");
        assert_eq!(format_duration(7200), "2 h");
    }
}
