//! TH10–TH18: capítulos `CR` (uno por personaje + Total) y `ST`.
//!
//! El cuerpo de `CR` cambia de orden según la entrega (ver `Order`):
//! ranking (niveles × 10 entradas), partidas, tiempo, clears por nivel,
//! marcas de clear (TH13+), práctica (niveles × fases × 8 bytes) y cartas.
//! Los tamaños se verificaron con archivos reales: los números de carta
//! guardados son consecutivos y cada capítulo acaba donde debe.

use super::{chapters, cp932_string, decode_file, Chapter};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFormat {
    /// Nombre 0x80, capturas, intentos, id, nivel (144 bytes).
    V10,
    /// Nombre 0x80, capturas, capturas práctica, intentos, intentos práctica,
    /// id, nivel, mejor puntuación en práctica (156 bytes).
    V13,
    /// Como V13 con nombre de 0xC0 (220 bytes, TH18).
    V18,
}

/// Orden de los bloques del cuerpo `CR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// TH10–TH14: ranking, partidas, tiempo, clears, [marcas], práctica, cartas.
    Classic,
    /// TH16–TH17: ranking, cartas, partidas, tiempo, u32, clears, marcas, práctica.
    CardsFirst,
    /// TH18: como CardsFirst con 10 cartas extra (sin uso) y bloques sin
    /// documentar alrededor de la práctica.
    Th18,
    /// TH15: dos modos (Pointdevice, Legacy), cada uno con ranking, 0x140
    /// bytes, cartas, partidas, tiempo y clears; después la práctica.
    Th15Modes,
}

/// Unidad del tiempo de juego guardado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    /// Fotogramas a 60 fps (TH10–TH14).
    Frames60,
    /// Centésimas de segundo (TH15+).
    Centis,
}

pub struct Layout {
    pub game_id: &'static str,
    pub signature: &'static [u8; 4],
    pub cr_version: u16,
    pub cr_size: usize,
    /// 24 bytes en TH10; TH11+ añade 4 bytes desconocidos.
    pub score_entry_size: usize,
    pub characters: &'static [&'static str],
    /// Niveles del ranking y de los clears en el orden del archivo.
    /// `""` = hueco sin usar; `"Total"` = agregado del juego (se omite).
    pub levels: &'static [&'static str],
    /// TH13+: tras los clears hay una marca por nivel.
    pub clear_flags: bool,
    /// Práctica: (niveles, fases). Las fases 7 y 8 son Extra y Overdrive.
    pub practice: (usize, usize),
    pub card_format: CardFormat,
    pub order: Order,
    pub time_unit: TimeUnit,
    /// Nombre del nivel según el campo «nivel» de cada carta.
    pub card_levels: &'static [&'static str],
    pub cards: usize,
}

const L5: &[&str] = &["Easy", "Normal", "Hard", "Lunatic", "Extra"];
/// TH14+: el sexto nivel no se usa y el séptimo es el Total.
const L7_NOT_USED: &[&str] = &["Easy", "Normal", "Hard", "Lunatic", "Extra", "", "Total"];

/// Modos de TH15 en el orden del archivo.
const TH15_MODES: [&str; 2] = ["Pointdevice", "Legacy"];
/// Bytes sin documentar entre el ranking y las cartas de cada modo de TH15.
const TH15_GAP: usize = 0x140;
/// TH18: cartas extra sin uso tras las 97, bloque antes de la práctica y relleno final.
const TH18_EXTRA_CARDS: usize = 10;
const TH18_GAP_BEFORE_PRACTICE: usize = 0xCA08;
const TH18_TAIL: usize = 0x120;

