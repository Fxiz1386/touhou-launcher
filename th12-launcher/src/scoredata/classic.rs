//! TH06, TH07 y TH08: formato clásico de `score.dat`.
//!
//! Formato según ThScoreFileConverter (y-iihoshi, BSD-2-Clause), reimplementado
//! y verificado con archivos reales. A diferencia de TH10+ no hay checksum por
//! capítulo; se valida el checksum de 16 bits del archivo, la cabecera, que los
//! capítulos terminen exactamente al final, el tamaño de cada tipo de capítulo
//! y el número de capítulos de personaje y de cartas (con números consecutivos).

use super::cp932_string;
use super::th10_family::{CharacterSummary, PracticeBest, Ranking, RankingEntry, ScoreData, SpellCard};
use crate::score::{decrypt_th_crypt_with, lzss_decompress};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Th06,
    Th07,
    Th08,
}

struct ClassicLayout {
    game_id: &'static str,
    kind: Kind,
    characters: &'static [&'static str],
    levels: &'static [&'static str],
    cards: usize,
    /// Capítulos de personaje (CLRD) esperados.
    clear_chapters: usize,
    /// (firma, tamaño total del capítulo).
    chapter_sizes: &'static [(&'static [u8; 4], usize)],
}

const L5: &[&str] = &["Easy", "Normal", "Hard", "Lunatic", "Extra"];
/// Fases de TH08 en el orden del archivo (con las rutas A/B de la 4 y la final).
const TH08_STAGES: [&str; 9] = ["Fase 1", "Fase 2", "Fase 3", "Fase 4A", "Fase 4B", "Fase 5", "Final A", "Final B", "Extra"];

const LAYOUTS: &[ClassicLayout] = &[
    ClassicLayout {
        game_id: "th06",
        kind: Kind::Th06,
        characters: &["Reimu A", "Reimu B", "Marisa A", "Marisa B"],
        levels: L5,
        cards: 64,
        clear_chapters: 4,
        chapter_sizes: &[(b"TH6K", 0x0C), (b"HSCR", 0x1C), (b"CLRD", 0x18), (b"CATK", 0x40), (b"PSCR", 0x14)],
    },
    ClassicLayout {
        game_id: "th07",
        kind: Kind::Th07,
        characters: &["Reimu A", "Reimu B", "Marisa A", "Marisa B", "Sakuya A", "Sakuya B"],
        levels: &["Easy", "Normal", "Hard", "Lunatic", "Extra", "Phantasm"],
        cards: 141,
        clear_chapters: 6,
        chapter_sizes: &[
            (b"TH7K", 0x0C),
            (b"HSCR", 0x28),
            (b"CLRD", 0x1C),
            (b"CATK", 0x78),
            (b"PSCR", 0x18),
            (b"PLST", 0x160),
            (b"LSNM", 0x18),
            (b"VRSM", 0x1C),
        ],
    },
    ClassicLayout {
        game_id: "th08",
        kind: Kind::Th08,
        characters: &[
            "Reimu + Yukari",
            "Marisa + Alice",
            "Sakuya + Remilia",
            "Youmu + Yuyuko",
            "Reimu",
            "Yukari",
            "Marisa",
            "Alice",
            "Sakuya",
            "Remilia",
            "Youmu",
            "Yuyuko",
        ],
        levels: L5,
        cards: 222,
        // 12 personajes + Total.
        clear_chapters: 13,
        chapter_sizes: &[
            (b"TH8K", 0x0C),
            (b"HSCR", 0x168),
            (b"CLRD", 0x24),
            (b"CATK", 0x22C),
            (b"PSCR", 0x178),
            (b"FLSP", 0x20),
            (b"PLST", 0x228),
            (b"LSNM", 0x18),
            (b"VRSM", 0x1C),
        ],
    },
];

pub fn supports(game_id: &str) -> bool {
    LAYOUTS.iter().any(|l| l.game_id == game_id)
}

