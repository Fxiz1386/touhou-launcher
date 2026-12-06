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

/// TH09 adds a charge action on C/U. It has no THCrap, so the keys come from
/// the `dinput8` shim (`TH09_MAP`: J→Z, K→X, L→Shift, U→C), not from
/// `TouhouKeymap.ini`.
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

/// Old pending note. No row uses it any more; tests keep it to guarantee no
/// shim title regresses to it.
#[cfg(test)]
const FIGHTING_NOTE: (&str, &str) = (
    "Nota",
    "Controles modernos pendientes de la capa de coexistencia (Bloque B)",
);

/// TH07.5 IaMP runs the `dinput8` shim (TH075_MAP): W/A/S/D → arrows,
/// J/K/L → Z/X/C, U → V. QA 2026-12-06: WASD/JKL confirmed. The launcher
/// still never writes the game's `config.ini`.
const TH075_ACTIONS: &[(&str, &str)] = &[
    ("Botones Z / X / C", "Z / X / C o J / K / L"),
    ("Botón V", "V o U"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando (QA 2026-12-06)",
    ),
];

/// TH10.5 / TH12.3 load the `dinput8` shim through COM (they never import
/// DirectInput8Create; the launcher points the class to a bare
/// "dinput8.dll"). TASOFRO_DEFAULT_MAP: W/A/S/D → arrows, J/K/L → Z/X/C,
/// U/I/O → A/S/D. Labels stay raw: the staging readme has no button names.
const TH105_ACTIONS: &[(&str, &str)] = &[
    ("Botones Z / X / C", "Z / X / C o J / K / L"),
    ("Botones A / S / D", "U / I / O"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando; A/S/D mueven, así que sus botones van en U/I/O",
    ),
];

/// TH13.5 ships the Bloque B `dinput8` coexistence layer: the modern map and
/// the factory keys both stay live (QA 2026-12-05).
const TH135_ACTIONS: &[(&str, &str)] = &[
    ("Disparo", "Z o J"),
    ("Bomba", "X o K"),
    ("Especial", "C o L"),
    ("Extras", "U / I / O"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando; A/S/D mueven, así que los extras van en U/I/O (QA 2026-12-05)",
    ),
];

/// TH14.5 runs the Bloque B `dinput8` coexistence layer (TASOFRO_DEFAULT_MAP):
/// W/A/S/D → arrows, J/K/L → Z/X/C, U/I → A/S. Physical A/S now move, so the
/// card and dash actions live on U/I (QA 2026-12-06: WASD/JKL confirmed).
/// Menus stay hardcoded on arrows/Z/X/C.
const TH145_ACTIONS: &[(&str, &str)] = &[
    ("Golpe", "Z o J"),
    ("Disparo", "X o K"),
    ("Especial", "C o L"),
    ("Carta", "U"),
    ("Dash/Vuelo", "I"),
    ("Pausa", "Esc"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando; A/S/D mueven, así que Carta y Dash van en U/I (QA 2026-12-06)",
    ),
];

/// TH15.5 runs the `dinput8` shim (TH155_MAP): W/A/S/D → arrows, J/K/L →
/// Z/X/C, U/I → A/S, O disabled. QA 2026-12-06: WASD/JKL confirmed.
const TH155_ACTIONS: &[(&str, &str)] = &[
    ("Botones Z / X / C", "Z / X / C o J / K / L"),
    ("Botones A / S", "U / I"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando; A/S mueven, así que sus botones van en U/I (QA 2026-12-06)",
    ),
];

/// TH17.5 reads the keyboard with GetAsyncKeyState (VK bindings in
/// system.dat). The THCrap plugin `touhou_keystate.dll` answers each bound
/// key OR its modern key: W/A/S/D → arrows, J/K/L → Z/X/C.
const TH175_ACTIONS: &[(&str, &str)] = &[
    ("Esquivar", "Z o J"),
    ("Atacar", "X o K"),
    ("Absorber agua", "C o L"),
    ("Pausa", "Esc"),
    (
        "Nota",
        "Coexistencia activa: flechas + Z/X/C siguen funcionando; respeta las teclas reasignadas en el juego",
    ),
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
    ("th075", GameControls { movement: "Flechas o W/A/S/D", actions: TH075_ACTIONS }),
    ("th105", GameControls { movement: "Flechas o W/A/S/D", actions: TH105_ACTIONS }),
    ("th123", GameControls { movement: "Flechas o W/A/S/D", actions: TH105_ACTIONS }),
    ("th135", GameControls { movement: "Flechas o W/A/S/D", actions: TH135_ACTIONS }),
    ("th145", GameControls { movement: "Flechas o W/A/S/D", actions: TH145_ACTIONS }),
    ("th155", GameControls { movement: "Flechas o W/A/S/D", actions: TH155_ACTIONS }),
    ("th175", GameControls { movement: "Flechas o W/A/S/D", actions: TH175_ACTIONS }),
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
    fn fighting_rows_reflect_the_shim_map() {
        let th135 = controls_for("th135").expect("fila th135");
        assert_eq!(th135.movement, "Flechas o W/A/S/D");
        for (name, value) in [
            ("Disparo", "Z o J"),
            ("Bomba", "X o K"),
            ("Especial", "C o L"),
            ("Extras", "U / I / O"),
        ] {
            assert!(
                th135.actions.iter().any(|(n, v)| *n == name && *v == value),
                "th135 no muestra {name} = {value}: {:?}",
                th135.actions
            );
        }

        // TH14.5 uses the same shim map (QA 2026-12-06).
        let th145 = controls_for("th145").expect("fila th145");
        assert_eq!(th145.movement, "Flechas o W/A/S/D");
        for (name, value) in [
            ("Golpe", "Z o J"),
            ("Disparo", "X o K"),
            ("Especial", "C o L"),
            ("Carta", "U"),
            ("Dash/Vuelo", "I"),
        ] {
            assert!(
                th145.actions.iter().any(|(n, v)| *n == name && *v == value),
                "th145 no muestra {name} = {value}: {:?}",
                th145.actions
            );
        }
        for (id, controls) in [("th135", th135), ("th145", th145)] {
            assert!(
                !controls.actions.iter().any(|row| *row == FIGHTING_NOTE),
                "{id} no debe conservar la nota pendiente de Bloque B: {:?}",
                controls.actions
            );
        }
        let th175 = controls_for("th175").expect("fila th175");
        assert_eq!(th175.movement, "Flechas o W/A/S/D");
        assert!(th175.actions.contains(&("Atacar", "X o K")));

        for id in ["th075", "th105", "th123", "th155"] {
            let controls = controls_for(id).expect("fila con shim");
            assert_eq!(controls.movement, "Flechas o W/A/S/D", "{id}");
            assert!(
                controls.actions.iter().any(|(name, value)| *name == "Botones Z / X / C"
                    && *value == "Z / X / C o J / K / L"),
                "{id}: {:?}",
                controls.actions
            );
            assert!(
                !controls.actions.iter().any(|row| *row == FIGHTING_NOTE),
                "{id} no debe conservar la nota pendiente de Bloque B"
            );
        }
        assert!(controls_for("th105").unwrap().actions.contains(&("Botones A / S / D", "U / I / O")));
        assert!(controls_for("th075").unwrap().actions.contains(&("Botón V", "V o U")));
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