pub const LAYOUTS: &[Layout] = &[
    Layout {
        game_id: "th10",
        signature: b"TH10",
        cr_version: 0,
        cr_size: 0x437C,
        score_entry_size: 24,
        characters: &["Reimu A", "Reimu B", "Reimu C", "Marisa A", "Marisa B", "Marisa C"],
        levels: L5,
        clear_flags: false,
        practice: (4, 6),
        card_format: CardFormat::V10,
        order: Order::Classic,
        time_unit: TimeUnit::Frames60,
        card_levels: L5,
        cards: 110,
    },
    Layout {
        game_id: "th11",
        signature: b"TH11",
        cr_version: 0,
        cr_size: 0x68D4,
        score_entry_size: 28,
        characters: &[
            "Reimu + Yukari",
            "Reimu + Suika",
            "Reimu + Aya",
            "Marisa + Alice",
            "Marisa + Patchouli",
            "Marisa + Nitori",
        ],
        levels: L5,
        clear_flags: false,
        practice: (4, 6),
        card_format: CardFormat::V10,
        order: Order::Classic,
        time_unit: TimeUnit::Frames60,
        card_levels: L5,
        cards: 175,
    },
    Layout {
        game_id: "th12",
        // La firma de TH12 es «TH21» (comprobado con archivos reales).
        signature: b"TH21",
        cr_version: 2,
        cr_size: 0x45F4,
        score_entry_size: 28,
        characters: &["Reimu A", "Reimu B", "Marisa A", "Marisa B", "Sanae A", "Sanae B"],
        levels: L5,
        clear_flags: false,
        practice: (4, 6),
        card_format: CardFormat::V10,
        order: Order::Classic,
        time_unit: TimeUnit::Frames60,
        card_levels: L5,
        cards: 113,
    },
    Layout {
        game_id: "th13",
        signature: b"TH31",
        cr_version: 1,
        cr_size: 0x56DC,
        score_entry_size: 28,
        characters: &["Reimu", "Marisa", "Sanae", "Youmu"],
        levels: &["Easy", "Normal", "Hard", "Lunatic", "Extra", "Overdrive", "Total"],
        clear_flags: true,
        practice: (6, 8),
        card_format: CardFormat::V13,
        order: Order::Classic,
        time_unit: TimeUnit::Frames60,
        card_levels: &["Easy", "Normal", "Hard", "Lunatic", "Extra", "Overdrive"],
        cards: 127,
    },
    Layout {
        game_id: "th14",
        signature: b"TH41",
        cr_version: 1,
        cr_size: 0x5298,
        score_entry_size: 28,
        characters: &["Reimu A", "Reimu B", "Marisa A", "Marisa B", "Sakuya A", "Sakuya B"],
        levels: &["Easy", "Normal", "Hard", "Lunatic", "Extra", "", "Total"],
        clear_flags: true,
        practice: (6, 8),
        card_format: CardFormat::V13,
        order: Order::Classic,
        time_unit: TimeUnit::Frames60,
        card_levels: L5,
        cards: 120,
    },
    Layout {
        game_id: "th15",
        signature: b"TH51",
        cr_version: 1,
        cr_size: 0xA4A0,
        score_entry_size: 32,
        characters: &["Reimu", "Marisa", "Sanae", "Reisen"],
        levels: &["Easy", "Normal", "Hard", "Lunatic", "Extra", "Total"],
        clear_flags: true,
        practice: (6, 8),
        card_format: CardFormat::V13,
        order: Order::Th15Modes,
        time_unit: TimeUnit::Centis,
        card_levels: L5,
        cards: 119,
    },
    Layout {
        game_id: "th16",
        signature: b"TH61",
        cr_version: 1,
        cr_size: 0x5318,
        score_entry_size: 32,
        characters: &["Reimu", "Cirno", "Aya", "Marisa"],
        levels: L7_NOT_USED,
        clear_flags: true,
        practice: (6, 8),
        card_format: CardFormat::V13,
        order: Order::CardsFirst,
        time_unit: TimeUnit::Centis,
        card_levels: L5,
        cards: 119,
    },
    Layout {
        game_id: "th17",
        signature: b"TH71",
        cr_version: 2,
        cr_size: 0x4820,
        score_entry_size: 32,
        characters: &[
            "Reimu (lobo)",
            "Reimu (nutria)",
            "Reimu (águila)",
            "Marisa (lobo)",
            "Marisa (nutria)",
            "Marisa (águila)",
            "Youmu (lobo)",
            "Youmu (nutria)",
            "Youmu (águila)",
        ],
        levels: L7_NOT_USED,
        clear_flags: true,
        practice: (6, 8),
        card_format: CardFormat::V13,
        order: Order::CardsFirst,
        time_unit: TimeUnit::Centis,
        card_levels: L5,
        cards: 101,
    },
    Layout {
        game_id: "th18",
        signature: b"TH81",
        cr_version: 3,
        cr_size: 0x130F0,
        score_entry_size: 32,
        characters: &["Reimu", "Marisa", "Sakuya", "Sanae"],
        levels: L7_NOT_USED,
        clear_flags: true,
        practice: (4, 6),
        card_format: CardFormat::V18,
        order: Order::Th18,
        time_unit: TimeUnit::Centis,
        card_levels: L5,
        cards: 97,
    },
];

