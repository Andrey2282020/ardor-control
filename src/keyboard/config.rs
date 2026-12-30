//! Настройки подсветки. Прочитать их с клавиатуры нечем, поэтому приложение
//! хранит последний выбор в `~/.config/ardor-mouse/keyboard.conf`.

use super::layout::KEYS;
use crate::protocol::color::Rgb;
use std::path::PathBuf;
use syngui::{n_, t};

/// Наибольшие яркость и скорость.
pub const LEVEL_MAX: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Static,
    Custom,
    Breathing,
    Wave,
    Neon,
    Snake,
    Reactive,
    Aurora,
    Ripple,
    Random,
    Cross,
    Equalizer,
    Diagonal,
}

impl Effect {
    pub const ALL: [Effect; 13] = [
        Effect::Static,
        Effect::Custom,
        Effect::Breathing,
        Effect::Wave,
        Effect::Neon,
        Effect::Snake,
        Effect::Reactive,
        Effect::Aurora,
        Effect::Ripple,
        Effect::Random,
        Effect::Cross,
        Effect::Equalizer,
        Effect::Diagonal,
    ];

    pub fn hw(self) -> u8 {
        match self {
            Effect::Static => 0,
            Effect::Breathing => 1,
            Effect::Wave => 2,
            Effect::Neon => 3,
            Effect::Snake => 5,
            Effect::Reactive => 6,
            Effect::Aurora => 7,
            Effect::Ripple => 8,
            // 9, 11–13 найдены перебором на Blade PRO; 14 выглядит как 13
            Effect::Random => 9,
            Effect::Custom => 10,
            Effect::Cross => 11,
            Effect::Equalizer => 12,
            Effect::Diagonal => 13,
        }
    }

    pub fn label(self) -> String {
        match self {
            Effect::Static => t!("Один цвет"),
            Effect::Custom => t!("По клавишам"),
            Effect::Breathing => t!("Дыхание"),
            Effect::Wave => t!("Волна"),
            Effect::Neon => t!("Неон"),
            Effect::Snake => t!("Змейка"),
            Effect::Reactive => t!("Реакция на нажатие"),
            Effect::Aurora => t!("Сияние"),
            Effect::Ripple => t!("Круги"),
            Effect::Random => t!("Случайные огни"),
            Effect::Cross => t!("Крест от нажатия"),
            Effect::Equalizer => t!("Эквалайзер"),
            Effect::Diagonal => t!("Диагональная волна"),
        }
    }

    pub fn has_speed(self) -> bool {
        !matches!(self, Effect::Static | Effect::Custom)
    }

    /// Умеет ли эффект переливаться радугой вместо выбранного цвета. Статика
    /// на клавиатуре этот флаг не слушает (проверено на железе).
    pub fn has_rainbow(self) -> bool {
        !matches!(self, Effect::Static | Effect::Custom)
    }

    pub fn has_background(self) -> bool {
        !matches!(self, Effect::Static | Effect::Custom)
    }

    /// Допустимые значения байта направления (пусто — не настраивается).
    pub fn directions(self) -> &'static [u8] {
        match self {
            Effect::Wave => &[0, 1, 2, 3, 4, 5],
            Effect::Snake => &[6, 7],
            Effect::Aurora => &[4, 5],
            _ => &[],
        }
    }
}

pub fn direction_label(d: u8) -> &'static str {
    match d {
        0 => n_!("Вправо"),
        1 => n_!("Влево"),
        2 => n_!("Вверх"),
        3 => n_!("Вниз"),
        4 => n_!("Наружу"),
        5 => n_!("Внутрь"),
        6 => n_!("По часовой"),
        _ => n_!("Против часовой"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub effect: Effect,
    pub brightness: u8,
    pub speed: u8,
    pub color: Rgb,
    pub background: Rgb,
    pub direction: u8,
    pub rainbow: bool,
    /// Цвета режима «По клавишам», в порядке [`keys`](super::layout::keys).
    pub keys: [Rgb; KEYS],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            effect: Effect::Static,
            brightness: LEVEL_MAX,
            speed: 2,
            color: Rgb::new(255, 0, 0),
            background: Rgb::new(0, 0, 0),
            direction: 0,
            rainbow: false,
            keys: [Rgb::new(0, 0, 0); KEYS],
        }
    }
}

fn hex(c: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn unhex(s: &str) -> Option<Rgb> {
    let s = s.trim();
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Rgb::new((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("ardor-mouse").join("keyboard.conf"))
}

impl Config {
    fn render(&self) -> String {
        let keys: Vec<String> = self.keys.iter().map(|&c| hex(c)).collect();
        format!(
            "effect = {}\nbrightness = {}\nspeed = {}\ncolor = {}\nbackground = {}\n\
             direction = {}\nrainbow = {}\nkeys = {}\n",
            self.effect.hw(),
            self.brightness,
            self.speed,
            hex(self.color),
            hex(self.background),
            self.direction,
            self.rainbow,
            keys.join(",")
        )
    }

    /// Непонятные строки и значения пропускаются — остаётся умолчание.
    fn parse(text: &str) -> Self {
        let mut c = Self::default();
        let level = |v: &str| v.parse::<u8>().ok().filter(|&n| n <= LEVEL_MAX);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "effect" => {
                    if let Some(e) = Effect::ALL.into_iter().find(|e| v.parse() == Ok(e.hw())) {
                        c.effect = e;
                    }
                }
                "brightness" => c.brightness = level(v).unwrap_or(c.brightness),
                "speed" => c.speed = level(v).unwrap_or(c.speed),
                "color" => c.color = unhex(v).unwrap_or(c.color),
                "background" => c.background = unhex(v).unwrap_or(c.background),
                "direction" => c.direction = v.parse().ok().filter(|&d| d <= 7).unwrap_or(0),
                "rainbow" => c.rainbow = v == "true",
                "keys" => {
                    for (slot, s) in c.keys.iter_mut().zip(v.split(',')) {
                        *slot = unhex(s).unwrap_or(*slot);
                    }
                }
                _ => {}
            }
        }
        c
    }

    /// Есть ли сохранённый выбор: без него неизвестно, что горит на клавиатуре.
    pub fn exists() -> bool {
        path().is_some_and(|p| p.is_file())
    }

    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(p) = path() else { return Ok(()) };
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(p, self.render())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut c = Config {
            effect: Effect::Wave,
            direction: 3,
            rainbow: true,
            ..Config::default()
        };
        c.keys[86] = Rgb::new(1, 2, 3);
        assert_eq!(Config::parse(&c.render()), c);
    }

    #[test]
    fn garbage_keeps_defaults() {
        let c = Config::parse("effect = 99\nbrightness = 200\ncolor = +1ffff\nkeys = zz\n");
        assert_eq!(c, Config::default());
    }
}
