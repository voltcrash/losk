//! The keyboard layout, modelled on the macOS Accessibility Keyboard (US
//! ANSI). Every row is [`ROW_UNITS`] key units wide.

use crate::KeyCode;
use crate::key::{Key, KeyAction, Modifier, Side, SystemControl};

/// The width of every row, in key units.
pub const ROW_UNITS: f32 = 14.5;

/// A slot in a row. Most slots hold one key. Like on a Mac keyboard, the
/// arrows are half height: left and right sit at the bottom of their slots
/// and up and down share one, stacked.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Single(Key),
    /// A half-height key at the bottom of its slot.
    Low(Key),
    Stacked {
        top: Key,
        bottom: Key,
    },
}

impl Cell {
    pub fn width(&self) -> f32 {
        match self {
            Cell::Single(key) | Cell::Low(key) => key.width,
            Cell::Stacked { top, .. } => top.width,
        }
    }

    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        let (first, second) = match self {
            Cell::Single(key) | Cell::Low(key) => (key, None),
            Cell::Stacked { top, bottom } => (top, Some(bottom)),
        };
        std::iter::once(first).chain(second)
    }
}

/// A row of cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// Height relative to a letter row (the function row is shorter).
    pub height: f32,
}

impl Row {
    pub fn width(&self) -> f32 {
        self.cells.iter().map(Cell::width).sum()
    }
}

/// A full keyboard layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub rows: Vec<Row>,
}

impl Layout {
    /// Looks up a key by id.
    pub fn key(&self, id: &str) -> Option<&Key> {
        self.keys().find(|key| key.id == id)
    }

    /// Every key in reading order.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.rows
            .iter()
            .flat_map(|row| row.cells.iter())
            .flat_map(Cell::keys)
    }

    /// The key that types `c`, and whether it needs shift.
    pub fn key_for_char(&self, c: char) -> Option<(KeyCode, bool)> {
        if c == ' ' {
            return Some((KeyCode::SPACE, false));
        }
        let mut buf = [0; 4];
        let c = &*c.encode_utf8(&mut buf);
        self.keys().find_map(|key| match key.action {
            KeyAction::Char { code, base, .. } if base == c => Some((code, false)),
            KeyAction::Char { code, shifted, .. } if shifted == c => Some((code, true)),
            _ => None,
        })
    }

    /// The US ANSI layout of the macOS Accessibility Keyboard.
    pub fn mac_us() -> Self {
        Self {
            rows: vec![
                function_row(),
                number_row(),
                top_letter_row(),
                home_row(),
                bottom_letter_row(),
                modifier_row(),
            ],
        }
    }
}

const fn ch(id: &'static str, code: KeyCode, base: &'static str, shifted: &'static str) -> Cell {
    Cell::Single(Key::new(
        id,
        KeyAction::Char {
            code,
            base,
            shifted,
        },
        1.0,
    ))
}

const fn named(id: &'static str, code: KeyCode, label: &'static str, width: f32) -> Key {
    Key::new(id, KeyAction::Named { code, label }, width)
}

const fn modifier(id: &'static str, m: Modifier, side: Side, width: f32) -> Cell {
    Cell::Single(Key::new(id, KeyAction::Modifier(m, side), width))
}

fn function_row() -> Row {
    use SystemControl::*;
    const IDS: [&str; 12] = [
        "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
    ];
    const CONTROLS: [SystemControl; 12] = [
        BrightnessDown,
        BrightnessUp,
        MissionControl,
        Launchpad,
        IlluminationDown,
        IlluminationUp,
        Previous,
        PlayPause,
        Next,
        Mute,
        VolumeDown,
        VolumeUp,
    ];
    let mut cells = vec![Cell::Single(named("esc", KeyCode::ESC, "esc", 1.5))];
    cells.extend(
        IDS.iter()
            .zip(CONTROLS)
            .zip(1u8..)
            .map(|((id, control), n)| {
                Cell::Single(Key::new(id, KeyAction::Function { n, control }, 1.0))
            }),
    );
    cells.push(Cell::Single(Key::new("power", KeyAction::Power, 1.0)));
    Row {
        cells,
        height: 0.75,
    }
}

fn number_row() -> Row {
    use KeyCode as K;
    Row {
        cells: vec![
            ch("grave", K::GRAVE, "`", "~"),
            ch("1", K::NUM_1, "1", "!"),
            ch("2", K::NUM_2, "2", "@"),
            ch("3", K::NUM_3, "3", "#"),
            ch("4", K::NUM_4, "4", "$"),
            ch("5", K::NUM_5, "5", "%"),
            ch("6", K::NUM_6, "6", "^"),
            ch("7", K::NUM_7, "7", "&"),
            ch("8", K::NUM_8, "8", "*"),
            ch("9", K::NUM_9, "9", "("),
            ch("0", K::NUM_0, "0", ")"),
            ch("minus", K::MINUS, "-", "_"),
            ch("equal", K::EQUAL, "=", "+"),
            Cell::Single(named("delete", K::BACKSPACE, "delete", 1.5)),
        ],
        height: 1.0,
    }
}

