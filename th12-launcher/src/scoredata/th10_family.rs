//! TH10, TH11 y TH12: capítulos `CR` (uno por personaje + Total) y `ST`.
//!
//! Cuerpo de `CR`: personaje i32; ranking 5 dificultades × 10 entradas;
//! partidas i32; tiempo en fotogramas (60 fps) i32; clears 5 × i32;
//! práctica 4 dificultades × 6 fases × 8 bytes; cartas N × 144 bytes.

use super::{chapters, cp932_string, decode_file, Chapter};
use serde::Serialize;

pub struct Layout {
    pub game_id: &'static str,
    pub signature: &'static [u8; 4],
    pub cr_version: u16,
    pub cr_size: usize,
    /// 24 bytes en TH10; TH11+ añade 4 bytes desconocidos.
    pub score_entry_size: usize,
    pub cards: usize,
    pub characters: [&'static str; 6],
}

pub const LAYOUTS: &[Layout] = &[
    Layout {
        game_id: "th10",
        signature: b"TH10",
        cr_version: 0,
        cr_size: 0x437C,
        score_entry_size: 24,
        cards: 110,
        characters: ["Reimu A", "Reimu B", "Reimu C", "Marisa A", "Marisa B", "Marisa C"],
    },
    Layout {
        game_id: "th11",
        signature: b"TH11",
        cr_version: 0,
        cr_size: 0x68D4,
        score_entry_size: 28,
        cards: 175,
        characters: [
            "Reimu + Yukari",
            "Reimu + Suika",
            "Reimu + Aya",
            "Marisa + Alice",
            "Marisa + Patchouli",
            "Marisa + Nitori",
        ],
    },
    Layout {
        game_id: "th12",
        // La firma de TH12 es «TH21» (comprobado con archivos reales).
        signature: b"TH21",
        cr_version: 2,
        cr_size: 0x45F4,
        score_entry_size: 28,
        cards: 113,
        characters: ["Reimu A", "Reimu B", "Marisa A", "Marisa B", "Sanae A", "Sanae B"],
    },
];

pub fn layout_for(game_id: &str) -> Option<&'static Layout> {
    LAYOUTS.iter().find(|l| l.game_id == game_id)
}

