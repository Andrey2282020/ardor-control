//! Параметры ARDOR GAMING Impact PRO (контроллер JM03 / Compx).

use super::eeprom::PollingRate;

pub const NAME: &str = "Impact PRO";
/// Название сенсора для интерфейса.
pub const SENSOR: &str = "PAW3395";
pub const VID: u16 = 0x3554;
/// 2.4G-приёмник. Проводное подключение не проверено и не поддерживается.
pub const PID: u16 = 0xF53C;
/// Ступеней DPI в интерфейсе (в таблице EEPROM места на 8).
pub const MAX_DPI_STAGES: u8 = 6;
/// Сколько байт профиля читать.
pub const PROFILE_LEN: usize = 0xC0;
pub const POLLING_RATES: &[PollingRate] = &PollingRate::ALL;

/// Вариант высоты отрыва: значение в EEPROM 0x0A и высота в десятых мм.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lod {
    pub hw: u8,
    pub tenths_mm: u8,
}

pub const LODS: &[Lod] = &[
    Lod {
        hw: 3,
        tenths_mm: 7,
    },
    Lod {
        hw: 1,
        tenths_mm: 10,
    },
    Lod {
        hw: 2,
        tenths_mm: 20,
    },
];
