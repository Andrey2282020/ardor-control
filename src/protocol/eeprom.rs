//! Карта EEPROM профиля мыши и модель настроек.
//!
//! Карта общая для мышей на JM03; значения сверены с дампом живой Impact PRO.
//!
//! | Адрес | Размер | Содержимое |
//! |---|---|---|
//! | 0x00 | 2 | частота опроса `[v][0x55−v]`: 1=1000, 2=500, 4=250, 8=125 Гц |
//! | 0x02 | 2 | число ступеней DPI (1…8) |
//! | 0x04 | 2 | активная ступень DPI (с нуля) |
//! | 0x0A | 2 | LOD: 1 = 1 мм, 2 = 2 мм, 3 = 0,7 мм |
//! | 0x0C | 32 | 8 ступеней DPI по 4 байта (см. [`dpi`](super::dpi)) |
//! | 0x2C | 32 | 8 цветов индикатора DPI `[R][G][B][0x55−Σ]` |
//! | 0x4C | 8 | эффект индикатора DPI (не редактируется) |
//! | 0x60 | 64 | матрица кнопок (см. [`buttons`](super::buttons)) |
//! | 0xA0 | 7 | подсветка корпуса — у Impact PRO её нет, не трогается |
//! | 0xA9 | 2 | debounce, мс |
//! | 0xAB | 2 | motion sync |
//! | 0xAD | 2 | время до сна, ×10 с |
//! | 0xAF | 2 | выпрямление линии (angle snapping) |
//! | 0xB1 | 2 | ripple control |
//! | 0xB9 | 2 | режим сенсора: 0 = LP, 1 = HP |

use super::buttons::{self, ButtonAction};
use super::color::Rgb;
use super::packet::{checksum, CHECKSUM_BASE};
use super::{dpi, model};
use syngui::{n_, t};

/// Ступеней DPI в таблице.
pub const DPI_SLOTS: usize = 8;

pub mod addr {
    pub const POLLING: u16 = 0x00;
    pub const DPI_COUNT: u16 = 0x02;
    pub const DPI_ACTIVE: u16 = 0x04;
    pub const LOD: u16 = 0x0A;
    pub const DPI_TABLE: u16 = 0x0C;
    pub const DPI_COLORS: u16 = 0x2C;
    pub const BUTTONS: u16 = 0x60;
    pub const DEBOUNCE: u16 = 0xA9;
    pub const MOTION_SYNC: u16 = 0xAB;
    pub const SENSOR_MODE: u16 = 0xB9;
    pub const SLEEP: u16 = 0xAD;
    pub const ANGLE_SNAP: u16 = 0xAF;
    pub const RIPPLE: u16 = 0xB1;
}

/// Частота опроса.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollingRate {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
}

impl PollingRate {
    pub const ALL: [PollingRate; 4] = [
        PollingRate::Hz125,
        PollingRate::Hz250,
        PollingRate::Hz500,
        PollingRate::Hz1000,
    ];

    pub fn hw(self) -> u8 {
        match self {
            PollingRate::Hz125 => 8,
            PollingRate::Hz250 => 4,
            PollingRate::Hz500 => 2,
            PollingRate::Hz1000 => 1,
        }
    }

