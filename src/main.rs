//! ardor_mouse — настройка мыши ARDOR GAMING Impact PRO и подсветки клавиатуры
//! Blade PRO в Linux. Ключи командной строки — в `--help` ([`HELP`]).

mod keyboard;
mod probe;
mod protocol;
mod settings;
mod transport;
mod ui;
mod worker;

use std::time::Duration;
use syngui::prelude::*;
use syngui::text::icon_fonts::material;
use ui::app::{build_root, AppCtx};
use worker::Options;

const STYLES: &str = include_str!("../styles/app.mss");
const ICON: &[u8] = include_bytes!("../assets/icon/ardor-mouse-256.png");

/// Каталоги переводов; исходный язык строк в коде — русский.
pub const CATALOGS: &[&str] = &[
    include_str!("../i18n/ru.lang"),
    include_str!("../i18n/en.lang"),
];

/// Значение после флага `name`, если оно не начинается с `--`.
fn arg_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1)
        .map(String::as_str)
        .filter(|v| !v.starts_with("--"))
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if has_flag(&args, "--help") || has_flag(&args, "-h") {
        print!("{}", HELP);
        return;
    }

    syngui::i18n::set_source_language("ru");
    syngui::i18n::register_catalogs(CATALOGS);
    let prefs = settings::Settings::load();
    let lang = arg_value(&args, "--lang")
        .map(String::from)
        .or(prefs.language.clone())
        .unwrap_or_else(|| syngui::i18n::system_language().to_string());
    syngui::i18n::set_language(lang.as_str());

    let simulate = has_flag(&args, "--simulate") || has_flag(&args, "--screenshot");
    if has_flag(&args, "--probe-keyboard") {
        std::process::exit(keyboard::worker::probe());
    }
    if has_flag(&args, "--probe") {
        std::process::exit(probe::run(simulate, has_flag(&args, "--write-test")));
    }
    let opts = Options {
        simulate,
        read_only: has_flag(&args, "--read-only"),
        dump: arg_value(&args, "--dump").map(Into::into),
    };
    // Сигналы создаются один раз, до run().
    let ctx = AppCtx::new(opts, prefs);
    if let Some(n) = arg_value(&args, "--page").and_then(|v| v.parse().ok()) {
        ctx.page.set(n);
    }

    if let Some(out) = arg_value(&args, "--screenshot") {
        std::process::exit(screenshot(ctx, &args, out));
    }

    App::new()
        .title("ARDOR GAMING")
        .app_id("ardor-mouse")
        .with_window_icon_png(ICON)
        .size(1220, 820)
        .min_size(1040, 700)
        .frameless()
        .transparent(true)
        .background(Color::from_srgb(0, 0, 0, 0.0))
        .with_icon_font(material::FONT_DATA)
        .with_styles_str(STYLES)
        .with_window_state(ctx.window)
        .run(move |_| {
            ctx.start_worker();
            Box::new(build_root(ctx.clone()))
        });
}

/// `--screenshot OUT`: окно с симулятором, нарисованное без экрана.
fn screenshot(ctx: AppCtx, args: &[String], out: &str) -> i32 {
    ctx.preload_simulator();
    ctx.keyboard.link.set(keyboard::worker::Link::Ready(Some(
        keyboard::worker::SIM_FIRMWARE.into(),
    )));
    if has_flag(args, "--demo-keys") {
        let mut cfg = keyboard::config::Config {
            effect: keyboard::config::Effect::Custom,
            ..Default::default()
        };
        for (i, c) in cfg.keys.iter_mut().enumerate() {
            let hue = i as f32 * 360.0 / keyboard::layout::KEYS as f32;
            let v = syngui::widgets::ColorValue::from_hsv(hue, 0.9, 1.0);
            *c = protocol::color::Rgb::new(v.r, v.g, v.b);
        }
        ctx.keyboard.edit.set(cfg.clone());
        ctx.keyboard.applied.set(cfg);
    }
    let (w, h) = arg_value(args, "--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((1220, 820));
    let scale = arg_value(args, "--scale")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let frames = arg_value(args, "--frames")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let interval = arg_value(args, "--interval")
        .and_then(|v| v.parse().ok())
        .unwrap_or(80);
    let opts = syngui::shot::ShotOptions {
        frames,
        interval: Duration::from_millis(interval),
        settle: Duration::from_millis(600),
        ..Default::default()
    };
    let res = syngui::shot::render_png_with(
        move || Box::new(build_root(ctx)),
        STYLES,
        (w, h),
        scale,
        out,
        opts,
    );
    match res {
        Ok((w, h)) => {
            println!("{out}: {w}x{h}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

const HELP: &str = "\
ardor-mouse — configure the ARDOR GAMING Impact PRO mouse
and the Blade PRO keyboard backlight

  --simulate              demo mode with a simulated mouse and keyboard
  --read-only             never write to the devices
  --dump FILE             save the raw mouse profile read first
  --lang TAG              interface language for this run (ru, en)
  --page N                open a section: 0 DPI, 1 buttons, 2 sensor, 3 keyboard
  --probe-keyboard        find the keyboard and print its firmware (no changes)
  --probe [--write-test]  check the mouse from the terminal: read and verify the
                          profile; --write-test also writes and reverts debounce and DPI
  --screenshot OUT.png    render the window off-screen (implies a simulator);
                          --size WxH, --scale S, --frames N, --interval MS, --demo-keys
  ARDOR_TRACE=1           print every packet exchanged with the devices
";

#[cfg(test)]
mod tests {
    #[test]
    fn catalogs_parse() {
        for src in super::CATALOGS {
            let c = syngui::i18n::Catalog::parse(src).expect("каталог разбирается");
            let _ = c;
        }
    }
}
