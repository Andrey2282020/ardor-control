//! Назначение кнопок — матрица EEPROM 0x60…0x9F (16 слотов × 4 байта).
//!
//! Слот: `[type][b1][b2][0x55 − Σ]`, где `type | b1 << 8 | b2 << 16` — это
//! «hw value» прошивки (например, 0x101 → `01 01 00`).

use super::packet::checksum;
use syngui::{n_, t};

/// Слотов в матрице кнопок.
pub const SLOTS: usize = 16;

/// Физические кнопки мыши: подпись и индекс слота в матрице.
/// Номера совпадают с цифрами на схеме кнопок.
pub const PHYSICAL: [(&str, usize); 6] = [
    (n_!("Левая кнопка"), 0),
    (n_!("Правая кнопка"), 1),
    (n_!("Колесо (нажатие)"), 2),
    (n_!("Боковая передняя"), 4),
    (n_!("Боковая задняя"), 3),
    (n_!("Кнопка DPI"), 5),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAction {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    DpiLoop,
    DpiUp,
    DpiDown,
    Disabled,
    /// Функция, которую приложение не умеет редактировать (макрос,
    /// «огонь», мультимедиа…) — хранится как есть и не портится при записи.
    Other([u8; 3]),
}

impl ButtonAction {
    /// Варианты, доступные в выпадающем списке.
    pub const CHOICES: [ButtonAction; 9] = [
        ButtonAction::Left,
        ButtonAction::Right,
        ButtonAction::Middle,
        ButtonAction::Back,
        ButtonAction::Forward,
        ButtonAction::DpiLoop,
        ButtonAction::DpiUp,
        ButtonAction::DpiDown,
        ButtonAction::Disabled,
    ];

    pub fn bytes(self) -> [u8; 3] {
        match self {
            ButtonAction::Left => [0x01, 0x01, 0x00],
            ButtonAction::Right => [0x01, 0x02, 0x00],
            ButtonAction::Middle => [0x01, 0x04, 0x00],
            ButtonAction::Back => [0x01, 0x08, 0x00],
            ButtonAction::Forward => [0x01, 0x10, 0x00],
            ButtonAction::DpiLoop => [0x02, 0x01, 0x00],
            ButtonAction::DpiUp => [0x02, 0x02, 0x00],
            ButtonAction::DpiDown => [0x02, 0x03, 0x00],
            ButtonAction::Disabled => [0x00, 0x00, 0x00],
            ButtonAction::Other(b) => b,
        }
    }

    pub fn from_bytes(b: [u8; 3]) -> Self {
        Self::CHOICES
            .into_iter()
            .find(|a| a.bytes() == b)
            .unwrap_or(ButtonAction::Other(b))
    }

    pub fn encode(self) -> [u8; 4] {
        let [a, b, c] = self.bytes();
        [a, b, c, checksum(&[a, b, c])]
    }

    pub fn decode(raw: &[u8]) -> Option<Self> {
        if raw.len() < 4 || raw[3] != checksum(&raw[..3]) {
            return None;
        }
        Some(Self::from_bytes([raw[0], raw[1], raw[2]]))
    }

    pub fn label(self) -> String {
        match self {
            ButtonAction::Left => t!("Левый клик"),
            ButtonAction::Right => t!("Правый клик"),
            ButtonAction::Middle => t!("Средний клик"),
            ButtonAction::Back => t!("Назад"),
            ButtonAction::Forward => t!("Вперёд"),
            ButtonAction::DpiLoop => t!("Цикл DPI"),
            ButtonAction::DpiUp => t!("DPI +"),
            ButtonAction::DpiDown => t!("DPI −"),
            ButtonAction::Disabled => t!("Отключена"),
            ButtonAction::Other([t, a, b]) => {
                let kind = match t {
                    0x04 => t!("Кнопка «Огонь»"),
                    0x05 => t!("Клавиша клавиатуры"),
                    0x06 => t!("Макрос"),
                    _ => t!("Спецфункция"),
                };
                format!("{kind} ({t:02X} {a:02X} {b:02X})")
            }
        }
    }

    /// Строковый id для `Dropdown`.
    pub fn id(self) -> String {
        let [a, b, c] = self.bytes();
        format!("{a:02x}{b:02x}{c:02x}")
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let v = u32::from_str_radix(id, 16).ok()?;
        Some(Self::from_bytes([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Первые шесть слотов матрицы с живой Impact PRO.
    const LIVE: [[u8; 4]; 6] = [
        [0x01, 0x01, 0x00, 0x53],
        [0x01, 0x02, 0x00, 0x52],
        [0x01, 0x04, 0x00, 0x50],
        [0x01, 0x08, 0x00, 0x4C],
        [0x01, 0x10, 0x00, 0x44],
        [0x02, 0x01, 0x00, 0x52],
    ];

    #[test]
    fn decodes_live_matrix() {
        for (raw, act) in LIVE.iter().zip(ButtonAction::CHOICES.into_iter().take(6)) {
            assert_eq!(ButtonAction::decode(raw), Some(act));
            assert_eq!(&act.encode(), raw);
        }
    }

    #[test]
    fn id_roundtrip() {
        for a in ButtonAction::CHOICES {
            assert_eq!(ButtonAction::from_id(&a.id()), Some(a));
        }
        let other = ButtonAction::Other([0x06, 0x02, 0x00]);
        assert_eq!(ButtonAction::from_id(&other.id()), Some(other));
    }
}
