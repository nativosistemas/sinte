//! Kits de fábrica de la caja de ritmos (FR-941: al menos 4 además de `Init`).
//! Filas en el orden de `Track::ALL`: KICK, SNARE, CLAP, CL HAT, OP HAT, LO TOM, HI TOM, RIM.

use super::format::{DrumKit, parse_row};
#[cfg(test)]
use super::format::{kit_from_json, kit_to_json};
use sinte_core::constants::DRUM_TRACKS;
use sinte_core::drums::DrumParamId;

/// Patrón escrito como 8 filas de texto (`.` apagado, `x` normal, `X` acento).
type PatternText = [&'static str; DRUM_TRACKS];

/// Definición de un kit de fábrica.
struct FactoryKit {
    name: &'static str,
    params: &'static [(DrumParamId, f32)],
    patterns: &'static [PatternText],
}

const EMPTY: &str = "................";

const FACTORY: [FactoryKit; 5] = [
    FactoryKit {
        name: "Init",
        params: &[],
        patterns: &[],
    },
    FactoryKit {
        name: "808 Basic",
        params: &[
            (DrumParamId::Tempo, 120.0),
            (DrumParamId::KickDecay, 700.0),
            (DrumParamId::KickPunch, 0.4),
            (DrumParamId::SnareSnappy, 0.6),
            (DrumParamId::OpenHatDecay, 400.0),
        ],
        patterns: &[
            [
                "X.....x...x.....",
                "....X.......X...",
                EMPTY,
                "x.x.x.x.x.x.x.x.",
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
            ],
            [
                "X.....x...x...x.",
                "....X.......X..x",
                "............x...",
                "x.x.x.x.x.x...x.",
                "............x...",
                "..............x.",
                ".............x..",
                "..x.....x.......",
            ],
        ],
    },
    FactoryKit {
        name: "Boom Bap",
        params: &[
            (DrumParamId::Tempo, 90.0),
            (DrumParamId::Swing, 0.62),
            (DrumParamId::KickDrive, 0.3),
            (DrumParamId::SnareTune, 200.0),
            (DrumParamId::SnareSnappy, 0.7),
        ],
        patterns: &[
            [
                "X.........x.....",
                "....X.......X...",
                EMPTY,
                "x.x.x.x.x.x.x.x.",
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
            ],
            [
                "X......x..x.....",
                "....X.......X..x",
                EMPTY,
                "x.x.x.x.x.x.x.X.",
                EMPTY,
                EMPTY,
                EMPTY,
                ".......x........",
            ],
        ],
    },
    FactoryKit {
        name: "House",
        params: &[
            (DrumParamId::Tempo, 124.0),
            (DrumParamId::KickDecay, 350.0),
            (DrumParamId::KickPunch, 0.6),
            (DrumParamId::OpenHatDecay, 250.0),
        ],
        patterns: &[
            [
                "X...X...X...X...",
                EMPTY,
                "....x.......x...",
                EMPTY,
                "..x...x...x...x.",
                EMPTY,
                EMPTY,
                EMPTY,
            ],
            [
                "X...X...X...X...",
                EMPTY,
                "....x.......x..x",
                "x.xxx.xxx.xxx.xx",
                "..x...x...x...x.",
                EMPTY,
                EMPTY,
                ".x.....x.x......",
            ],
        ],
    },
    FactoryKit {
        name: "Electro",
        params: &[
            (DrumParamId::Tempo, 128.0),
            (DrumParamId::KickTune, 45.0),
            (DrumParamId::KickDecay, 900.0),
            (DrumParamId::ClapSpread, 14.0),
            (DrumParamId::ClosedHatDecay, 40.0),
        ],
        patterns: &[
            [
                "X......x..X.....",
                "....X.......X...",
                "....x.......x...",
                "xxxxxxxxxxxxxxxx",
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
            ],
            [
                "X......x..X...x.",
                "....X.......X...",
                "....x.......x...",
                "xxxxXxxxxxxxXxxx",
                EMPTY,
                "..........x.....",
                "............x.x.",
                EMPTY,
            ],
        ],
    },
];

/// Construye un kit a partir de su definición. Las filas pasan por el mismo validador que
/// un archivo; una fila mal escrita deja su pista vacía (y el test de fábrica falla).
fn build(def: &FactoryKit) -> DrumKit {
    let mut kit = DrumKit::defaults(def.name);
    for (id, value) in def.params {
        kit.params.set(*id, *value);
    }
    for (slot, text) in kit.patterns.iter_mut().zip(def.patterns) {
        for (row, line) in slot.iter_mut().zip(text) {
            *row = parse_row(line).unwrap_or(0);
        }
    }
    kit
}

/// Todos los kits de fábrica, en orden fijo (`Init` primero).
pub fn drum_factory_kits() -> Vec<DrumKit> {
    FACTORY.iter().map(build).collect()
}

/// Nombres de los kits de fábrica, en orden.
pub fn drum_factory_names() -> impl Iterator<Item = &'static str> {
    FACTORY.iter().map(|k| k.name)
}

/// Kit de fábrica por nombre (sin distinguir mayúsculas).
pub fn drum_factory(name: &str) -> Option<DrumKit> {
    FACTORY
        .iter()
        .find(|k| k.name.eq_ignore_ascii_case(name.trim()))
        .map(build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_name;

    #[test]
    fn names_are_valid_unique_and_init_is_empty() {
        let names: Vec<_> = drum_factory_names().collect();
        assert_eq!(names.first(), Some(&"Init"));
        assert!(names.len() >= 5, "Init + al menos 4 (FR-941)");
        for (i, name) in names.iter().enumerate() {
            assert_eq!(validate_name(name).as_deref(), Ok(*name));
            assert!(
                !names
                    .iter()
                    .skip(i + 1)
                    .any(|n| n.eq_ignore_ascii_case(name))
            );
        }
        let init = drum_factory("init").unwrap();
        assert_eq!(init, DrumKit::defaults("Init"));
    }

    #[test]
    fn every_kit_round_trips_and_has_two_patterns() {
        for kit in drum_factory_kits().into_iter().skip(1) {
            let back = kit_from_json(&kit_to_json(&kit)).unwrap().preset;
            assert_eq!(back, kit, "{}", kit.name);
            let used = kit
                .patterns
                .iter()
                .filter(|p| p.iter().any(|r| *r != 0))
                .count();
            assert!(used >= 2, "{} tiene {used} patrones", kit.name);
            let rows_ok = FACTORY
                .iter()
                .flat_map(|k| k.patterns.iter().flatten())
                .all(|line| parse_row(line).is_some());
            assert!(rows_ok, "todas las filas de fábrica son válidas");
        }
    }
}
