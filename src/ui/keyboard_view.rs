//! Подсветка под клавишами на экране. Анимации эффектов — приближение: как
//! именно их рисует прошивка, приложение не знает.

use crate::keyboard::config::{Config, Effect, LEVEL_MAX};
use crate::keyboard::layout::{KEYS, ROWS};
use crate::protocol::color::Rgb;
use std::f32::consts::TAU;
use syngui::prelude::*;

/// Ширина четверти клавиши, px.
pub const QUARTER: u8 = 9;
/// Шаг рядов: высота клавиши 33 px и зазор 3 px.
const ROW: f32 = 36.0;
const KEY_H: f32 = 33.0;

/// Прямоугольники клавиш `(x, y, ширина)` в порядке раскладки.
fn rects() -> Vec<(f32, f32, f32)> {
    let q = f32::from(QUARTER);
    let mut out = Vec::with_capacity(KEYS);
    for (row, keys) in ROWS.iter().enumerate() {
        // Row добавляет 3 px после каждого элемента, включая пустые места
        let mut x = 0.0;
        for key in *keys {
            x += f32::from(key.gap) * q;
            out.push((x, row as f32 * ROW, f32::from(key.width) * q - 3.0));
            x += f32::from(key.width) * q;
        }
    }
    out
}

fn size() -> (f32, f32) {
    let w = rects().iter().map(|r| r.0 + r.2).fold(0.0, f32::max);
    (w, ROWS.len() as f32 * ROW - 3.0)
}

/// Холст с цветами клавиш; `colors(t)` вызывается на каждом кадре.
pub fn glow(
    colors: impl Fn(f32) -> [Rgb; KEYS] + Send + Sync + 'static,
    animated: bool,
) -> impl Widget {
    let rects = rects();
    let (w, h) = size();
    Canvas::new(move |cx, t| {
        for (&(x, y, w), c) in rects.iter().zip(colors(t)) {
            if c != Rgb::default() {
                // чуть приглушено, чтобы подписи читались
                cx.set_color(Color::from_srgb(c.r, c.g, c.b, 0.85));
                cx.fill_rounded_rect(x, y, w, KEY_H, 6.0);
            }
        }
    })
    .size(w, h)
    .animated(animated)
}

fn scaled(c: Rgb, k: f32) -> Rgb {
    let f = |v: u8| (f32::from(v) * k.clamp(0.0, 1.0)) as u8;
    Rgb::new(f(c.r), f(c.g), f(c.b))
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let (x, y) = (scaled(a, k), scaled(b, 1.0 - k));
    Rgb::new(
        x.r.saturating_add(y.r),
        x.g.saturating_add(y.g),
        x.b.saturating_add(y.b),
    )
}

