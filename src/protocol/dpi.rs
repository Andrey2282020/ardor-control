//! Кодирование ступеней DPI сенсора PAW3395.
//!
//! Ступень в EEPROM: `[code_x][code_y][flags][0x55 − Σ]`. Код 10-битный:
//! младшие 8 бит — в `code_x`/`code_y`, старшие 2 — в `flags` (биты 7–6 для X,
//! 3–2 для Y). `dpi = 50 · (code + 1)`. Флаги множителя `0x22` (база 100) и
//! `0x11` (×2) приложение не пишет, но учитывает при чтении.

use super::packet::checksum;

pub const MIN: u16 = 50;
pub const MAX: u16 = 26_000;
pub const STEP: u16 = 50;

/// Приводит значение к сетке DPI, которую умеет сенсор.
pub fn snap(dpi: u16) -> u16 {
    let dpi = dpi.clamp(MIN, MAX);
    ((dpi + STEP / 2) / STEP * STEP).clamp(MIN, MAX)
}

pub fn encode_level(dpi: u16) -> [u8; 4] {
    let code = snap(dpi) / STEP - 1;
    let hi = (code >> 8) as u8 & 0x03;
    let lo = code as u8;
    let flags = (hi << 6) | (hi << 2);
    [lo, lo, flags, checksum(&[lo, lo, flags])]
}

/// Декодирует ступень (ось X). `None` — битая контрольная сумма или
/// значение вне диапазона сенсора.
pub fn decode_level(raw: &[u8]) -> Option<u16> {
    if raw.len() < 4 || raw[3] != checksum(&raw[..3]) {
        return None;
    }
    let flags = raw[2];
    let code = raw[0] as u32 | ((flags as u32 >> 6) << 8);
    let base = if flags & 0x22 != 0 { 100 } else { 50 };
    let mut dpi = (code + 1) * base;
    if flags & 0x11 != 0 {
        dpi *= 2;
    }
    (MIN as u32..=MAX as u32)
        .contains(&dpi)
        .then_some(dpi as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_codes() {
        // 400: код 7, старших бит нет.
        assert_eq!(encode_level(400), [0x07, 0x07, 0x00, 0x47]);
        // 1500 и 2800 — из профиля живой мыши.
        assert_eq!(encode_level(1500), [0x1D, 0x1D, 0x00, 0x1B]);
        assert_eq!(encode_level(2800), [0x37, 0x37, 0x00, 0xE7]);
        // 12 850: код 256 — старшая единица в битах 6 и 2.
        assert_eq!(&encode_level(12_850)[..3], &[0x00, 0x00, 0x44]);
        assert_eq!(decode_level(&encode_level(26_000)), Some(26_000));
    }

    #[test]
    fn roundtrip_whole_range() {
        for d in (MIN..=MAX).step_by(STEP as usize) {
            assert_eq!(decode_level(&encode_level(d)), Some(d), "{d}");
        }
    }

    #[test]
    fn snapping() {
        assert_eq!(snap(0), 50);
        assert_eq!(snap(820), 800);
        assert_eq!(snap(830), 850);
        assert_eq!(snap(40_000), 26_000);
    }

    #[test]
    fn broken_checksum_rejected() {
        assert_eq!(decode_level(&[0x07, 0x07, 0x00, 0x48]), None);
    }

    #[test]
    fn multiplier_flags() {
        let level = |code: u8, flags: u8| [code, code, flags, checksum(&[code, code, flags])];
        assert_eq!(decode_level(&level(7, 0x22)), Some(800));
        assert_eq!(decode_level(&level(7, 0x11)), Some(800));
        assert_eq!(decode_level(&level(7, 0x33)), Some(1600));
    }
}
