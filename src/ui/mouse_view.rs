//! Картинка мыши: индикатор DPI и номера кнопок поверх схематичного рисунка.
//!
//! Рисунки собственные, не фото производителя. У Impact PRO и кнопка DPI, и
//! индикатор находятся снизу корпуса.

use crate::protocol::color::Rgb;
use std::f32::consts::TAU;
use syngui::core::canvas::CanvasContext;
use syngui::prelude::*;

/// Картинка мыши: исходник, кадр (пиксели исходника) и размер на экране
/// (совпадает с MSS-классом).
#[derive(Clone, Copy)]
pub struct Art {
    key: &'static str,
    png: &'static [u8],
    class: &'static str,
    /// Кадр `x0, y0, x1, y1` в пикселях исходника — без пустых полей.
    crop: [f32; 4],
    w: f32,
    h: f32,
}

impl Art {
    /// Точка исходника → точка на экране.
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        let [x0, y0, x1, y1] = self.crop;
        ((x - x0) / (x1 - x0) * self.w, (y - y0) / (y1 - y0) * self.h)
    }

    /// Масштаб исходник → экран.
    fn scale(&self) -> f32 {
        self.w / (self.crop[2] - self.crop[0])
    }
}

const BOTTOM: &[u8] = include_bytes!("../../assets/skins/impact/bottom.png");
/// Схема кнопок: слева вид сверху, справа вид снизу.
const SCHEME: &[u8] = include_bytes!("../../assets/skins/impact/scheme.png");
const BOTTOM_CROP: [f32; 4] = [72.0, 20.0, 328.0, 424.0];
const SCHEME_CROP: [f32; 4] = [72.0, 20.0, 728.0, 424.0];

/// Где показывается мышь.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Боковая панель.
    Hero,
    /// Превью индикатора DPI.
    Preview,
    /// Схема кнопок с номерами.
    Scheme,
}

pub fn art(place: Place) -> Art {
    let a = |key, png, class, crop, w, h| Art {
        key,
        png,
        class,
        crop,
        w,
        h,
    };
    match place {
        Place::Hero => a("mouse", BOTTOM, "art-hero", BOTTOM_CROP, 114.0, 180.0),
        Place::Preview => a("mouse", BOTTOM, "art-preview", BOTTOM_CROP, 152.0, 240.0),
        Place::Scheme => a(
            "mouse-scheme",
            SCHEME,
            "art-scheme",
            SCHEME_CROP,
            420.0,
            259.0,
        ),
    }
}

/// Светящаяся зона: центр и полуоси в пикселях исходной картинки.
#[derive(Clone, Copy)]
struct Zone {
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
}

/// Индикатор DPI на виде снизу.
const DPI_ZONE: Zone = Zone {
    x: 260.0,
    y: 333.0,
    rx: 22.0,
    ry: 22.0,
};

/// Номера кнопок на схеме (пиксели исходника), порядок —
/// [`crate::protocol::buttons::PHYSICAL`].
const MARKERS: [(f32, f32); 6] = [
    (148.0, 100.0),
    (252.0, 100.0),
    (200.0, 114.0),
    (97.0, 207.0),
    (97.0, 262.0),
    // кнопка DPI — на виде снизу (смещён на 400)
    (600.0, 281.0),
];

/// Что рисуется поверх мыши.
#[derive(Clone, Copy, PartialEq)]
pub enum Scene {
    /// Индикатор ступени DPI: цвет и «вспышка» при смене ступени.
    Dpi(Rgb),
    /// Метки кнопок; `focus` — подсвеченная кнопка (наведение в списке).
    Buttons { focus: Option<usize> },
}

/// Мышь со свечением. `replay` — ключ, при смене которого анимация
/// начинается заново (вспышка при выборе ступени DPI).
pub fn mouse_view(place: Place, scene: Scene, replay: u64) -> impl Widget {
    let a = art(place);
    let [x0, y0, x1, y1] = a.crop;
    Stack::new()
        .child(
            Image::from_bytes(a.key, a.png.to_vec())
                .crop(x0, y0, x1 - x0, y1 - y0)
                .fit(ImageFit::Contain)
                .class(a.class),
        )
        .child(
            Canvas::new(move |cx, t| draw(cx, scene, t, &a))
                .size(a.w, a.h)
                .animated(true)
                .replay(replay),
        )
}