/// Цвет радуги по доле круга.
fn hue(h: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    Rgb::new((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// Псевдослучайное число 0…1 по номеру.
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x5F35_6495;
    x ^= x >> 16;
    x = x.wrapping_mul(0x45D9_F3B5);
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Как примерно выглядит `cfg` в момент `t` секунд.
pub fn colors(cfg: &Config, t: f32) -> [Rgb; KEYS] {
    let e = cfg.effect;
    let off = Rgb::default();
    if cfg.brightness == 0 {
        return [off; KEYS];
    }
    let bri = 0.25 + 0.75 * f32::from(cfg.brightness) / f32::from(LEVEL_MAX);
    let speed = 0.4 + 0.4 * f32::from(cfg.speed);
    let p = t * speed * 0.5;
    let rects = rects();
    let (width, height) = size();
    let bg = if e.has_background() {
        cfg.background
    } else {
        off
    };
    let rainbow = cfg.rainbow && e.has_rainbow();
    // «нажатие», от которого расходятся реагирующие эффекты
    let beat = p.floor() as u32;
    let age = p.fract();
    let press = (noise(beat) * KEYS as f32) as usize % KEYS;
    let centre = |i: usize| {
        let (x, y, w) = rects[i];
        (x + w / 2.0, y + KEY_H / 2.0)
    };
    let (px, py) = centre(press);

    std::array::from_fn(|i| {
        let (x, y) = centre(i);
        let (u, v) = (x / width, y / height);
        let color = |phase: f32| if rainbow { hue(phase) } else { cfg.color };
        let lit = |k: f32, phase: f32| mix(color(phase), bg, k.clamp(0.0, 1.0));
        let c = match e {
            Effect::Custom => cfg.keys[i],
            Effect::Static => cfg.color,
            Effect::Breathing => lit((p * TAU * 0.5).sin() * 0.5 + 0.5, (p * 0.5).floor() * 0.17),
            Effect::Wave => {
                let pos = match cfg.direction {
                    1 => u + p,
                    2 => v + p,
                    3 => v - p,
                    4 => (u - 0.5).hypot((v - 0.5) * 0.4) - p,
                    5 => (u - 0.5).hypot((v - 0.5) * 0.4) + p,
                    _ => u - p,
                };
                lit((pos * TAU).sin() * 0.5 + 0.5, pos)
            }
            Effect::Neon => color(p * 0.25),
            Effect::Snake => {
                // ряды проходятся поочерёдно в обе стороны
                let row = (y / ROW) as usize;
                let along = if row.is_multiple_of(2) { u } else { 1.0 - u };
                let mut pos = (row as f32 + along) / ROWS.len() as f32;
                if cfg.direction == 7 {
                    pos = 1.0 - pos;
                }
                let d = (p * 0.35 - pos).rem_euclid(1.0);
                lit(1.0 - d * 7.0, pos)
            }
            Effect::Random => {
                let own = p * 0.7 + noise(i as u32) * 3.0;
                let k = (own.fract() * TAU * 0.5).sin();
                let colour = color(noise(i as u32 + 97 * own.floor() as u32));
                let on = noise(i as u32 * 31 + own.floor() as u32) > 0.6;
                mix(colour, bg, if on { k } else { 0.0 })
            }
            Effect::Reactive => lit(if i == press { 1.0 - age } else { 0.0 }, noise(beat)),
            Effect::Ripple => {
                let d = (x - px).hypot(y - py);
                lit(1.0 - (d - age * width).abs() / 30.0, noise(beat))
            }
            Effect::Aurora => {
                let d = (x - px).abs() / width;
                let front = if cfg.direction == 5 { 1.0 - age } else { age };
                lit(1.0 - (d - front).abs() * 8.0, noise(beat) + u)
            }
            Effect::Cross => {
                let on = (x - px).abs() < 20.0 || (y - py).abs() < 2.0;
                lit(if on { 1.0 - age } else { 0.0 }, noise(beat))
            }
            Effect::Equalizer => {
                let column = (u * 14.0) as u32;
                let level = ((p * 3.0 + noise(column) * TAU).sin() * 0.5 + 0.5) * 0.9;
                lit(
                    if 1.0 - v <= level { 1.0 } else { 0.0 },
                    0.33 - level * 0.33,
                )
            }
            Effect::Diagonal => {
                let pos = (u + v) * 0.5;
                let front = 1.0 - ((p * 0.5).fract() * 2.0 - 1.0).abs();
                lit(1.0 - (pos - front).abs() * 6.0, pos * 2.0)
            }
        };
        scaled(c, bri)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_and_custom_show_exact_colors() {
        let mut cfg = Config {
            effect: Effect::Static,
            color: Rgb::new(10, 200, 30),
            rainbow: true, // статика радугу не умеет
            ..Config::default()
        };
        assert!(colors(&cfg, 3.0).iter().all(|&c| c == cfg.color));
        cfg.effect = Effect::Custom;
        cfg.keys[5] = Rgb::new(1, 2, 3);
        assert_eq!(colors(&cfg, 0.0), cfg.keys);
    }

    #[test]
    fn zero_brightness_is_dark() {
        let cfg = Config {
            brightness: 0,
            ..Config::default()
        };
        assert_eq!(colors(&cfg, 1.0), [Rgb::default(); KEYS]);
    }

    #[test]
    fn every_effect_lights_something() {
        for effect in Effect::ALL {
            let mut cfg = Config {
                effect,
                ..Config::default()
            };
            cfg.keys = [Rgb::new(255, 255, 255); KEYS];
            let lit = (0..80).any(|i| {
                colors(&cfg, i as f32 * 0.13)
                    .iter()
                    .any(|&c| c != Rgb::default())
            });
            assert!(lit, "{effect:?}");
        }
    }

    #[test]
    fn keys_do_not_overlap() {
        let r = rects();
        assert_eq!(r.len(), KEYS);
        for pair in r.windows(2) {
            if pair[0].1 == pair[1].1 {
                assert!(pair[0].0 + pair[0].2 < pair[1].0);
            }
        }
    }
}