pub fn layout_for(game_id: &str) -> Option<&'static Layout> {
    LAYOUTS.iter().find(|l| l.game_id == game_id)
}

impl Layout {
    /// Índices de `levels` que se muestran (sin huecos ni «Total»).
    fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        self.levels.iter().enumerate().filter(|(_, l)| !l.is_empty() && **l != "Total").map(|(i, _)| i)
    }
    fn card_size(&self) -> usize {
        match self.card_format {
            CardFormat::V10 => CARD_NAME + 16,
            CardFormat::V13 => CARD_NAME + 28,
            CardFormat::V18 => 0xC0 + 28,
        }
    }
    /// Tamaño del cuerpo `CR` según la disposición (debe ser `cr_size - 12`).
    #[cfg(test)]
    pub fn cr_body_size(&self) -> usize {
        let n = self.levels.len();
        let ranking = n * RANKING_ENTRIES * self.score_entry_size;
        let cards = self.cards * self.card_size();
        let practice = self.practice.0 * self.practice.1 * PRACTICE_SIZE;
        let flags = if self.clear_flags { n * 4 } else { 0 };
        match self.order {
            Order::Classic => 4 + ranking + 8 + n * 4 + flags + practice + cards,
            Order::CardsFirst => 4 + ranking + cards + 12 + n * 4 + flags + practice,
            Order::Th18 => {
                4 + ranking + cards + TH18_EXTRA_CARDS * self.card_size() + 12 + n * 4 + flags
                    + TH18_GAP_BEFORE_PRACTICE
                    + practice
                    + TH18_TAIL
            }
            Order::Th15Modes => 4 + 2 * (ranking + TH15_GAP + cards + 12 + n * 4 + 4 + flags + 4) + practice,
        }
    }
}

const RANKING_ENTRIES: usize = 10;
const CARD_NAME: usize = 0x80;
const PRACTICE_SIZE: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RankingEntry {
    pub score: u64,
    pub name: String,
    /// 1–6 fase, 7 Extra, 8 completado, 9 Extra completado (TH13+).
    pub stage_progress: u8,
    pub continues: u8,
    /// Fecha UNIX (0 = sin fecha completa).
    pub date: u32,
    pub slow_rate: f32,
    /// TH07–TH08 guardan la fecha como «mm/dd», sin año.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_label: Option<String>,
    /// TH08: fallos y bombas de esa partida.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub misses: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bombs: Option<u32>,
    /// TH16: estación de la partida.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<&'static str>,
}

