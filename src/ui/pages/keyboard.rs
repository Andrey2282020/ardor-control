//! Страница клавиатуры: эффект, параметры и раскраска клавиш.

use crate::keyboard::config::{direction_label, Config, Effect, LEVEL_MAX};
use crate::keyboard::layout::{keys, Key, KEYS, ROWS};
use crate::keyboard::worker::Link;
use crate::protocol::color::Rgb;
use crate::ui::app::AppCtx;
use crate::ui::keyboard_view::{self, QUARTER};
use crate::ui::widgets::{
    card, labeled, page_header, reactive, reactive_box, setting_row, swatch_dot,
};
use syngui::i18n::t;
use syngui::prelude::*;
use syngui::t;
use syngui::widgets::*;
use syngui::CursorIcon;

const PALETTE: [Rgb; 10] = [
    Rgb::new(255, 0, 0),
    Rgb::new(255, 96, 0),
    Rgb::new(255, 220, 0),
    Rgb::new(0, 255, 64),
    Rgb::new(0, 220, 255),
    Rgb::new(0, 64, 255),
    Rgb::new(160, 0, 255),
    Rgb::new(255, 0, 255),
    Rgb::new(255, 255, 255),
    Rgb::new(0, 0, 0),
];

pub fn view(ctx: AppCtx) -> impl Widget {
    let c_status = ctx.clone();
    Column::new()
        .gap(18.0)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .child(page_header(
            &t!("Клавиатура"),
            &t!(
                "Blade PRO: эффекты и цвет каждой клавиши. Изменения уходят по кнопке «Применить»."
            ),
        ))
        .child(reactive_box(move || status(c_status.keyboard.link.get())))
        .child(card(&t!("Эффект"), "", effects(ctx.clone())))
        .child(card(
            &t!("Клавиши"),
            &t!("Эффект «По клавишам»: «Применить» записывает раскраску в память клавиатуры (Fn + End)."),
            board(ctx.clone()),
        ))
        .child(card(&t!("Параметры эффекта"), "", params(ctx.clone())))
        .child(card(&t!("Дополнительно"), "", extra(ctx)))
        .child(card(
            &t!("Прямо с клавиатуры"),
            &t!("Приложение не видит изменений, сделанных через Fn."),
            shortcuts(),
        ))
        .class("page")
}

fn status(link: Link) -> Box<dyn Widget> {
    let unverified = link.is_unverified();
    let (class, text) = match link {
        Link::Searching => ("muted", t!("Поиск клавиатуры…")),
        Link::NotFound => (
            "error-text",
            t!("Клавиатура не найдена. Подключите её кабелем."),
        ),
        Link::NoAccess(path) => (
            "error-text",
            t!("Нет доступа к {path}: установите udev-правило из packaging/ и переподключите клавиатуру.", path = path),
        ),
        Link::Ready(v) if unverified => (
            "error-text",
            t!(
                "Прошивка {v} не проверялась: раскладка может не совпасть.",
                v = v.unwrap_or_else(|| "?".into())
            ),
        ),
        Link::Ready(Some(v)) => ("muted", t!("Подключена, прошивка {v}", v = v)),
        Link::Ready(None) => (
            "muted",
            t!("Подключена. Прошивка не ответила, модель не проверена."),
        ),
    };
    Box::new(Text::new(text).class(class))
}

/// Плитки эффектов по пять в ряд.
fn effects(ctx: AppCtx) -> impl Widget {
    reactive(move || {
        let cur = ctx.keyboard.edit.get().effect;
        let mut grid = Grid::new(5).gap(8.0);
        for e in Effect::ALL {
            let c = ctx.clone();
            grid = grid.child(chip(e.label(), e == cur, move || {
                c.edit_keyboard(|k| k.effect = e)
            }));
        }
        grid
    })
}

fn chip(label: String, on: bool, click: impl FnMut() + Send + 'static) -> impl Widget {
    GestureDetector::new()
        .on_click(click)
        .cursor(CursorIcon::Pointer)
        .child(
            DecoratedBox::new()
                .child(Center::new().child(Text::new(label).class("mode-label")))
                .class(if on { "kb-chip kb-chip-on" } else { "kb-chip" }),
        )
}

