//! Протокол подсветки клавиатуры Winbond `0416:b23c`: 64-байтные отчёты,
//! Report ID 1. Реализованы только команды, описанные и проверенные для
//! подсветки; команды логотипа (0x08) не отправляются.

use super::config::{Config, Effect};
use super::layout::{keys, KEYS};
use crate::protocol::color::Rgb;

pub const REPORT_LEN: usize = 64;
pub type Report = [u8; REPORT_LEN];

pub const REPORT_ID: u8 = 0x01;
pub const CMD_MODE: u8 = 0x07;
pub const CMD_COLORS: u8 = 0x09;
pub const CMD_VERSION: u8 = 0x0D;

/// Максимум канала в пакетах индивидуальных цветов.
const CHANNEL_MAX: u16 = 0xC1;
/// Скорость, с которой уходят Static и Custom (своей у них нет).
const FIXED_SPEED: u8 = 2;

fn report(cmd: u8) -> Report {
    let mut r = [0u8; REPORT_LEN];
    r[0] = REPORT_ID;
    r[1] = cmd;
    r
}

pub fn version_request() -> Report {
    report(CMD_VERSION)
}

/// Строка версии из ответа на 0x0D.
pub fn parse_version(raw: &[u8]) -> Option<String> {
    if raw.len() < 6 || raw[0] != REPORT_ID || raw[1] != CMD_VERSION {
        return None;
    }
    let text: String = raw[2..]
        .iter()
        .skip_while(|b| !b.is_ascii_graphic())
        .take_while(|b| b.is_ascii_graphic())
        .map(|&b| b as char)
        .collect();
    (!text.is_empty()).then_some(text)
}

fn mode_report(cfg: &Config) -> Report {
    let e = cfg.effect;
    let mut r = report(CMD_MODE);
    r[5] = 0x0E;
    r[6] = e.hw();
    r[7] = cfg.brightness;
    r[8] = if e.has_speed() {
        cfg.speed
    } else {
        FIXED_SPEED
    };
    let (first, second) = match e {
        Effect::Custom => (Rgb::new(0, 0, 255), Rgb::new(0, 0, 0)),
        _ => (cfg.color, cfg.background),
    };
    r[9..12].copy_from_slice(&[first.r, first.g, first.b]);
    r[12..15].copy_from_slice(&[second.r, second.g, second.b]);
    r[15] = if e.directions().contains(&cfg.direction) {
        cfg.direction
    } else {
        e.directions().first().copied().unwrap_or(0)
    };
    r[16] = u8::from(e == Effect::Custom || (e.has_rainbow() && cfg.rainbow));
    r
}

fn scale(c: u8) -> u8 {
    (u16::from(c) * CHANNEL_MAX / 255) as u8
}

/// Восемь пакетов цветов: семь по 18 троек и один на 6.
fn color_reports(colors: &[Rgb; KEYS]) -> Vec<Report> {
    let mut out: Vec<Report> = (0..8u8)
        .map(|i| {
            let mut r = report(CMD_COLORS);
            r[4] = i;
            r[5] = if i == 7 { 0x12 } else { 0x36 };
            r
        })
        .collect();
    for (key, c) in keys().zip(colors) {
        let (msg, idx) = (usize::from(key.slot / 18), usize::from(key.slot % 18));
        let at = 6 + idx * 3;
        out[msg][at..at + 3].copy_from_slice(&[scale(c.r), scale(c.g), scale(c.b)]);
    }
    out
}

/// Всё, что нужно отправить, чтобы клавиатура показала `cfg`.
pub fn apply_reports(cfg: &Config) -> Vec<Report> {
    let mut out = vec![mode_report(cfg)];
    if cfg.effect == Effect::Custom {
        out.extend(color_reports(&cfg.keys));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_red() {
        let cfg = Config {
            effect: Effect::Static,
            color: Rgb::new(255, 0, 0),
            brightness: 4,
            ..Config::default()
        };
        let r = apply_reports(&cfg);
        assert_eq!(r.len(), 1);
        assert_eq!(
            &r[0][..17],
            &[1, 7, 0, 0, 0, 0x0E, 0, 4, 2, 255, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn custom_is_mode_plus_eight_color_reports() {
        let mut cfg = Config {
            effect: Effect::Custom,
            ..Config::default()
        };
        cfg.keys = [Rgb::new(0, 255, 0); KEYS];
        let r = apply_reports(&cfg);
        assert_eq!(r.len(), 9);
        assert_eq!(r[0][6], 10);
        assert_eq!(&r[1][..6], &[1, 9, 0, 0, 0, 0x36]);
        assert_eq!(&r[8][..6], &[1, 9, 0, 0, 7, 0x12]);
        // Esc — слот 0, канал масштабирован до 0xC1
        assert_eq!(&r[1][6..9], &[0, 0xC1, 0]);
        // слот 1 не занят
        assert_eq!(&r[1][9..12], &[0, 0, 0]);
        let lit = r[1..]
            .iter()
            .flat_map(|p| p[6..].as_chunks::<3>().0)
            .filter(|c| c[1] != 0)
            .count();
        assert_eq!(lit, KEYS);
    }

    #[test]
    fn foreign_direction_is_replaced() {
        let cfg = Config {
            effect: Effect::Snake,
            direction: 1,
            ..Config::default()
        };
        assert_eq!(apply_reports(&cfg)[0][15], 6);
    }

    #[test]
    fn parses_version() {
        let mut raw = [0u8; 64];
        raw[0] = 1;
        raw[1] = 0x0D;
        let s = b"2NUC,01,KB,FL,K191ZETRGB,V1.05.03";
        raw[5..5 + s.len()].copy_from_slice(s);
        assert_eq!(
            parse_version(&raw).as_deref(),
            Some("2NUC,01,KB,FL,K191ZETRGB,V1.05.03")
        );
        raw[1] = 7;
        assert_eq!(parse_version(&raw), None);
    }
}