/// Estaciones de TH16 en el orden del archivo (la quinta es el doyō).
pub const TH16_SEASONS: [&str; 5] = ["Primavera", "Verano", "Otoño", "Invierno", "Doyō"];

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
    /// Clears por nivel, alineados con `ScoreData::levels`.
    pub clears: Vec<u32>,
    pub play_time_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpellCard {
    /// Número de carta del juego (1-based).
    pub id: u32,
    pub name: String,
    pub level: &'static str,
    /// Partidas normales.
    pub attempts: u32,
    pub captures: u32,
    /// Modo práctica de cartas (TH13+; 0 en TH10–12).
    pub practice_attempts: u32,
    pub practice_captures: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PracticeBest {
    pub level: &'static str,
    /// Índice de fase + 1 (para ordenar).
    pub stage: u8,
    /// Nombre de la fase según el juego («Fase 3», «4A», «Extra», «Overdrive»).
    pub stage_label: String,
    pub score: u64,
    pub character: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreData {
    pub game_id: &'static str,
    pub characters: Vec<String>,
    /// Niveles mostrados (orden del juego); `clears` se alinea con ellos.
    pub levels: Vec<&'static str>,
    /// TH06 no guarda partidas, tiempo ni clears: la GUI no los muestra.
    pub has_play_counts: bool,
    /// Solo entradas reales (con fecha), por personaje y nivel.
    pub rankings: Vec<Ranking>,
    pub per_character: Vec<CharacterSummary>,
    /// Suma de los personajes (el juego no rellena su capítulo «Total»).
    pub total: CharacterSummary,
    /// Cartas con algún intento (normal o práctica), sumadas por personaje.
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

struct RawCard {
    id: u32,
    name: String,
    level: usize,
    attempts: u32,
    captures: u32,
    practice_attempts: u32,
    practice_captures: u32,
}

struct ClearData {
    chara: usize,
    /// (nivel, modo de TH15 si lo hay, entradas).
    rankings: Vec<(usize, Option<&'static str>, Vec<RankingEntry>)>,
    plays: u32,
    play_seconds: u64,
    clears: Vec<u32>,
    practice: Vec<(usize, usize, u64)>,
    cards: Vec<RawCard>,
}

fn read_rankings(r: &mut Reader, l: &Layout) -> Result<Vec<Vec<RankingEntry>>, String> {
    let mut rankings = Vec::new();
    for _ in 0..l.levels.len() {
        let mut level = Vec::new();
        for _ in 0..RANKING_ENTRIES {
            let start = r.o;
            let score = r.u32()? as u64 * 10;
            let stage_progress = r.u8()?;
            let continues = r.u8()?;
            let name = cp932_string(r.take(10)?);
            let date = r.u32()?;
            let slow_rate = r.f32()?;
            // TH16 guarda la estación en el último campo de la entrada.
            let season = if l.game_id == "th16" {
                r.o = start + 28;
                let raw = r.u32()? as usize;
                TH16_SEASONS.get(raw).copied()
            } else {
                None
            };
            r.o = start + l.score_entry_size;
            level.push(RankingEntry {
                score,
                name,
                stage_progress,
                continues,
                date,
                slow_rate,
                date_label: None,
                misses: None,
                bombs: None,
                season,
            });
        }
        rankings.push(level);
    }
    Ok(rankings)
}

fn read_cards(r: &mut Reader, l: &Layout, count: usize) -> Result<Vec<RawCard>, String> {
    let mut cards = Vec::with_capacity(count);
    for _ in 0..count {
        let card = match l.card_format {
            CardFormat::V10 => {
                let name = cp932_string(r.take(CARD_NAME)?);
                let captures = r.u32()?;
                let attempts = r.u32()?;
                let id = r.u32()? + 1;
                let level = r.u32()? as usize;
                RawCard { id, name, level, attempts, captures, practice_attempts: 0, practice_captures: 0 }
            }
            CardFormat::V13 | CardFormat::V18 => {
                let name_len = if l.card_format == CardFormat::V18 { 0xC0 } else { CARD_NAME };
                let name = cp932_string(r.take(name_len)?);
                let captures = r.u32()?;
                let practice_captures = r.u32()?;
                let attempts = r.u32()?;
                let practice_attempts = r.u32()?;
                let id = r.u32()? + 1;
                let level = r.u32()? as usize;
                let _practice_score = r.u32()?;
                RawCard { id, name, level, attempts, captures, practice_attempts, practice_captures }
            }
        };
        cards.push(card);
    }
    Ok(cards)
}

fn read_counts(r: &mut Reader, n: usize) -> Result<Vec<u32>, String> {
    (0..n).map(|_| r.u32()).collect()
}

fn read_practice(r: &mut Reader, l: &Layout) -> Result<Vec<(usize, usize, u64)>, String> {
    let mut practice = Vec::new();
    for level in 0..l.practice.0 {
        for stage in 0..l.practice.1 {
            let score = r.u32()? as u64 * 10;
            r.take(PRACTICE_SIZE - 4)?;
            practice.push((level, stage, score));
        }
    }
    Ok(practice)
}

/// Bloque de un capítulo leído (en TH15, la suma de sus dos modos).
struct Block {
    rankings: Vec<Vec<RankingEntry>>,
    cards: Vec<RawCard>,
    plays: u32,
    time: u32,
    clears: Vec<u32>,
}

fn parse_clear(ch: &Chapter, l: &Layout) -> Result<ClearData, String> {
    let mut r = Reader { b: ch.body, o: 0 };
    let n = l.levels.len();
    let chara = r.u32()? as usize;
    if chara > l.characters.len() {
        return Err(format!("personaje {} fuera de rango", chara));
    }
    let mut modes: Vec<(Option<&'static str>, Block)> = Vec::new();
    let practice;
    match l.order {
        Order::Classic => {
            let rankings = read_rankings(&mut r, l)?;
            let plays = r.u32()?;
            let time = r.u32()?;
            let clears = read_counts(&mut r, n)?;
            if l.clear_flags {
                r.take(n * 4)?;
            }
            practice = read_practice(&mut r, l)?;
            let cards = read_cards(&mut r, l, l.cards)?;
            modes.push((None, Block { rankings, cards, plays, time, clears }));
        }
        Order::CardsFirst | Order::Th18 => {
            let rankings = read_rankings(&mut r, l)?;
            let cards = read_cards(&mut r, l, l.cards)?;
            if l.order == Order::Th18 {
                r.take(TH18_EXTRA_CARDS * l.card_size())?;
            }
            let plays = r.u32()?;
            let time = r.u32()?;
            r.u32()?;
            let clears = read_counts(&mut r, n)?;
            r.take(n * 4)?;
            if l.order == Order::Th18 {
                r.take(TH18_GAP_BEFORE_PRACTICE)?;
            }
            practice = read_practice(&mut r, l)?;
            if l.order == Order::Th18 {
                r.take(TH18_TAIL)?;
            }
            modes.push((None, Block { rankings, cards, plays, time, clears }));
        }
        Order::Th15Modes => {
            for mode in TH15_MODES {
                let rankings = read_rankings(&mut r, l)?;
                r.take(TH15_GAP)?;
                let cards = read_cards(&mut r, l, l.cards)?;
                let plays = r.u32()?;
                let time = r.u32()?;
                r.u32()?;
                let clears = read_counts(&mut r, n)?;
                r.u32()?;
                r.take(n * 4)?;
                r.u32()?;
                modes.push((Some(mode), Block { rankings, cards, plays, time, clears }));
            }
            practice = read_practice(&mut r, l)?;
        }
    }
    if r.o != ch.body.len() {
        return Err("el capítulo no termina donde se esperaba".into());
    }
    // Comprobación de alineación: cada carta guarda su propio número.
    for (_, b) in &modes {
        if b.cards.iter().enumerate().any(|(i, c)| c.id as usize != i + 1) {
            return Err("los números de carta no son consecutivos".into());
        }
    }
    let seconds = |t: u32| match l.time_unit {
        TimeUnit::Frames60 => t / 60,
        TimeUnit::Centis => t / 100,
    };
    let mut cd = ClearData {
        chara,
        rankings: Vec::new(),
        plays: 0,
        play_seconds: 0,
        clears: vec![0; n],
        practice,
        cards: Vec::new(),
    };
    for (mode, b) in modes {
        cd.plays += b.plays;
        cd.play_seconds += seconds(b.time) as u64;
        for (t, v) in cd.clears.iter_mut().zip(&b.clears) {
            *t += v;
        }
        for (lv, entries) in b.rankings.into_iter().enumerate() {
            cd.rankings.push((lv, mode, entries));
        }
        for c in b.cards {
            match cd.cards.iter_mut().find(|x: &&mut RawCard| x.id == c.id) {
                Some(x) => {
                    x.attempts += c.attempts;
                    x.captures += c.captures;
                    x.practice_attempts += c.practice_attempts;
                    x.practice_captures += c.practice_captures;
                }
                None => cd.cards.push(c),
            }
        }
    }
    Ok(cd)
}

/// Lee y valida el `score.dat` de un juego de la tabla `LAYOUTS`.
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
    let n = l.characters.len();
    let mut seen: Vec<usize> = clears.iter().map(|c| c.chara).collect();
    seen.sort_unstable();
    if seen != (0..=n).collect::<Vec<_>>() {
        return Err("faltan personajes en el archivo".into());
    }
    clears.sort_by_key(|c| c.chara);
    let name = |i: usize| l.characters.get(i).copied().unwrap_or("Total").to_string();
    let shown: Vec<usize> = l.shown().collect();

    let mut rankings = Vec::new();
    let mut practice: Vec<PracticeBest> = Vec::new();
    for cd in clears.iter().filter(|c| c.chara < n) {
        for (lv, mode, entries) in &cd.rankings {
            if !shown.contains(lv) {
                continue;
            }
            let real: Vec<RankingEntry> = entries.iter().filter(|e| e.date != 0).cloned().collect();
            if !real.is_empty() {
                let character = match mode {
                    Some(m) => format!("{} ({})", name(cd.chara), m),
                    None => name(cd.chara),
                };
                rankings.push(Ranking { character, level: l.levels[*lv], entries: real });
            }
        }
        for &(lv, st, score) in &cd.practice {
            let level = l.levels[lv];
            if score == 0 || level.is_empty() {
                continue;
            }
            let stage_label = match st {
                0..=5 => format!("Fase {}", st + 1),
                6 => "Extra".to_string(),
                // TH13: octava fase = Overdrive; en TH14+ es un hueco sin uso.
                7 if l.levels.contains(&"Overdrive") => "Overdrive".to_string(),
                _ => continue,
            };
            let stage = st as u8 + 1;
            match practice.iter_mut().find(|p| p.level == level && p.stage == stage) {
                Some(p) if p.score >= score => {}
                Some(p) => {
                    p.score = score;
                    p.character = name(cd.chara);
                }
                None => practice.push(PracticeBest { level, stage, stage_label, score, character: name(cd.chara) }),
            }
        }
    }
    practice.sort_by_key(|p| (l.levels.iter().position(|x| *x == p.level), p.stage));

    let summary = |cd: &ClearData| CharacterSummary {
        character: name(cd.chara),
        plays: cd.plays,
        clears: shown.iter().map(|&i| cd.clears[i]).collect(),
        play_time_seconds: cd.play_seconds,
    };
    let per_character: Vec<CharacterSummary> = clears[..n].iter().map(summary).collect();

    // El juego no rellena partidas/tiempo/clears del capítulo «Total»: se
    // suman los personajes. Las cartas también se suman por personaje.
    let mut total = CharacterSummary {
        character: "Total".into(),
        plays: 0,
        clears: vec![0; shown.len()],
        play_time_seconds: 0,
    };
    for c in &per_character {
        total.plays += c.plays;
        total.play_time_seconds += c.play_time_seconds;
        for (t, v) in total.clears.iter_mut().zip(&c.clears) {
            *t += v;
        }
    }
    let mut spellcards: Vec<SpellCard> = Vec::new();
    for cd in &clears[..n] {
        for c in cd.cards.iter().filter(|c| c.attempts > 0 || c.practice_attempts > 0) {
            let level = l.card_levels.get(c.level).copied().unwrap_or("?");
            match spellcards.iter_mut().find(|s| s.id == c.id) {
                Some(s) => {
                    s.attempts += c.attempts;
                    s.captures += c.captures.min(c.attempts);
                    s.practice_attempts += c.practice_attempts;
                    s.practice_captures += c.practice_captures.min(c.practice_attempts);
                }
                None => spellcards.push(SpellCard {
                    id: c.id,
                    name: c.name.clone(),
                    level,
                    attempts: c.attempts,
                    captures: c.captures.min(c.attempts),
                    practice_attempts: c.practice_attempts,
                    practice_captures: c.practice_captures.min(c.practice_attempts),
                }),
            }
        }
    }
    spellcards.sort_by_key(|c| c.id);

    Ok(ScoreData {
        game_id: l.game_id,
        characters: l.characters.iter().map(|s| s.to_string()).collect(),
        levels: shown.iter().map(|&i| l.levels[i]).collect(),
        has_play_counts: true,
        rankings,
        per_character,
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

    /// Cuerpo `CR` sintético en el orden de cada juego: una entrada de
    /// ranking (personaje 1, nivel 1), 7 partidas, 1 h de juego, 2 clears en
    /// el nivel 1 y la carta 5 con intentos. Los números de carta son
    /// consecutivos, como en los archivos reales.
    fn cr_body(chara: u32, l: &Layout) -> Vec<u8> {
        let n = l.levels.len();
        let ranking = |with_data: bool| {
            let mut b = Vec::new();
            for lv in 0..n {
                for rank in 0..10 {
                    let mut e = vec![0u8; l.score_entry_size];
                    if with_data && chara == 1 && lv == 1 && rank == 0 {
                        e[0..4].copy_from_slice(&123_456u32.to_le_bytes());
                        e[4] = 8; // completado
                        e[6..10].copy_from_slice(b"FXIZ");
                        e[16..20].copy_from_slice(&1_765_000_000u32.to_le_bytes());
                    }
                    b.extend(e);
                }
            }
            b
        };
        let cards = |with_data: bool, count: usize, sequential: bool| {
            let mut b = Vec::new();
            for i in 0..count {
                let name_len = if l.card_format == CardFormat::V18 { 0xC0 } else { 0x80 };
                let mut name = vec![0u8; name_len];
                let id = if sequential { i as u32 } else { 0 };
                let mut fields: Vec<u32> = match l.card_format {
                    CardFormat::V10 => vec![0, 0, id, 0],
                    _ => vec![0, 0, 0, 0, id, 0, 0],
                };
                if with_data && chara == 1 && i == 4 {
                    name[..4].copy_from_slice(b"Test");
                    fields = match l.card_format {
                        CardFormat::V10 => vec![2, 9, 4, 3],
                        _ => vec![2, 1, 9, 5, 4, 3, 0],
                    };
                }
                b.extend(name);
                for f in fields {
                    b.extend(f.to_le_bytes());
                }
            }
            b
        };
        let time: u32 = match l.time_unit {
            TimeUnit::Frames60 => 3600 * 60,
            TimeUnit::Centis => 3600 * 100,
        };
        let clears = || {
            let mut b = Vec::new();
            for i in 0..n {
                b.extend((if i == 1 { 2u32 } else { 0 }).to_le_bytes());
            }
            b
        };
        let practice = || {
            let mut b = Vec::new();
            for i in 0..l.practice.0 * l.practice.1 {
                let score: u32 = if chara == 0 && i == l.practice.1 { 5000 } else { 0 };
                b.extend(score.to_le_bytes());
                b.extend([1, 1, 0, 0]);
            }
            b
        };
        let mut b = chara.to_le_bytes().to_vec();
        match l.order {
            Order::Classic => {
                b.extend(ranking(true));
                b.extend(7u32.to_le_bytes());
                b.extend(time.to_le_bytes());
                b.extend(clears());
                if l.clear_flags {
                    b.extend(vec![0u8; n * 4]);
                }
                b.extend(practice());
                b.extend(cards(true, l.cards, true));
            }
            Order::CardsFirst | Order::Th18 => {
                b.extend(ranking(true));
                b.extend(cards(true, l.cards, true));
                if l.order == Order::Th18 {
                    b.extend(cards(false, TH18_EXTRA_CARDS, false));
                }
                b.extend(7u32.to_le_bytes());
                b.extend(time.to_le_bytes());
                b.extend(0u32.to_le_bytes());
                b.extend(clears());
                b.extend(vec![0u8; n * 4]);
                if l.order == Order::Th18 {
                    b.extend(vec![0u8; TH18_GAP_BEFORE_PRACTICE]);
                }
                b.extend(practice());
                if l.order == Order::Th18 {
                    b.extend(vec![0u8; TH18_TAIL]);
                }
            }
            Order::Th15Modes => {
                for mode in 0..2 {
                    let first = mode == 0;
                    b.extend(ranking(first));
                    b.extend(vec![0u8; TH15_GAP]);
                    b.extend(cards(first, l.cards, true));
                    b.extend((if first { 7u32 } else { 0 }).to_le_bytes());
                    b.extend((if first { time } else { 0 }).to_le_bytes());
                    b.extend(0u32.to_le_bytes());
                    if first {
                        b.extend(clears());
                    } else {
                        b.extend(vec![0u8; n * 4]);
                    }
                    b.extend(0u32.to_le_bytes());
                    b.extend(vec![0u8; n * 4]);
                    b.extend(0u32.to_le_bytes());
                }
                b.extend(practice());
            }
        }
        b
    }

    #[test]
    fn test_tamano_de_cada_disposicion() {
        for l in LAYOUTS {
            assert_eq!(l.cr_body_size() + 12, l.cr_size, "{} tamaño calculado", l.game_id);
            assert_eq!(cr_body(1, l).len() + 12, l.cr_size, "{} tamaño sintético", l.game_id);
        }
    }

    #[test]
    fn test_campos_de_cada_version() {
        for l in LAYOUTS {
            let bytes = chapter(b"CR", l.cr_version, &cr_body(1, l));
            let ch = &crate::scoredata::chapters(&bytes).unwrap()[0];
            let cd = parse_clear(ch, l).unwrap_or_else(|e| panic!("{}: {}", l.game_id, e));
            let level1: Vec<_> = cd.rankings.iter().filter(|(lv, _, _)| *lv == 1).collect();
            let e = &level1[0].2[0];
            assert_eq!((e.score, e.name.as_str(), e.stage_progress, e.date), (1_234_560, "FXIZ", 8, 1_765_000_000), "{}", l.game_id);
            assert_eq!(level1[0].2[1].score, 0, "{}: la segunda entrada sigue alineada", l.game_id);
            assert_eq!((cd.plays, cd.play_seconds), (7, 3600), "{}", l.game_id);
            assert_eq!(cd.clears[1], 2, "{}", l.game_id);
            let card = cd.cards.iter().find(|c| c.name == "Test").unwrap();
            assert_eq!((card.id, card.level, card.attempts, card.captures), (5, 3, 9, 2), "{}", l.game_id);
            if l.card_format != CardFormat::V10 {
                assert_eq!((card.practice_attempts, card.practice_captures), (5, 1));
            }
            if l.order == Order::Th15Modes {
                assert_eq!(level1[0].1, Some("Pointdevice"));
            }
        }
    }

    #[test]
    fn test_numeros_de_carta_desordenados_se_rechazan() {
        let l = layout_for("th16").unwrap();
        let mut body = cr_body(1, l);
        // Número de la primera carta (offset del campo id) cambiado.
        let off = 4 + l.levels.len() * 10 * l.score_entry_size + 0x80 + 16;
        body[off] = 9;
        let bytes = chapter(b"CR", l.cr_version, &body);
        let ch = &crate::scoredata::chapters(&bytes).unwrap()[0];
        assert!(parse_clear(ch, l).is_err());
    }

    #[test]
    fn test_niveles_mostrados_sin_huecos_ni_total() {
        assert_eq!(layout_for("th13").unwrap().shown().count(), 6);
        let th14 = layout_for("th14").unwrap();
        let shown: Vec<&str> = th14.shown().map(|i| th14.levels[i]).collect();
        assert_eq!(shown, L5);
    }

    /// Con los score.dat reales del equipo, si existen (se salta si no).
    #[test]
    fn test_archivos_reales_si_existen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for l in LAYOUTS {
            let mut paths = vec![root.join("games").join(l.game_id).join(format!("score{}.dat", l.game_id))];
            if let Ok(users) = std::fs::read_dir(root.join("pfx/drive_c/users")) {
                for u in users.flatten() {
                    paths.push(u.path().join("AppData/Roaming/ShanghaiAlice").join(l.game_id).join(format!("score{}.dat", l.game_id)));
                }
            }
            let Some(bytes) = paths.iter().find_map(|p| std::fs::read(p).ok()) else { continue };
            let data = parse(&bytes, l).unwrap_or_else(|e| panic!("{}: {}", l.game_id, e));
            assert_eq!(data.total.clears.len(), data.levels.len());
            for r in &data.rankings {
                for e in &r.entries {
                    assert!(e.score % 10 == 0 && e.date > 1_000_000_000 && e.stage_progress <= 9, "{}: entrada rara {:?}", l.game_id, e);
                }
            }
            for c in &data.spellcards {
                assert!(c.captures <= c.attempts && (1..=l.cards as u32).contains(&c.id), "{}: carta rara {:?}", l.game_id, c);
            }
            assert_eq!(data.total.plays, data.per_character.iter().map(|c| c.plays).sum::<u32>());
            if l.game_id == "th16" {
                for e in data.rankings.iter().flat_map(|r| &r.entries) {
                    assert!(e.season.is_some(), "TH16: entrada sin estación {:?}", e);
                }
            } else {
                assert!(data.rankings.iter().flat_map(|r| &r.entries).all(|e| e.season.is_none()));
            }
        }
    }
}