/// Клавиша: прозрачная, цвет рисует холст под ней.
fn keycap(ctx: &AppCtx, key: &'static Key, index: usize) -> impl Widget {
    let c = ctx.clone();
    let face = DecoratedBox::new()
        .child(Center::new().child(Text::new(key.label).class("kb-label")))
        .class("kb-key")
        .style("width", f32::from(key.width * QUARTER) - 3.0);
    GestureDetector::new()
        .on_click(move || c.click_key(index))
        .cursor(CursorIcon::Pointer)
        .child(face)
}

fn keycaps(ctx: &AppCtx) -> impl Widget {
    let mut column = Column::new().gap(3.0);
    let mut index = 0;
    for row in ROWS {
        let mut line = Row::new().gap(3.0);
        for key in row {
            if key.gap > 0 {
                line = line.child(
                    DecoratedBox::new()
                        .class("kb-gap")
                        .style("width", f32::from(key.gap * QUARTER) - 3.0),
                );
            }
            line = line.child(keycap(ctx, key, index));
            index += 1;
        }
        column = column.child(line);
    }
    debug_assert_eq!(index, KEYS);
    column
}

/// Что показывает схема клавиш.
fn caption(ctx: &AppCtx, cfg: &Config) -> String {
    if ctx.key_test.get() {
        t!("Проверка клавиш: щёлкайте по клавишам.")
    } else if *cfg != ctx.keyboard.applied.get() {
        t!("Предпросмотр: ещё не применено.")
    } else if ctx.keyboard.known.get() {
        t!("Последнее, что отправило приложение. Изменения через Fn отсюда не видны, анимация примерная.")
    } else {
        t!("Приложение ещё ничего не отправляло: что горит на клавиатуре сейчас, неизвестно.")
    }
}

fn board(ctx: AppCtx) -> impl Widget {
    reactive(move || {
        let cfg = ctx.keyboard.edit.get();
        let text = caption(&ctx, &cfg);
        let glow: Box<dyn Widget> = if ctx.key_test.get() {
            Box::new(keyboard_view::glow(|_| [Rgb::default(); KEYS], false))
        } else {
            let moving = !matches!(cfg.effect, Effect::Static | Effect::Custom);
            let cfg = cfg.clone();
            Box::new(keyboard_view::glow(
                move |t| keyboard_view::colors(&cfg, t),
                moving,
            ))
        };
        Column::new()
            .gap(12.0)
            .child(Stack::new().children(vec![glow]).child(keycaps(&ctx)))
            .child(Text::new(text).class("row-desc"))
    })
}

/// Палитра и выбор произвольного цвета.
fn color_row(label: &str, current: Rgb, ctx: &AppCtx, set: fn(&AppCtx, Rgb)) -> impl Widget {
    let mut row = Row::new()
        .gap(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Center);
    for p in PALETTE {
        let c = ctx.clone();
        row = row.child(
            GestureDetector::new()
                .on_click(move || set(&c, p))
                .cursor(CursorIcon::Pointer)
                .child(swatch_dot(
                    p.r,
                    p.g,
                    p.b,
                    if p == current {
                        "color-swatch color-swatch-on"
                    } else {
                        "color-swatch"
                    },
                )),
        );
    }
    let c = ctx.clone();
    row = row.child(
        ColorPicker::new()
            .color(ColorValue::new(current.r, current.g, current.b))
            .width(150.0)
            .on_change(move |v| set(&c, Rgb::new(v.r, v.g, v.b))),
    );
    Column::new()
        .gap(10.0)
        .child(labeled(label, current.to_hex()))
        .child(row)
}

/// Группы клавиш для быстрой заливки (подписи на клавишах).
const GROUPS: [(&str, &[&str]); 4] = [
    ("WASD", &["W", "A", "S", "D"]),
    ("← ↑ → ↓", &["←", "↑", "→", "↓"]),
    (
        "F1–F12",
        &[
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ],
    ),
    ("0–9", &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]),
];

fn fill(ctx: &AppCtx, labels: Option<&'static [&'static str]>) {
    let color = ctx.brush.get_untracked();
    ctx.edit_keyboard(|cfg| {
        for (slot, key) in cfg.keys.iter_mut().zip(keys()) {
            if labels.is_none_or(|l| l.contains(&key.label)) {
                *slot = color;
            }
        }
    });
}

