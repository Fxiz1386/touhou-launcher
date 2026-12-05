//! Friendly, read-only control map per title.
//!
//! The backend is the single source of truth: every row mirrors what the
//! launcher actually applies through `installer.rs` (thcrap `TouhouKeymap.ini`,
//! Tasofro native tables, th075/th145 profiles) and `core/pc98.rs`
//! (`retroarch-pc98.cfg`). The GUI only renders this table.

pub struct GameControls {
    pub movement: &'static str,
    pub actions: &'static [(&'static str, &'static str)],
}

/// PC-98: np2kai cfg maps W/A/S/D + J/K/L; the dual-input patch still lets the
/// physical arrow keys reach the emulated keypad.
const PC98_MOVEMENT: &str = "W/A/S/D (las flechas físicas también llegan vía parche dual)";
const PC98_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "J"),
    ("Bomba", "K"),
    ("Extra", "L"),
    ("Start", "Enter"),
    ("Salir del emulador", "F12"),
];

const STANDARD_MOVEMENT: &str = "Flechas o W/A/S/D";
const STANDARD_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Bomba", "X o K"),
    ("Foco", "Shift o L"),
];

/// TH09 adds a charge action on C/U (default_keymap: `Charge = 67, 85`).
const TH09_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Bomba", "X o K"),
    ("Carga", "C o U"),
    ("Foco", "Shift o L"),
];

/// TH13 adds Trance on C/U (`Trance = 67, 85`).
const TH13_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Bomba", "X o K"),
    ("Trance", "C o U"),
    ("Foco", "Shift o L"),
];

/// TH09.5 exposes only `Photo` + `Focus` (no Shot/Bomb).
const TH095_ACTIONS: &[(&str, &str)] = &[("Foto", "Z o J"), ("Foco", "Shift o L")];

/// TH14.3 maps the bomb slot to `Item`.
const TH143_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Ítem", "X o K"),
    ("Foco", "Shift o L"),
];

/// TH16.5 keeps Shot on Z/J and exposes the photo trigger as `Photo` (X/K).
const TH165_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Foto", "X o K"),
    ("Foco", "Shift o L"),
];

/// TH18.5 maps the ability slot to `Magic Circle`.
const TH185_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Círculo Mágico", "X o K"),
    ("Foco", "Shift o L"),
];

/// TH19 reuses L for the C ability, so focus stays on Shift only.
const TH19_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Carga", "X o K"),
    ("Bomba (habilidad de C)", "C o L"),
    ("Foco", "Shift"),
];

/// TH07.5 native config.ini: WASD + J/K/L, Pause for the menu. P2 keeps its
/// factory arrow layout.
const TH075_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "J"),
    ("Bomba", "K"),
    ("Especial", "L"),
    ("Menú", "tecla Pausa"),
    ("Nota", "P2 conserva flechas nativas"),
];

/// TH10.5 / TH12.3 native profile (12 i32): WASD, J/K/L, U/I/O, focus Shift.
const TH105_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "J"),
    ("Bomba", "K"),
    ("Carga/Especial", "L"),
    ("Extras", "U / I / O"),
    ("Foco", "Shift"),
];

/// TH13.5 / TH15.5 `input/key@`: WASD + b0..b4 on J/K/L/U/I.
const TH135_ACTIONS: &[(&str, &str)] = &[("Ataques", "J / K / L / U / I")];

/// TH14.5 `Default.prf::key_assign@`: WASD + J/K/L/U/I/O.
const TH145_ACTIONS: &[(&str, &str)] = &[("Ataques", "J / K / L / U / I / O")];

/// TH17.5 has no effective patch yet: show the native keyboard layout.
const TH175_ACTIONS: &[(&str, &str)] = &[
    ("Esquivar", "Z"),
    ("Atacar", "X"),
    ("Absorber agua", "C"),
    ("Pausa", "Esc"),
    ("Nota", "Mapeo moderno pendiente de QA"),
];

static TABLE: &[(&str, GameControls)] = &[
    // PC-98 (th01–th05)
    ("th01", GameControls { movement: PC98_MOVEMENT, actions: PC98_ACTIONS }),
    ("th02", GameControls { movement: PC98_MOVEMENT, actions: PC98_ACTIONS }),
    ("th03", GameControls { movement: PC98_MOVEMENT, actions: PC98_ACTIONS }),
    ("th04", GameControls { movement: PC98_MOVEMENT, actions: PC98_ACTIONS }),
    ("th05", GameControls { movement: PC98_MOVEMENT, actions: PC98_ACTIONS }),
    // Mainline danmaku
    ("th06", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th07", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th08", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th09", GameControls { movement: STANDARD_MOVEMENT, actions: TH09_ACTIONS }),
    ("th10", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th11", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th12", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th13", GameControls { movement: STANDARD_MOVEMENT, actions: TH13_ACTIONS }),
    ("th14", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th15", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th16", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th17", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th18", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th19", GameControls { movement: STANDARD_MOVEMENT, actions: TH19_ACTIONS }),
    ("th20", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    // Spin-offs
    ("th095", GameControls { movement: STANDARD_MOVEMENT, actions: TH095_ACTIONS }),
    ("th125", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th128", GameControls { movement: STANDARD_MOVEMENT, actions: STANDARD_ACTIONS }),
    ("th143", GameControls { movement: STANDARD_MOVEMENT, actions: TH143_ACTIONS }),
    ("th165", GameControls { movement: STANDARD_MOVEMENT, actions: TH165_ACTIONS }),
    ("th185", GameControls { movement: STANDARD_MOVEMENT, actions: TH185_ACTIONS }),
    // Fighting / action (Tasofro)
    ("th075", GameControls { movement: "W/A/S/D", actions: TH075_ACTIONS }),
    ("th105", GameControls { movement: "W/A/S/D", actions: TH105_ACTIONS }),
    ("th123", GameControls { movement: "W/A/S/D", actions: TH105_ACTIONS }),
    ("th135", GameControls { movement: "W/A/S/D", actions: TH135_ACTIONS }),
    ("th145", GameControls { movement: "W/A/S/D", actions: TH145_ACTIONS }),
    ("th155", GameControls { movement: "W/A/S/D", actions: TH135_ACTIONS }),
    ("th175", GameControls { movement: "Flechas", actions: TH175_ACTIONS }),
];

/// Returns the effective control map for a title, or `None` if unknown.
pub fn controls_for(id: &str) -> Option<&'static GameControls> {
    TABLE
        .iter()
        .find(|(game_id, _)| *game_id == id)
        .map(|(_, controls)| controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::GAMES;

    #[test]
    fn every_game_has_a_controls_entry() {
        for def in GAMES {
            assert!(
                controls_for(def.id).is_some(),
                "{} no tiene entrada en la tabla de controles",
                def.id
            );
        }
        assert_eq!(GAMES.len(), 33, "el catálogo debe tener 33 entregas");
    }

    #[test]
    fn controls_are_well_formed() {
        for def in GAMES {
            let controls = controls_for(def.id).expect("entrada existente");
            assert!(
                !controls.movement.trim().is_empty(),
                "{} tiene movimiento vacío",
                def.id
            );
            assert!(
                !controls.actions.is_empty(),
                "{} no tiene acciones",
                def.id
            );
            for (name, keys) in controls.actions {
                assert!(!name.trim().is_empty(), "{} tiene una acción sin nombre", def.id);
                assert!(!keys.trim().is_empty(), "{} tiene una acción sin teclas", def.id);
            }
        }
    }
}