    pub fn from_hw(v: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.hw() == v)
    }

    pub fn hz(self) -> u16 {
        match self {
            PollingRate::Hz125 => 125,
            PollingRate::Hz250 => 250,
            PollingRate::Hz500 => 500,
            PollingRate::Hz1000 => 1000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpiLevel {
    pub dpi: u16,
    pub color: Rgb,
}

/// Полный редактируемый профиль мыши.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceConfig {
    pub polling: PollingRate,
    /// Сколько ступеней DPI участвует в переключении (1…8).
    pub dpi_count: u8,
    /// Активная ступень (с нуля).
    pub dpi_active: u8,
    pub dpi: [DpiLevel; DPI_SLOTS],
    /// Высота отрыва — значение из [`model::LODS`].
    pub lod: u8,
    pub buttons: [ButtonAction; buttons::SLOTS],
    pub debounce_ms: u8,
    pub motion_sync: bool,
    /// Режим сенсора HP (High Performance) вместо LP (Low Power).
    pub sensor_hp: bool,
    /// Время до сна в десятках секунд.
    pub sleep_x10s: u8,
    pub angle_snap: bool,
    pub ripple: bool,
}

impl Default for DeviceConfig {
    /// Запасные значения для битых полей и симулятора. Это профиль,
    /// прочитанный с живой мыши, а не подтверждённые заводские настройки.
    fn default() -> Self {
        let dpis = [1000, 2800, 4800, 3200, 1600, 6400, 12_000, 26_000];
        let colors = [
            Rgb::new(255, 0, 0),
            Rgb::new(0, 0, 255),
            Rgb::new(0, 255, 0),
            Rgb::new(255, 255, 0),
            Rgb::new(0, 255, 255),
            Rgb::new(255, 0, 255),
            Rgb::new(255, 255, 255),
            Rgb::new(255, 255, 255),
        ];
        let mut buttons = [ButtonAction::Disabled; buttons::SLOTS];
        buttons[..6].copy_from_slice(&[
            ButtonAction::Left,
            ButtonAction::Right,
            ButtonAction::Middle,
            ButtonAction::Back,
            ButtonAction::Forward,
            ButtonAction::DpiLoop,
        ]);
        Self {
            polling: PollingRate::Hz1000,
            dpi_count: 3,
            dpi_active: 1,
            dpi: std::array::from_fn(|i| DpiLevel {
                dpi: dpis[i],
                color: colors[i],
            }),
            lod: 1,
            buttons,
            debounce_ms: 7,
            motion_sync: true,
            sensor_hp: false,
            sleep_x10s: 6,
            angle_snap: false,
            ripple: false,
        }
    }
}

/// Непрерывный участок EEPROM для записи.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub addr: u16,
    pub data: Vec<u8>,
    pub name: &'static str,
}

impl Region {
    /// Размер одной записи участка: таблицы DPI, цветов и кнопок состоят из
    /// 4-байтных записей со своей контрольной суммой, остальное — одна запись.
    fn record_len(&self) -> usize {
        match self.addr {
            addr::DPI_TABLE | addr::DPI_COLORS | addr::BUTTONS => 4,
            _ => self.data.len(),
        }
    }

    /// Записи, отличающиеся от `old`, — отдельными участками.
    fn changed_records(&self, old: &Region) -> Vec<Region> {
        let n = self.record_len();
        self.data
            .chunks(n)
            .zip(old.data.chunks(n))
            .enumerate()
            .filter(|(_, (new, old))| new != old)
            .map(|(i, (new, _))| Region {
                addr: self.addr + (i * n) as u16,
                data: new.to_vec(),
                name: self.name,
            })
            .collect()
    }
}

/// Что не удалось разобрать при чтении (поле взято из заводских значений).
pub type DecodeWarnings = Vec<&'static str>;

fn pair(v: u8) -> Vec<u8> {
    vec![v, CHECKSUM_BASE.wrapping_sub(v)]
}

fn read_pair(mem: &[u8], a: u16) -> Option<u8> {
    let a = a as usize;
    let (v, c) = (*mem.get(a)?, *mem.get(a + 1)?);
    (c == CHECKSUM_BASE.wrapping_sub(v)).then_some(v)
}

impl DeviceConfig {
    /// Разбирает образ профиля мыши (адрес 0 → `mem[0]`). Битые поля
    /// заменяются заводскими и перечисляются в предупреждениях.
    pub fn decode(mem: &[u8]) -> (Self, DecodeWarnings) {
        let d = Self::default();
        let mut warn = DecodeWarnings::new();
        let mut get = |a: u16, name: &'static str, ok: &dyn Fn(u8) -> bool| -> Option<u8> {
            match read_pair(mem, a) {
                Some(v) if ok(v) => Some(v),
                _ => {
                    warn.push(name);
                    None
                }
            }
        };