fn params(ctx: AppCtx) -> impl Widget {
    reactive_box(move || {
        let cfg = ctx.keyboard.edit.get();
        let e = cfg.effect;
        let mut col = Column::new()
            .gap(18.0)
            .cross_axis_alignment(CrossAxisAlignment::Stretch);

        if e == Effect::Custom {
            col = col.child(color_row(
                &t!("Кисть — щёлкайте по клавишам"),
                ctx.brush.get(),
                &ctx,
                |c, v| c.brush.set(v),
            ));
            let mut tools = Row::new().gap(8.0);
            let c = ctx.clone();
            tools = tools.child(chip(t!("Залить всё"), false, move || {
                fill(&c, None)
            }));
            for (name, labels) in GROUPS {
                let c = ctx.clone();
                tools = tools.child(chip(name.into(), false, move || fill(&c, Some(labels))));
            }
            col = col.child(tools);
        } else {
            col = col.child(color_row(&t!("Цвет"), cfg.color, &ctx, |c, v| {
                c.edit_keyboard(|k| k.color = v)
            }));
        }
        if e.has_background() {
            col = col.child(color_row(
                &t!("Второй цвет"),
                cfg.background,
                &ctx,
                |c, v| c.edit_keyboard(|k| k.background = v),
            ));
        }
        if e.has_rainbow() {
            let c = ctx.clone();
            col = col.child(setting_row(
                &t!("Все цвета радуги"),
                &t!("Радуга вместо выбранных цветов."),
                Box::new(
                    Toggle::new()
                        .on(cfg.rainbow)
                        .on_change(move |v| c.edit_keyboard(|k| k.rainbow = v)),
                ),
            ));
        }
        if !e.directions().is_empty() {
            let mut row = Row::new().gap(8.0);
            for &d in e.directions() {
                let c = ctx.clone();
                let on = cfg.direction == d
                    || (!e.directions().contains(&cfg.direction) && d == e.directions()[0]);
                row = row.child(chip(t(direction_label(d)).to_string(), on, move || {
                    c.edit_keyboard(|k| k.direction = d)
                }));
            }
            col = col.child(row);
        }
        if e.has_speed() {
            let c = ctx.clone();
            col = col.child(level(&t!("Скорость"), cfg.speed, move |v| {
                c.edit_keyboard(|k| k.speed = v)
            }));
        }
        let c = ctx.clone();
        col = col.child(level(&t!("Яркость"), cfg.brightness, move |v| {
            c.edit_keyboard(|k| k.brightness = v)
        }));
        Box::new(col)
    })
}

fn level(label: &str, value: u8, mut set: impl FnMut(u8) + Send + 'static) -> impl Widget {
    Column::new()
        .gap(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .child(labeled(label, format!("{value} / {LEVEL_MAX}")))
        .child(
            Slider::new()
                .value(f32::from(value))
                .range(0.0, f32::from(LEVEL_MAX))
                .step(1.0)
                .on_change(move |v| set(v.round() as u8))
                .class("wide-slider"),
        )
}

fn extra(ctx: AppCtx) -> impl Widget {
    reactive(move || {
        let on = ctx.key_test.get();
        let c = ctx.clone();
        setting_row(
            &t!("Проверка клавиш"),
            &t!("Щелчок по клавише на экране зажигает только её на клавиатуре. Выключение возвращает последнюю применённую подсветку."),
            Box::new(Toggle::new().on(on).on_change(move |v| c.set_key_test(v))),
        )
    })
}

/// Памятка по сочетаниям из инструкции к клавиатуре.
fn shortcuts() -> impl Widget {
    let rows: [(&str, String); 8] = [
        ("Fn + ← →", t!("Скорость эффекта")),
        ("Fn + ↓ ↑", t!("Яркость")),
        ("Fn + Ins / Del", t!("Интерактивные и RGB-режимы")),
        ("Fn + Home / PgUp", t!("Пульсирующие и статичные режимы")),
        ("Fn + End", t!("Свой режим из памяти клавиатуры")),
        (
            "Fn + Backspace",
            t!("Начать и сохранить редактирование своего режима"),
        ),
        ("Fn + PrSc / ScLk / Paus", t!("RGB, основной и второй цвет")),
        (
            "Fn + Esc (5 с)",
            t!("Сброс к заводским, свой режим удаляется"),
        ),
    ];
    let mut col = Column::new().gap(8.0);
    for (keys, what) in rows {
        col = col.child(
            Row::new()
                .gap(16.0)
                .child(
                    DecoratedBox::new()
                        .child(Text::new(keys).class("field-label"))
                        .class("kb-combo"),
                )
                .child(Text::new(what).class("row-desc")),
        );
    }
    col
}
