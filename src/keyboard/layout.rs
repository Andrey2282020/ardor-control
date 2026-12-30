//! Раскладка ANSI TKL (87 клавиш): где клавиша стоит на экране и в каком
//! слоте цветовых пакетов она лежит.
//!
//! Слот = `пакет × 18 + номер тройки`. Номера составлены по описанию
//! протокола PCMK TKL (gist DanielGibson, `pulsar_kb_ledcontrol.c`) и сверены
//! с картой OpenRGB. Проверяется на клавиатуре режимом «Проверка клавиш».

/// Клавиш на клавиатуре.
pub const KEYS: usize = 87;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub label: &'static str,
    pub slot: u8,
    /// Пустое место слева, в четвертях клавиши.
    pub gap: u8,
    /// Ширина, в четвертях клавиши (4 = обычная клавиша).
    pub width: u8,
}

const fn k(label: &'static str, slot: u8) -> Key {
    Key {
        label,
        slot,
        gap: 0,
        width: 4,
    }
}
const fn w(label: &'static str, slot: u8, width: u8) -> Key {
    Key {
        label,
        slot,
        gap: 0,
        width,
    }
}
const fn g(label: &'static str, slot: u8, gap: u8) -> Key {
    Key {
        label,
        slot,
        gap,
        width: 4,
    }
}

pub static ROWS: [&[Key]; 6] = [
    &[
        k("Esc", 0),
        g("F1", 2, 4),
        k("F2", 3),
        k("F3", 4),
        k("F4", 5),
        g("F5", 7, 2),
        k("F6", 8),
        k("F7", 9),
        k("F8", 10),
        g("F9", 11, 2),
        k("F10", 12),
        k("F11", 13),
        k("F12", 14),
        g("PrSc", 15, 1),
        k("ScLk", 16),
        k("Paus", 17),
    ],
    &[
        k("`", 22),
        k("1", 23),
        k("2", 24),
        k("3", 25),
        k("4", 26),
        k("5", 27),
        k("6", 28),
        k("7", 29),
        k("8", 30),
        k("9", 31),
        k("0", 32),
        k("-", 33),
        k("=", 34),
        w("Bksp", 36, 8),
        g("Ins", 37, 1),
        k("Home", 38),
        k("PgUp", 39),
    ],
    &[
        w("Tab", 44, 6),
        k("Q", 45),
        k("W", 46),
        k("E", 47),
        k("R", 48),
        k("T", 49),
        k("Y", 50),
        k("U", 51),
        k("I", 52),
        k("O", 53),
        k("P", 54),
        k("[", 55),
        k("]", 56),
        w("\\", 57, 6),
        g("Del", 59, 1),
        k("End", 60),
        k("PgDn", 61),
    ],
    &[
        w("Caps", 66, 7),
        k("A", 68),
        k("S", 69),
        k("D", 70),
        k("F", 71),
        k("G", 72),
        k("H", 73),
        k("J", 74),
        k("K", 75),
        k("L", 76),
        k(";", 77),
        k("'", 78),
        w("Enter", 80, 9),
    ],
    &[
        w("Shift", 88, 9),
        k("Z", 90),
        k("X", 91),
        k("C", 92),
        k("V", 93),
        k("B", 94),
        k("N", 95),
        k("M", 96),
        k(",", 97),
        k(".", 98),
        k("/", 99),
        w("Shift", 102, 11),
        g("↑", 104, 5),
    ],
    &[
        w("Ctrl", 110, 5),
        w("Win", 111, 5),
        w("Alt", 112, 5),
        w("Space", 116, 25),
        w("Alt", 120, 5),
        w("Fn", 121, 5),
        w("Menu", 122, 5),
        w("Ctrl", 123, 5),
        g("←", 125, 1),
        k("↓", 126),
        k("→", 127),
    ],
];

/// Все клавиши по порядку строк; индекс в этом порядке — индекс цвета.
pub fn keys() -> impl Iterator<Item = &'static Key> {
    ROWS.iter().flat_map(|r| r.iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_87_unique_slots() {
        let mut slots: Vec<u8> = keys().map(|k| k.slot).collect();
        assert_eq!(slots.len(), KEYS);
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), KEYS);
        assert!(slots.iter().all(|&s| s < 7 * 18 + 6));
    }

    #[test]
    fn rows_have_equal_width() {
        let widths: Vec<u32> = ROWS
            .iter()
            .map(|r| r.iter().map(|k| (k.gap + k.width) as u32).sum())
            .collect();
        // строки без блока навигации справа короче, остальные совпадают
        assert_eq!(widths[1], widths[2]);
        assert_eq!(widths[1], widths[5]);
        assert_eq!(widths[0], widths[1]);
    }
}