fn top_letter_row() -> Row {
    use KeyCode as K;
    Row {
        cells: vec![
            Cell::Single(named("tab", K::TAB, "tab", 1.5)),
            ch("q", K::Q, "q", "Q"),
            ch("w", K::W, "w", "W"),
            ch("e", K::E, "e", "E"),
            ch("r", K::R, "r", "R"),
            ch("t", K::T, "t", "T"),
            ch("y", K::Y, "y", "Y"),
            ch("u", K::U, "u", "U"),
            ch("i", K::I, "i", "I"),
            ch("o", K::O, "o", "O"),
            ch("p", K::P, "p", "P"),
            ch("lbracket", K::LEFTBRACE, "[", "{"),
            ch("rbracket", K::RIGHTBRACE, "]", "}"),
            ch("backslash", K::BACKSLASH, "\\", "|"),
        ],
        height: 1.0,
    }
}

fn home_row() -> Row {
    use KeyCode as K;
    Row {
        cells: vec![
            Cell::Single(Key::new("capslock", KeyAction::CapsLock, 1.75)),
            ch("a", K::A, "a", "A"),
            ch("s", K::S, "s", "S"),
            ch("d", K::D, "d", "D"),
            ch("f", K::F, "f", "F"),
            ch("g", K::G, "g", "G"),
            ch("h", K::H, "h", "H"),
            ch("j", K::J, "j", "J"),
            ch("k", K::K, "k", "K"),
            ch("l", K::L, "l", "L"),
            ch("semicolon", K::SEMICOLON, ";", ":"),
            ch("apostrophe", K::APOSTROPHE, "'", "\""),
            Cell::Single(named("return", K::ENTER, "return", 1.75)),
        ],
        height: 1.0,
    }
}

fn bottom_letter_row() -> Row {
    use KeyCode as K;
    Row {
        cells: vec![
            modifier("lshift", Modifier::Shift, Side::Left, 2.25),
            ch("z", K::Z, "z", "Z"),
            ch("x", K::X, "x", "X"),
            ch("c", K::C, "c", "C"),
            ch("v", K::V, "v", "V"),
            ch("b", K::B, "b", "B"),
            ch("n", K::N, "n", "N"),
            ch("m", K::M, "m", "M"),
            ch("comma", K::COMMA, ",", "<"),
            ch("period", K::DOT, ".", ">"),
            ch("slash", K::SLASH, "/", "?"),
            modifier("rshift", Modifier::Shift, Side::Right, 2.25),
        ],
        height: 1.0,
    }
}

fn modifier_row() -> Row {
    use KeyCode as K;
    Row {
        cells: vec![
            modifier("fn", Modifier::Fn, Side::Left, 1.0),
            modifier("lcontrol", Modifier::Control, Side::Left, 1.0),
            modifier("loption", Modifier::Option, Side::Left, 1.0),
            modifier("lcommand", Modifier::Command, Side::Left, 1.25),
            Cell::Single(named("space", K::SPACE, "", 5.0)),
            modifier("rcommand", Modifier::Command, Side::Right, 1.25),
            modifier("roption", Modifier::Option, Side::Right, 1.0),
            Cell::Low(named("left", K::LEFT, "◀", 1.0)),
            Cell::Stacked {
                top: named("up", K::UP, "▲", 1.0),
                bottom: named("down", K::DOWN, "▼", 1.0),
            },
            Cell::Low(named("right", K::RIGHT, "▶", 1.0)),
        ],
        height: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_row_has_the_same_width() {
        for (i, row) in Layout::mac_us().rows.iter().enumerate() {
            assert!(
                (row.width() - ROW_UNITS).abs() < f32::EPSILON,
                "row {i} is {} units wide",
                row.width()
            );
        }
    }

    #[test]
    fn key_ids_are_unique() {
        let layout = Layout::mac_us();
        let mut seen = HashSet::new();
        for key in layout.keys() {
            assert!(seen.insert(key.id), "duplicate id {}", key.id);
        }
    }

    #[test]
    fn has_the_full_mac_key_set() {
        let layout = Layout::mac_us();
        assert_eq!(layout.rows.len(), 6);
        // esc + 12 function keys + power, 13 + delete, 14, 13, 12, 11.
        assert_eq!(layout.keys().count(), 14 + 14 + 14 + 13 + 12 + 11);
        for id in ["esc", "f12", "power", "fn", "rcommand", "up", "down"] {
            assert!(layout.key(id).is_some(), "missing {id}");
        }
    }

    #[test]
    fn arrows_are_half_height() {
        let layout = Layout::mac_us();
        let row = layout.rows.last().unwrap();
        let low: Vec<&str> = row
            .cells
            .iter()
            .filter_map(|cell| match cell {
                Cell::Low(key) => Some(key.id),
                _ => None,
            })
            .collect();
        assert_eq!(low, ["left", "right"]);
        assert!(
            row.cells
                .iter()
                .any(|cell| matches!(cell, Cell::Stacked { top, bottom } if top.id == "up" && bottom.id == "down"))
        );
    }

    #[test]
    fn finds_the_key_for_a_character() {
        let layout = Layout::mac_us();
        assert_eq!(layout.key_for_char('a'), Some((KeyCode::A, false)));
        assert_eq!(layout.key_for_char('A'), Some((KeyCode::A, true)));
        assert_eq!(
            layout.key_for_char('\''),
            Some((KeyCode::APOSTROPHE, false))
        );
        assert_eq!(layout.key_for_char(' '), Some((KeyCode::SPACE, false)));
        assert_eq!(layout.key_for_char('é'), None);
    }

    #[test]
    fn function_keys_are_numbered_in_order() {
        let layout = Layout::mac_us();
        let ns: Vec<u8> = layout
            .keys()
            .filter_map(|k| match k.action {
                KeyAction::Function { n, .. } => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(ns, (1..=12).collect::<Vec<_>>());
    }
}