        let polling = get(addr::POLLING, n_!("частота опроса"), &|v| {
            PollingRate::from_hw(v).is_some()
        })
        .and_then(PollingRate::from_hw)
        .unwrap_or(d.polling);
        let dpi_count = get(
            addr::DPI_COUNT,
            n_!("число ступеней DPI"),
            &|v| (1..=8).contains(&v),
        )
        .unwrap_or(d.dpi_count);
        let dpi_active =
            get(addr::DPI_ACTIVE, n_!("активная ступень DPI"), &|v| v < 8).unwrap_or(d.dpi_active);
        let lod = get(addr::LOD, n_!("LOD"), &|v| {
            model::LODS.iter().any(|l| l.hw == v)
        })
        .unwrap_or(d.lod);
        let debounce_ms =
            get(addr::DEBOUNCE, n_!("debounce"), &|v| v <= 30).unwrap_or(d.debounce_ms);
        let sensor_hp = get(addr::SENSOR_MODE, n_!("режим сенсора"), &|v| {
            v <= 1
        })
        .map_or(d.sensor_hp, |v| v != 0);
        let motion_sync = get(addr::MOTION_SYNC, n_!("motion sync"), &|v| v <= 1)
            .map_or(d.motion_sync, |v| v != 0);
        let sleep_x10s = get(addr::SLEEP, n_!("время до сна"), &|v| v > 0).unwrap_or(d.sleep_x10s);
        let angle_snap = get(addr::ANGLE_SNAP, n_!("выпрямление линии"), &|_| true)
            .map_or(d.angle_snap, |v| v != 0);
        let ripple = get(addr::RIPPLE, n_!("ripple"), &|_| true).map_or(d.ripple, |v| v != 0);
        let slice = |a: u16, n: usize| mem.get(a as usize..a as usize + n);

        let mut dpi_levels = d.dpi;
        let mut dpi_bad = false;
        for (i, lvl) in dpi_levels.iter_mut().enumerate() {
            let off = i as u16 * 4;
            match slice(addr::DPI_TABLE + off, 4).and_then(dpi::decode_level) {
                Some(v) => lvl.dpi = v,
                None => dpi_bad |= i < dpi_count as usize,
            }
            match slice(addr::DPI_COLORS + off, 4) {
                Some(c) if c[3] == checksum(&c[..3]) => lvl.color = Rgb::new(c[0], c[1], c[2]),
                _ => dpi_bad |= i < dpi_count as usize,
            }
        }
        if dpi_bad {
            warn.push(n_!("таблица DPI"));
        }

        let mut buttons = d.buttons;
        for (i, b) in buttons.iter_mut().enumerate() {
            match slice(addr::BUTTONS + i as u16 * 4, 4).and_then(ButtonAction::decode) {
                Some(v) => *b = v,
                None if i < buttons::PHYSICAL.len() => warn.push(n_!("назначение кнопок")),
                None => {}
            }
        }