fn u16_at(b: &[u8], o: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(b.get(o..o + 2).ok_or("datos cortos")?.try_into().unwrap()))
}
fn u32_at(b: &[u8], o: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("datos cortos")?.try_into().unwrap()))
}
fn f32_at(b: &[u8], o: usize) -> Result<f32, String> {
    Ok(f32::from_le_bytes(b.get(o..o + 4).ok_or("datos cortos")?.try_into().unwrap()))
}
fn byte_at(b: &[u8], o: usize) -> Result<u8, String> {
    b.get(o).copied().ok_or_else(|| "datos cortos".to_string())
}

/// XOR con rotación desde el byte 2; devuelve si cuadra el checksum de 16 bits
/// (suma de los bytes descifrados desde el 4, comparada con el u16 en 2).
fn xor_decrypt(data: &mut [u8]) -> bool {
    let mut temp: u8 = 0;
    let mut checksum: u32 = 0;
    for i in 2..data.len() {
        temp = temp.wrapping_add(data[i - 1]);
        temp = temp.rotate_right(5);
        data[i] ^= temp;
        if i > 3 {
            checksum = checksum.wrapping_add(data[i] as u32);
        }
    }
    data.len() >= 4 && (checksum & 0xFFFF) as u16 == u16::from_le_bytes([data[2], data[3]])
}

/// Descifra, comprueba la cabecera y devuelve el cuerpo con los capítulos.
fn decode(bytes: &[u8], kind: Kind) -> Result<Vec<u8>, String> {
    let mut d = match kind {
        Kind::Th08 => decrypt_th_crypt_with(bytes, bytes.len(), 0x59, 0x79, 0x100, 0xC00),
        _ => bytes.to_vec(),
    };
    if d.len() < 28 && kind != Kind::Th06 || d.len() < 20 {
        return Err("archivo demasiado corto".into());
    }
    if !xor_decrypt(&mut d) {
        return Err("checksum incorrecto".into());
    }
    let version = u16_at(&d, 4)?;
    let size = u32_at(&d, 8)? as usize;
    let decoded_all = u32_at(&d, 16)? as usize;
    match kind {
        Kind::Th06 => {
            if version != 0x10 || size != 0x14 || decoded_all != d.len() {
                return Err("cabecera de TH06 no válida".into());
            }
            Ok(d[0x14..].to_vec())
        }
        Kind::Th07 | Kind::Th08 => {
            let expected_version = if kind == Kind::Th07 { 0x0B } else { 0x01 };
            let decoded_body = u32_at(&d, 20)? as usize;
            let encoded_body = u32_at(&d, 24)? as usize;
            if version != expected_version
                || size != 0x1C
                || decoded_all != size + decoded_body
                || size + encoded_body != d.len()
            {
                return Err("cabecera no válida".into());
            }
            let body = lzss_decompress(&d[0x1C..], decoded_body);
            if body.len() != decoded_body {
                return Err("descompresión incompleta".into());
            }
            Ok(body)
        }
    }
}

/// Capítulos (firma, datos sin la cabecera de 8 bytes) con tamaños validados.
fn chapters<'a>(body: &'a [u8], l: &ClassicLayout) -> Result<Vec<([u8; 4], &'a [u8])>, String> {
    let mut out = Vec::new();
    let mut o = 0;
    while o < body.len() {
        let sig: [u8; 4] = body.get(o..o + 4).ok_or("capítulo truncado")?.try_into().unwrap();
        let size = u16_at(body, o + 4)? as usize;
        let expected = l
            .chapter_sizes
            .iter()
            .find(|(s, _)| **s == sig)
            .map(|(_, n)| *n)
            .ok_or_else(|| format!("capítulo desconocido {:?}", String::from_utf8_lossy(&sig)))?;
        if size != expected || o + size > body.len() {
            return Err(format!("capítulo {} con tamaño {} no esperado", String::from_utf8_lossy(&sig), size));
        }
        out.push((sig, &body[o + 8..o + size]));
        o += size;
    }
    Ok(out)
}