fn draw(cx: &mut CanvasContext, scene: Scene, t: f32, a: &Art) {
    match scene {
        Scene::Dpi(rgb) => {
            // вспышка 0,6 с при смене ступени, потом ровное дыхание
            let flash = (1.0 - t / 0.6).max(0.0);
            let calm = 0.75 + 0.2 * (t * 1.6).sin();
            glow(
                cx,
                DPI_ZONE,
                a,
                rgb,
                (calm + flash * 0.8).min(1.5) * 1.15,
                1.0 + flash * 1.6,
            );
        }
        Scene::Buttons { focus } => {
            let k = a.scale() / 0.727; // кольца рассчитаны на схему шириной 400 px
            for (i, (x, y)) in MARKERS.into_iter().enumerate() {
                let (x, y) = a.map(x, y);
                ring(cx, x, y, k, t + i as f32 * 0.35, focus == Some(i));
            }
        }
    }
}

/// Мягкое свечение: стопка эллипсов с растущей к центру плотностью.
fn glow(cx: &mut CanvasContext, zone: Zone, a: &Art, rgb: Rgb, level: f32, spread: f32) {
    if level <= 0.01 {
        return;
    }
    let (x, y) = a.map(zone.x, zone.y);
    let k = a.scale() * spread;
    let (rx, ry) = (zone.rx * k, zone.ry * k);
    const LAYERS: usize = 7;
    for i in 0..LAYERS {
        let f = 1.0 - i as f32 / LAYERS as f32; // 1 → снаружи
        let a = (0.05 + 0.11 * (1.0 - f)) * level;
        cx.set_color(Color::from_srgb(rgb.r, rgb.g, rgb.b, a.min(1.0)));
        cx.fill_polygon(&ellipse(
            x,
            y,
            rx * (0.35 + 0.65 * f) * 1.5,
            ry * (0.35 + 0.65 * f) * 1.5,
        ));
    }
    // светящееся ядро — почти белое в центре, как пересвеченный светодиод
    let core = |c: u8| (c as f32 + (255.0 - c as f32) * 0.45) as u8;
    cx.set_color(Color::from_srgb(
        core(rgb.r),
        core(rgb.g),
        core(rgb.b),
        (0.55 * level).min(0.9),
    ));
    cx.fill_polygon(&ellipse(x, y, rx * 0.45, ry * 0.45));
}

/// Пульсирующее кольцо вокруг номера кнопки.
fn ring(cx: &mut CanvasContext, x: f32, y: f32, k: f32, t: f32, focus: bool) {
    let p = (t / if focus { 1.1 } else { 2.4 }).fract();
    let r = (13.0 + p * if focus { 22.0 } else { 12.0 }) * k;
    let a = (1.0 - p) * if focus { 0.9 } else { 0.35 };
    cx.set_stroke_width(if focus { 3.0 } else { 2.0 });
    cx.set_color(Color::from_srgb(255, 59, 78, a));
    cx.stroke_circle(x, y, r);
    if focus {
        cx.set_color(Color::from_srgb(255, 59, 78, 0.28));
        cx.fill_circle(x, y, 17.0 * k);
        cx.set_stroke_width(2.5);
        cx.set_color(Color::from_srgb(255, 255, 255, 0.95));
        cx.stroke_circle(x, y, 15.0 * k);
    }
}

fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    const N: usize = 28;
    (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * TAU;
            (x + rx * a.cos(), y + ry * a.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_inside_frame() {
        let a = art(Place::Scheme);
        for (x, y) in MARKERS {
            let (x, y) = a.map(x, y);
            assert!(
                (10.0..a.w - 10.0).contains(&x) && (10.0..a.h - 10.0).contains(&y),
                "{x} {y}"
            );
        }
    }

    #[test]
    fn frames_keep_aspect() {
        for p in [Place::Hero, Place::Preview, Place::Scheme] {
            let a = art(p);
            let [x0, y0, x1, y1] = a.crop;
            let (src, dst) = ((x1 - x0) / (y1 - y0), a.w / a.h);
            assert!((src - dst).abs() < 0.03, "{} {src} vs {dst}", a.class);
        }
    }
}