        warn.dedup();
        let cfg = Self {
            polling,
            dpi_count,
            dpi_active: dpi_active.min(dpi_count - 1),
            dpi: dpi_levels,
            lod,
            buttons,
            debounce_ms,
            motion_sync,
            sensor_hp,
            sleep_x10s,
            angle_snap,
            ripple,
        };
        (cfg, warn)
    }

    /// Все записываемые участки профиля.
    pub fn regions(&self) -> Vec<Region> {
        let mut dpi_tab = Vec::with_capacity(32);
        let mut colors = Vec::with_capacity(32);
        for l in &self.dpi {
            dpi_tab.extend_from_slice(&dpi::encode_level(l.dpi));
            let c = [l.color.r, l.color.g, l.color.b];
            colors.extend_from_slice(&c);
            colors.push(checksum(&c));
        }
        let buttons: Vec<u8> = self.buttons.iter().flat_map(|b| b.encode()).collect();
        vec![
            Region {
                addr: addr::POLLING,
                data: pair(self.polling.hw()),
                name: n_!("частота опроса"),
            },
            Region {
                addr: addr::DPI_COUNT,
                data: pair(self.dpi_count),
                name: n_!("число ступеней DPI"),
            },
            Region {
                addr: addr::DPI_ACTIVE,
                data: pair(self.dpi_active.min(self.dpi_count.saturating_sub(1))),
                name: n_!("активная ступень DPI"),
            },
            Region {
                addr: addr::LOD,
                data: pair(self.lod),
                name: n_!("LOD"),
            },
            Region {
                addr: addr::DPI_TABLE,
                data: dpi_tab,
                name: n_!("значения DPI"),
            },
            Region {
                addr: addr::DPI_COLORS,
                data: colors,
                name: n_!("цвета DPI"),
            },
            Region {
                addr: addr::BUTTONS,
                data: buttons,
                name: n_!("кнопки"),
            },
            Region {
                addr: addr::DEBOUNCE,
                data: pair(self.debounce_ms),
                name: n_!("debounce"),
            },
            Region {
                addr: addr::SLEEP,
                data: pair(self.sleep_x10s),
                name: n_!("время до сна"),
            },
            Region {
                addr: addr::ANGLE_SNAP,
                data: pair(self.angle_snap as u8),
                name: n_!("выпрямление линии"),
            },
            Region {
                addr: addr::RIPPLE,
                data: pair(self.ripple as u8),
                name: n_!("ripple"),
            },
            Region {
                addr: addr::MOTION_SYNC,
                data: pair(self.motion_sync as u8),
                name: n_!("motion sync"),
            },
            Region {
                addr: addr::SENSOR_MODE,
                data: pair(self.sensor_hp as u8),
                name: n_!("режим сенсора"),
            },
        ]
    }

    /// Участки, отличающиеся от `old`, — только их и нужно писать. Таблицы
    /// дробятся до изменённых 4-байтных записей.
    pub fn changed_regions(&self, old: &DeviceConfig) -> Vec<Region> {
        self.regions()
            .into_iter()
            .zip(old.regions())
            .filter(|(new, old)| new.data != old.data)
            .flat_map(|(new, old)| new.changed_records(&old))
            .collect()
    }

    /// Проверка перед записью: хотя бы одна физическая кнопка — левый клик
    /// (`tc_msg1` оригинала), иначе мышью станет невозможно пользоваться.
    pub fn validate(&self) -> Result<(), String> {
        let has_left = buttons::PHYSICAL
            .iter()
            .any(|&(_, slot)| self.buttons[slot] == ButtonAction::Left);
        if !has_left {
            return Err(t!(
                "Хотя бы одна кнопка должна быть назначена как «Левый клик»"
            ));
        }
        if self.dpi_count == 0 {
            return Err(t!("Нельзя отключить все ступени DPI"));
        }
        let max = model::MAX_DPI_STAGES;
        if self.dpi_count > max {
            return Err(t!("У этой мыши не больше {n} ступеней DPI", n = max));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Профиль исправной Impact PRO, снятый 29.12.2026.
    #[rustfmt::skip]
    const IMPACT_LIVE_DUMP: [u8; 192] = [
        0x01, 0x54, 0x03, 0x52, 0x01, 0x54, 0x00, 0x55, 0x00, 0x55, 0x01, 0x54, 0x1D, 0x1D, 0x00, 0x1B,
        0x37, 0x37, 0x00, 0xE7, 0x5F, 0x5F, 0x00, 0x97, 0x07, 0x07, 0x88, 0xBF, 0x1F, 0x1F, 0x00, 0x17,
        0x7F, 0x7F, 0x00, 0x57, 0x7F, 0x7F, 0x00, 0x57, 0x7F, 0x7F, 0x00, 0x57, 0xFF, 0x00, 0x00, 0x56,
        0x00, 0xFF, 0xFF, 0x57, 0xFF, 0xFF, 0x00, 0x57, 0xFF, 0xFF, 0xFF, 0x58, 0x00, 0xFF, 0x00, 0x56,
        0xFF, 0x00, 0xFF, 0x57, 0x00, 0xFF, 0xFF, 0x57, 0xFF, 0xFF, 0xFF, 0x58, 0x02, 0x53, 0x80, 0xD5,
        0x03, 0x52, 0x00, 0x55, 0xFF, 0x00, 0xFF, 0x57, 0x00, 0x55, 0x80, 0xD5, 0x03, 0x52, 0x00, 0x55,
        0x01, 0x01, 0x00, 0x53, 0x01, 0x02, 0x00, 0x52, 0x01, 0x04, 0x00, 0x50, 0x01, 0x08, 0x00, 0x4C,
        0x01, 0x10, 0x00, 0x44, 0x02, 0x01, 0x00, 0x52, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00, 0x00, 0x55,
        0x07, 0x00, 0x00, 0x4E, 0x02, 0x02, 0x00, 0x51, 0x02, 0x03, 0x00, 0x50, 0x04, 0x0A, 0x03, 0x44,
        0x00, 0x00, 0x00, 0x55, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00, 0x00, 0x55,
        0x01, 0xFF, 0x00, 0xFF, 0x07, 0x09, 0x46, 0x00, 0x55, 0x07, 0x4E, 0x00, 0x55, 0x06, 0x4F, 0x00,
        0x55, 0x00, 0x55, 0x00, 0x55, 0x00, 0x55, 0x5A, 0xFB, 0x00, 0x55, 0x0A, 0x4B, 0xFF, 0xFF, 0xFF,
    ];

    #[test]
    fn live_dump_decodes() {
        let (c, warn) = DeviceConfig::decode(&IMPACT_LIVE_DUMP);
        assert!(warn.is_empty(), "{warn:?}");
        assert_eq!(c.polling, PollingRate::Hz1000);
        assert_eq!(c.dpi_count, 3);
        assert_eq!(c.dpi_active, 1);
        let dpis: Vec<u16> = c.dpi[..4].iter().map(|l| l.dpi).collect();
        assert_eq!(dpis, [1500, 2800, 4800, 26_000]);
        assert_eq!(c.debounce_ms, 7);
        assert_eq!(c.buttons[0], ButtonAction::Left);
        assert_eq!(c.buttons[5], ButtonAction::DpiLoop);
    }

    #[test]
    fn regions_reproduce_live_bytes() {
        let (c, _) = DeviceConfig::decode(&IMPACT_LIVE_DUMP);
        for r in c.regions() {
            let a = r.addr as usize;
            assert_eq!(
                &IMPACT_LIVE_DUMP[a..a + r.data.len()],
                &r.data[..],
                "{}",
                r.name
            );
        }
        assert!(c.changed_regions(&c).is_empty());
    }

    #[test]
    fn broken_fields_fall_back_to_defaults() {
        let mut mem = IMPACT_LIVE_DUMP;
        mem[1] = 0; // битая пара частоты
        mem[0x0A] = 9; // неизвестный LOD
        let (c, warn) = DeviceConfig::decode(&mem);
        assert_eq!(c.polling, PollingRate::Hz1000);
        assert_eq!(c.lod, 1);
        assert_eq!(warn, vec!["частота опроса", "LOD"]);
    }

    #[test]
    fn body_led_block_is_never_written() {
        let cfg = DeviceConfig::default();
        assert!(cfg
            .regions()
            .iter()
            .all(|r| r.addr + r.data.len() as u16 <= 0xA0 || r.addr >= 0xA7));
    }

    #[test]
    fn writes_only_changed_records() {
        let (old, _) = DeviceConfig::decode(&IMPACT_LIVE_DUMP);
        let mut new = old.clone();
        new.dpi[1].dpi = 2000;
        new.dpi[2].color = Rgb::new(1, 2, 3);
        new.buttons[4] = ButtonAction::DpiUp;
        new.motion_sync = !old.motion_sync;
        let got: Vec<(u16, usize)> = new
            .changed_regions(&old)
            .iter()
            .map(|r| (r.addr, r.data.len()))
            .collect();
        assert_eq!(
            got,
            vec![(0x10, 4), (0x34, 4), (0x70, 4), (addr::MOTION_SYNC, 2)]
        );
    }

    #[test]
    fn dpi_stages_are_limited() {
        let mut cfg = DeviceConfig {
            dpi_count: 7,
            ..Default::default()
        };
        assert!(cfg.validate().is_err());
        cfg.dpi_count = 6;
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn validate_requires_left_click() {
        let mut c = DeviceConfig::default();
        assert!(c.validate().is_ok());
        c.buttons[0] = ButtonAction::Right;
        assert!(c.validate().is_err());
        c.buttons[4] = ButtonAction::Left;
        assert!(c.validate().is_ok());
    }
}