/// Fase alcanzada en la escala común (1–6, 7 Extra, 8 completado, 10 Phantasm).
fn stage_progress(kind: Kind, raw: u8) -> u8 {
    match (kind, raw) {
        (_, 99) => 8,
        (Kind::Th07, 8) => 10,
        // TH08 empieza en 0 (fase 1) y tiene 4A/4B y 6A/6B.
        (Kind::Th08, r) => match r {
            0..=2 => r + 1,
            3 | 4 => 4,
            5 => 5,
            6 | 7 => 6,
            8 => 7,
            _ => 0,
        },
        (_, r) if r <= 7 => r,
        _ => 0,
    }
}

/// «mm/dd» de TH07/TH08 (6 bytes terminados en NUL).
fn date_label(b: &[u8]) -> Option<String> {
    let s = cp932_string(b);
    (s.len() == 5 && s.as_bytes()[2] == b'/').then_some(s)
}

/// h, m, s, ms → segundos.
fn hms(b: &[u8], o: usize) -> Result<u64, String> {
    let h = u32_at(b, o)? as u64;
    let m = u32_at(b, o + 4)? as u64;
    let s = u32_at(b, o + 8)? as u64;
    Ok(h * 3600 + m * 60 + s)
}

pub fn parse(game_id: &str, bytes: &[u8]) -> Result<ScoreData, String> {
    let l = LAYOUTS.iter().find(|l| l.game_id == game_id).ok_or("juego no soportado")?;
    let body = decode(bytes, l.kind)?;
    let chs = chapters(&body, l)?;
    let count = |sig: &[u8; 4]| chs.iter().filter(|(s, _)| s == sig).count();
    if count(b"CLRD") != l.clear_chapters {
        return Err("faltan capítulos de personaje".into());
    }
    if count(b"CATK") != l.cards {
        return Err("faltan capítulos de cartas".into());
    }
    let n_chars = l.characters.len();
    let chara_name = |i: u8| l.characters.get(i as usize).copied().unwrap_or("?").to_string();
    let level_name = |i: u8| l.levels.get(i as usize).copied();

    // Ranking (HSCR): una entrada por partida guardada.
    let mut rankings: Vec<Ranking> = Vec::new();
    for (_, d) in chs.iter().filter(|(s, _)| s == b"HSCR") {
        let (score, chara, level, progress, name, date_lbl, slow, continues, misses, bombs) = match l.kind {
            Kind::Th06 => (
                u32_at(d, 4)? as u64,
                byte_at(d, 8)?,
                byte_at(d, 9)?,
                byte_at(d, 10)?,
                cp932_string(&d[11..20]),
                None,
                0.0,
                0,
                None,
                None,
            ),
            Kind::Th07 | Kind::Th08 => (
                u32_at(d, 4)? as u64 * 10,
                byte_at(d, 12)?,
                byte_at(d, 13)?,
                byte_at(d, 14)?,
                cp932_string(&d[15..24]),
                date_label(&d[24..30]),
                f32_at(d, 8)?,
                u16_at(d, 30)? as u8,
                if l.kind == Kind::Th08 { Some(u32_at(d, 104)?) } else { None },
                if l.kind == Kind::Th08 { Some(u32_at(d, 108)?) } else { None },
            ),
        };
        let Some(level) = level_name(level) else { continue };
        if chara as usize >= n_chars || score == 0 {
            continue;
        }
        let entry = RankingEntry {
            score,
            name,
            stage_progress: stage_progress(l.kind, progress),
            continues,
            date: 0,
            slow_rate: slow,
            date_label: date_lbl,
            misses,
            bombs,
            season: None,
        };
        let character = chara_name(chara);
        match rankings.iter_mut().find(|r| r.character == character && r.level == level) {
            Some(r) => r.entries.push(entry),
            None => rankings.push(Ranking { character, level, entries: vec![entry] }),
        }
    }
    for r in &mut rankings {
        r.entries.sort_by(|a, b| b.score.cmp(&a.score));
        r.entries.truncate(10);
    }

    // Cartas (CATK): números consecutivos como comprobación de alineación.
    let mut spellcards: Vec<SpellCard> = Vec::new();
    let mut ids: Vec<u32> = Vec::new();
    for (_, d) in chs.iter().filter(|(s, _)| s == b"CATK") {
        let (id, name, level, attempts, captures, practice_attempts, practice_captures) = match l.kind {
            Kind::Th06 => (
                u16_at(d, 8)? as u32 + 1,
                cp932_string(&d[16..52]),
                "",
                u16_at(d, 52)? as u32,
                u16_at(d, 54)? as u32,
                0,
                0,
            ),
            // Contadores por personaje; el índice 6 es el total.
            Kind::Th07 => (
                u16_at(d, 32)? as u32 + 1,
                cp932_string(&d[35..83]),
                "",
                u16_at(d, 84 + 6 * 2)? as u32,
                u16_at(d, 98 + 6 * 2)? as u32,
                0,
                0,
            ),
            // Carrera de historia (232) y de práctica (388); índice 12 = total.
            Kind::Th08 => (
                u16_at(d, 4)? as u32 + 1,
                cp932_string(&d[8..56]),
                match byte_at(d, 7)? {
                    5 => "Last Word",
                    lv => level_name(lv).unwrap_or(""),
                },
                u32_at(d, 232 + 52 + 12 * 4)?,
                u32_at(d, 232 + 104 + 12 * 4)?,
                u32_at(d, 388 + 52 + 12 * 4)?,
                u32_at(d, 388 + 104 + 12 * 4)?,
            ),
        };
        ids.push(id);
        if attempts > 0 || practice_attempts > 0 {
            spellcards.push(SpellCard {
                id,
                name,
                level,
                attempts,
                captures: captures.min(attempts),
                practice_attempts,
                practice_captures: practice_captures.min(practice_attempts),
            });
        }
    }
    ids.sort_unstable();
    if ids != (1..=l.cards as u32).collect::<Vec<_>>() {
        return Err("los números de carta no son consecutivos".into());
    }
    spellcards.sort_by_key(|c| c.id);

    // Partidas, clears y tiempo (PLST; TH06 no lo guarda).
    let has_play_counts = l.kind != Kind::Th06;
    let mut per_character: Vec<CharacterSummary> = l
        .characters
        .iter()
        .map(|c| CharacterSummary { character: c.to_string(), plays: 0, clears: vec![0; l.levels.len()], play_time_seconds: 0 })
        .collect();
    let mut total = CharacterSummary {
        character: "Total".into(),
        plays: 0,
        clears: vec![0; l.levels.len()],
        play_time_seconds: 0,
    };
    if let Some((_, d)) = chs.iter().find(|(s, _)| s == b"PLST") {
        total.play_time_seconds = hms(d, 20)?;
        let entry = if l.kind == Kind::Th07 { 44 } else { 68 };
        for lv in 0..l.levels.len() {
            let base = 36 + lv * entry;
            for (c, summary) in per_character.iter_mut().enumerate() {
                summary.plays += u32_at(d, base + 4 + c * 4)?;
            }
            // TotalClear va tras las partidas por personaje (y, en TH07, el
            // total de reintentos; en TH08, un campo sin uso).
            let clear_off = base + 4 + n_chars * 4 + 4;
            total.clears[lv] = u32_at(d, clear_off)?;
        }
        total.plays = per_character.iter().map(|c| c.plays).sum();
    }

    // Práctica: TH06 (sin ÷10, como su ranking) y TH08 (÷10 documentado).
    let mut practice: Vec<PracticeBest> = Vec::new();
    let mut push_practice = |level: &'static str, stage: u8, stage_label: String, score: u64, character: String| {
        if score == 0 {
            return;
        }
        match practice.iter_mut().find(|p| p.level == level && p.stage == stage) {
            Some(p) if p.score >= score => {}
            Some(p) => {
                p.score = score;
                p.character = character;
            }
            None => practice.push(PracticeBest { level, stage, stage_label, score, character }),
        }
    };
    let classic_stage = |i: u8| if i < 6 { format!("Fase {}", i + 1) } else { "Extra".to_string() };
    for (_, d) in chs.iter().filter(|(s, _)| s == b"PSCR") {
        match l.kind {
            Kind::Th06 => {
                if let Some(level) = level_name(byte_at(d, 9)?) {
                    let st = byte_at(d, 10)?;
                    push_practice(level, st + 1, classic_stage(st), u32_at(d, 4)? as u64, chara_name(byte_at(d, 8)?));
                }
            }
            Kind::Th08 => {
                let chara = chara_name(byte_at(d, 364)?);
                for stage in 0..9u8 {
                    for lv in 0..5u8 {
                        let i = stage as usize * 5 + lv as usize;
                        let score = u32_at(d, 184 + i * 4)? as u64 * 10;
                        push_practice(L5[lv as usize], stage + 1, TH08_STAGES[stage as usize].to_string(), score, chara.clone());
                    }
                }
            }
            Kind::Th07 => {}
        }
    }

    Ok(ScoreData {
        game_id: l.game_id,
        characters: l.characters.iter().map(|s| s.to_string()).collect(),
        levels: l.levels.to_vec(),
        has_play_counts,
        rankings,
        per_character,
        total,
        spellcards,
        practice,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progreso_en_escala_comun() {
        assert_eq!(stage_progress(Kind::Th06, 99), 8);
        assert_eq!(stage_progress(Kind::Th06, 3), 3);
        assert_eq!(stage_progress(Kind::Th07, 8), 10);
        assert_eq!(stage_progress(Kind::Th08, 0), 1);
        assert_eq!(stage_progress(Kind::Th08, 4), 4);
        assert_eq!(stage_progress(Kind::Th08, 8), 7);
    }

    #[test]
    fn test_fecha_sin_ano() {
        assert_eq!(date_label(b"12/05\0").as_deref(), Some("12/05"));
        assert_eq!(date_label(b"\0\0\0\0\0\0"), None);
    }

    #[test]
    fn test_xor_detecta_corrupcion() {
        // Construye un archivo cuyo checksum cuadra cifrando a la inversa.
        let plain: Vec<u8> = (0..64u8).collect();
        let mut sum: u32 = 0;
        for &b in &plain[4..] {
            sum = sum.wrapping_add(b as u32);
        }
        let mut p = plain.clone();
        p[2..4].copy_from_slice(&(sum as u16).to_le_bytes());
        // Cifrado inverso del XOR con rotación.
        let mut enc = p.clone();
        let mut temp: u8 = 0;
        for i in 2..enc.len() {
            temp = temp.wrapping_add(p[i - 1]);
            temp = temp.rotate_right(5);
            enc[i] = p[i] ^ temp;
        }
        let mut ok = enc.clone();
        assert!(xor_decrypt(&mut ok));
        assert_eq!(ok, p);
        let mut bad = enc.clone();
        bad[40] ^= 0x55;
        assert!(!xor_decrypt(&mut bad));
    }

    /// Con los score.dat reales del equipo, si existen.
    #[test]
    fn test_archivos_reales_si_existen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../games");
        for l in LAYOUTS {
            let Ok(bytes) = std::fs::read(root.join(l.game_id).join("score.dat")) else { continue };
            let data = parse(l.game_id, &bytes).unwrap_or_else(|e| panic!("{}: {}", l.game_id, e));
            for c in &data.spellcards {
                assert!(c.captures <= c.attempts && (1..=l.cards as u32).contains(&c.id));
            }
            assert_eq!(data.total.clears.len(), data.levels.len());
        }
    }
}