pub const LEVELS: [&str; 5] = ["Easy", "Normal", "Hard", "Lunatic", "Extra"];
const PRACTICE_LEVELS: usize = 4;
const PRACTICE_STAGES: usize = 6;
const RANKING_ENTRIES: usize = 10;
const CARD_SIZE: usize = 144;
const PRACTICE_SIZE: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RankingEntry {
    pub score: u64,
    pub name: String,
    /// 1–6 fase, 7 Extra, 8 juego completado (0 = ninguna).
    pub stage_progress: u8,
    pub continues: u8,
    /// Fecha UNIX (0 = entrada por defecto del juego).
    pub date: u32,
    pub slow_rate: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ranking {
    pub character: String,
    pub level: &'static str,
    pub entries: Vec<RankingEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CharacterSummary {
    pub character: String,
    pub plays: u32,
    /// Clears por dificultad (orden de `LEVELS`).
    pub clears: [u32; 5],
    pub play_time_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpellCard {
    /// Número de carta del juego (1-based).
    pub id: u32,
    pub name: String,
    pub level: &'static str,
    pub attempts: u32,
    pub captures: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PracticeBest {
    pub level: &'static str,
    pub stage: u8,
    pub score: u64,
    pub character: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreData {
    pub game_id: &'static str,
    pub characters: Vec<String>,
    /// Solo entradas reales (con fecha), por personaje y dificultad.
    pub rankings: Vec<Ranking>,
    pub per_character: Vec<CharacterSummary>,
    /// Capítulo «Total» del juego.
    pub total: CharacterSummary,
    /// Cartas con al menos un intento (del capítulo Total).
    pub spellcards: Vec<SpellCard>,
    pub practice: Vec<PracticeBest>,
}

struct Reader<'a> {
    b: &'a [u8],
    o: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.o..self.o + n).ok_or("capítulo más corto de lo esperado")?;
        self.o += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

struct ClearData {
    chara: usize,
    rankings: Vec<Vec<RankingEntry>>,
    plays: u32,
    play_frames: u32,
    clears: [u32; 5],
    practice: Vec<(usize, usize, u64)>,
    cards: Vec<(u32, String, usize, u32, u32)>,
}

fn parse_clear(ch: &Chapter, l: &Layout) -> Result<ClearData, String> {
    let mut r = Reader { b: ch.body, o: 0 };
    let chara = r.u32()? as usize;
    if chara > 6 {
        return Err(format!("personaje {} fuera de rango", chara));
    }
    let mut rankings = Vec::new();
    for _ in 0..LEVELS.len() {
        let mut level = Vec::new();
        for _ in 0..RANKING_ENTRIES {
            let start = r.o;
            let score = r.u32()? as u64 * 10;
            let stage_progress = r.u8()?;
            let continues = r.u8()?;
            let name = cp932_string(r.take(10)?);
            let date = r.u32()?;
            let slow_rate = r.f32()?;
            r.o = start + l.score_entry_size;
            level.push(RankingEntry { score, name, stage_progress, continues, date, slow_rate });
        }
        rankings.push(level);
    }
    let plays = r.u32()?;
    let play_frames = r.u32()?;
    let mut clears = [0u32; 5];
    for c in clears.iter_mut() {
        *c = r.u32()?;
    }
    let mut practice = Vec::new();
    for level in 0..PRACTICE_LEVELS {
        for stage in 0..PRACTICE_STAGES {
            let score = r.u32()? as u64 * 10;
            r.take(PRACTICE_SIZE - 4)?;
            practice.push((level, stage, score));
        }
    }
    let mut cards = Vec::new();
    for _ in 0..l.cards {
        let raw = r.take(CARD_SIZE)?;
        let mut c = Reader { b: raw, o: 0x80 };
        let captures = c.u32()?;
        let attempts = c.u32()?;
        let id = c.u32()? + 1;
        let level = (c.u32()? as usize).min(LEVELS.len() - 1);
        cards.push((id, cp932_string(&raw[..0x80]), level, attempts, captures));
    }
    if r.o != ch.body.len() {
        return Err("el capítulo no termina donde se esperaba".into());
    }
    Ok(ClearData { chara, rankings, plays, play_frames, clears, practice, cards })
}

/// Lee y valida el `score.dat` de TH10/TH11/TH12.
pub fn parse(bytes: &[u8], l: &Layout) -> Result<ScoreData, String> {
    let decoded = decode_file(bytes, l.signature)?;
    let chs = chapters(&decoded)?;
    let mut clears: Vec<ClearData> = Vec::new();
    for ch in chs.iter().filter(|c| &c.signature == b"CR") {
        if ch.version != l.cr_version || ch.size != l.cr_size {
            return Err(format!("capítulo CR v{} de {} bytes no esperado", ch.version, ch.size));
        }
        clears.push(parse_clear(ch, l)?);
    }
    let mut seen: Vec<usize> = clears.iter().map(|c| c.chara).collect();
    seen.sort_unstable();
    if seen != (0..=6).collect::<Vec<_>>() {
        return Err("faltan personajes en el archivo".into());
    }
    clears.sort_by_key(|c| c.chara);
    let name = |i: usize| l.characters.get(i).copied().unwrap_or("Total").to_string();

    let mut rankings = Vec::new();
    let mut practice: Vec<PracticeBest> = Vec::new();
    for cd in clears.iter().filter(|c| c.chara < 6) {
        for (lv, entries) in cd.rankings.iter().enumerate() {
            let real: Vec<RankingEntry> = entries.iter().filter(|e| e.date != 0).cloned().collect();
            if !real.is_empty() {
                rankings.push(Ranking { character: name(cd.chara), level: LEVELS[lv], entries: real });
            }
        }
        for &(lv, st, score) in &cd.practice {
            if score == 0 {
                continue;
            }
            match practice.iter_mut().find(|p| p.level == LEVELS[lv] && p.stage as usize == st + 1) {
                Some(p) if p.score >= score => {}
                Some(p) => {
                    p.score = score;
                    p.character = name(cd.chara);
                }
                None => practice.push(PracticeBest { level: LEVELS[lv], stage: st as u8 + 1, score, character: name(cd.chara) }),
            }
        }
    }
    practice.sort_by_key(|p| (LEVELS.iter().position(|l| *l == p.level), p.stage));

    let summary = |cd: &ClearData| CharacterSummary {
        character: name(cd.chara),
        plays: cd.plays,
        clears: cd.clears,
        play_time_seconds: cd.play_frames as u64 / 60,
    };
    // El juego no rellena partidas/tiempo/clears del capítulo «Total»: se
    // suman los personajes. Las cartas también se suman por personaje.
    let mut total = CharacterSummary { character: "Total".into(), plays: 0, clears: [0; 5], play_time_seconds: 0 };
    for cd in &clears[..6] {
        total.plays += cd.plays;
        total.play_time_seconds += cd.play_frames as u64 / 60;
        for (t, c) in total.clears.iter_mut().zip(cd.clears) {
            *t += c;
        }
    }
    let mut spellcards: Vec<SpellCard> = Vec::new();
    for cd in &clears[..6] {
        for c in cd.cards.iter().filter(|c| c.3 > 0) {
            match spellcards.iter_mut().find(|s| s.id == c.0) {
                Some(s) => {
                    s.attempts += c.3;
                    s.captures += c.4.min(c.3);
                }
                None => spellcards.push(SpellCard {
                    id: c.0,
                    name: c.1.clone(),
                    level: LEVELS[c.2],
                    attempts: c.3,
                    captures: c.4.min(c.3),
                }),
            }
        }
    }
    spellcards.sort_by_key(|c| c.id);

    Ok(ScoreData {
        game_id: l.game_id,
        characters: l.characters.iter().map(|s| s.to_string()).collect(),
        rankings,
        per_character: clears[..6].iter().map(summary).collect(),
        total,
        spellcards,
        practice,
    })
}

/// Mejor puntuación real del archivo (para la biblioteca).
pub fn best_score(data: &ScoreData) -> u64 {
    data.rankings.iter().flat_map(|r| r.entries.iter()).map(|e| e.score).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scoredata::test_util::chapter;

    /// Cuerpo `CR` sintético para TH12 con una entrada de ranking y una carta.
    fn cr_body(chara: u32, l: &Layout) -> Vec<u8> {
        let mut b = chara.to_le_bytes().to_vec();
        for lv in 0..5 {
            for rank in 0..10 {
                let mut e = vec![0u8; l.score_entry_size];
                if chara == 1 && lv == 1 && rank == 0 {
                    e[0..4].copy_from_slice(&123_456u32.to_le_bytes());
                    e[4] = 8; // clear
                    e[6..10].copy_from_slice(b"FXIZ");
                    e[16..20].copy_from_slice(&1_765_000_000u32.to_le_bytes());
                }
                b.extend(e);
            }
        }
        b.extend(7u32.to_le_bytes()); // partidas
        b.extend((3600u32 * 60).to_le_bytes()); // 1 h en fotogramas
        for c in [0u32, 2, 0, 0, 0] {
            b.extend(c.to_le_bytes());
        }
        for i in 0..24 {
            let score: u32 = if chara == 0 && i == 6 { 5000 } else { 0 };
            b.extend(score.to_le_bytes());
            b.extend([1, 1, 0, 0]);
        }
        for i in 0..l.cards {
            let mut card = vec![0u8; 144];
            if chara == 6 && i == 4 {
                card[..4].copy_from_slice(b"Test");
                card[0x80..0x84].copy_from_slice(&2u32.to_le_bytes()); // capturas
                card[0x84..0x88].copy_from_slice(&9u32.to_le_bytes()); // intentos
                card[0x88..0x8c].copy_from_slice(&4u32.to_le_bytes()); // id 0-based
                card[0x8c..0x90].copy_from_slice(&3u32.to_le_bytes()); // Lunatic
            }
            b.extend(card);
        }
        b
    }

    #[test]
    fn test_clear_data_tamano_exacto_y_campos() {
        for l in LAYOUTS {
            let body = cr_body(1, l);
            assert_eq!(body.len() + 12, l.cr_size, "{} tamaño CR", l.game_id);
        }
        let l = layout_for("th12").unwrap();
        let bytes = chapter(b"CR", 2, &cr_body(6, l));
        let ch = &crate::scoredata::chapters(&bytes).unwrap()[0];
        let cd = parse_clear(ch, l).unwrap();
        assert_eq!(cd.chara, 6);
        assert_eq!(cd.plays, 7);
        assert_eq!(cd.play_frames / 60, 3600);
        assert_eq!(cd.clears, [0, 2, 0, 0, 0]);
        let card = cd.cards.iter().find(|c| c.3 > 0).unwrap();
        assert_eq!((card.0, card.1.as_str(), card.2, card.3, card.4), (5, "Test", 3, 9, 2));
    }

    #[test]
    fn test_ranking_tiene_el_desplazamiento_de_cada_version() {
        for l in LAYOUTS {
            let bytes = chapter(b"CR", l.cr_version, &cr_body(1, l));
            let ch = &crate::scoredata::chapters(&bytes).unwrap()[0];
            let cd = parse_clear(ch, l).unwrap();
            let e = &cd.rankings[1][0];
            assert_eq!((e.score, e.name.as_str(), e.stage_progress, e.date), (1_234_560, "FXIZ", 8, 1_765_000_000), "{}", l.game_id);
            // La segunda entrada sigue alineada (sin datos).
            assert_eq!(cd.rankings[1][1].score, 0);
        }
    }

    /// Con los score.dat reales del equipo, si existen (se salta si no).
    #[test]
    fn test_archivos_reales_si_existen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../games");
        for (l, file) in LAYOUTS.iter().zip(["th10/scoreth10.dat", "th11/scoreth11.dat", "th12/scoreth12.dat"]) {
            let Ok(bytes) = std::fs::read(root.join(file)) else { continue };
            let data = parse(&bytes, l).unwrap_or_else(|e| panic!("{}: {}", l.game_id, e));
            for r in &data.rankings {
                for e in &r.entries {
                    assert!(e.score % 10 == 0 && e.date > 1_000_000_000, "{}: entrada rara {:?}", l.game_id, e);
                }
            }
            for c in &data.spellcards {
                assert!(c.captures <= c.attempts && (1..=l.cards as u32).contains(&c.id));
            }
            assert_eq!(data.total.plays, data.per_character.iter().map(|c| c.plays).sum::<u32>());
        }
    }
}
