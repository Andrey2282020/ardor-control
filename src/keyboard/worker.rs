//! Поток клавиатуры. Отдельный от мыши, чтобы одно устройство не тормозило и
//! не ломало другое. Пишет в клавиатуру только по просьбе пользователя.

use super::config::Config;
use super::device::{self, Keyboard};
use super::protocol::apply_reports;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use syngui::prelude::*;
use syngui::t;

const POLL: Duration = Duration::from_secs(2);
/// Фрагмент строки прошивки, на котором проверялась раскладка.
const KNOWN_FIRMWARE: &str = "K191ZET";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Searching,
    NotFound,
    NoAccess(String),
    /// Подключена; строка прошивки, если клавиатура ответила.
    Ready(Option<String>),
}

impl Link {
    pub fn is_ready(&self) -> bool {
        matches!(self, Link::Ready(_))
    }

    /// Клавиатура не та, на которой проверялась раскладка.
    pub fn is_unverified(&self) -> bool {
        matches!(self, Link::Ready(Some(v)) if !v.contains(KNOWN_FIRMWARE))
    }
}

pub enum Job {
    /// Отправить настройки; `save` — запомнить их как выбор пользователя.
    Apply { cfg: Box<Config>, save: bool },
}

#[derive(Clone, Copy)]
pub struct Sink {
    pub link: RwSignal<Link>,
    pub edit: RwSignal<Config>,
    /// Что отправлено в клавиатуру (или сохранено с прошлого запуска).
    pub applied: RwSignal<Config>,
    pub busy: RwSignal<bool>,
    /// Приложение знает, что отправляло в клавиатуру (сейчас или раньше).
    pub known: RwSignal<bool>,
    /// Итог последней операции: (успех, текст).
    pub notice: RwSignal<Option<(bool, String)>>,
}

impl Sink {
    pub fn new() -> Self {
        let cfg = Config::load();
        Self {
            link: use_signal(Link::Searching),
            edit: use_signal(cfg.clone()),
            applied: use_signal(cfg),
            busy: use_signal(false),
            known: use_signal(Config::exists()),
            notice: use_signal(None),
        }
    }
}

pub fn spawn(sink: Sink, simulate: bool, read_only: bool, rx: Receiver<Job>) {
    std::thread::Builder::new()
        .name("ardor-keyboard".into())
        .spawn(move || run(sink, simulate, read_only, rx))
        .expect("не удалось запустить поток клавиатуры");
}

/// Строка прошивки симулятора.
pub const SIM_FIRMWARE: &str = "SIM,K191ZETRGB,V1.05.03";

fn connect(
    seen: impl FnMut(&[u8]),
) -> std::result::Result<(PathBuf, Keyboard, Option<String>), Link> {
    let path = device::find().ok_or(Link::NotFound)?;
    let denied = || Link::NoAccess(path.display().to_string());
    let mut kb = Keyboard::open(&path).map_err(|_| denied())?;
    let version = kb.version(seen).map_err(|_| Link::NotFound)?;
    Ok((path, kb, version))
}

fn run(sink: Sink, simulate: bool, read_only: bool, rx: Receiver<Job>) {
    let mut dev: Option<(PathBuf, Keyboard)> = None;
    if simulate {
        sink.link.set(Link::Ready(Some(SIM_FIRMWARE.into())));
    }
    loop {
        if !simulate {
            if dev.as_ref().is_some_and(|(p, _)| !p.exists()) {
                dev = None;
            }
            if dev.is_none() {
                match connect(|_| {}) {
                    Ok((path, kb, version)) => {
                        dev = Some((path, kb));
                        sink.link.set(Link::Ready(version));
                    }
                    Err(link) => sink.link.set(link),
                }
            }
        }
        match rx.recv_timeout(POLL) {
            Ok(Job::Apply { cfg, save }) => {
                sink.busy.set(true);
                let result = if read_only {
                    Err(t!("Режим только чтения — запись отключена"))
                } else if simulate {
                    Ok(())
                } else if let Some((_, kb)) = dev.as_mut() {
                    kb.send(&apply_reports(&cfg))
                        .map_err(|e| t!("Запись не удалась: {error}", error = e))
                } else {
                    Err(t!("Клавиатура не подключена"))
                };
                sink.busy.set(false);
                match result {
                    Ok(()) if save => {
                        sink.applied.set((*cfg).clone());
                        sink.known.set(true);
                        // симулятор не должен затирать настоящие настройки
                        let saved = if simulate { Ok(()) } else { cfg.save() };
                        sink.notice.set(Some(match saved {
                            Ok(()) => (true, t!("Подсветка отправлена в клавиатуру")),
                            Err(e) => (false, t!("Настройки не сохранены: {error}", error = e)),
                        }));
                    }
                    Ok(()) => sink.notice.set(Some((
                        true,
                        t!("Проверка: должна гореть только выбранная клавиша"),
                    ))),
                    Err(e) => {
                        sink.notice.set(Some((false, e)));
                        // переподключиться при следующем круге
                        if !read_only {
                            dev = None;
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// `--probe-keyboard`: найти интерфейс и спросить прошивку, ничего не меняя.
pub fn probe() -> i32 {
    let mut replies = Vec::new();
    match connect(|r| replies.push(crate::protocol::packet::to_hex(r))) {
        Ok((path, _, version)) => {
            println!("интерфейс: {}", path.display());
            println!("прошивка:  {}", version.as_deref().unwrap_or("нет ответа"));
            if version.is_none() {
                println!("получено отчётов: {}", replies.len());
                for r in replies.iter().take(8) {
                    println!("  {r}");
                }
            }
            0
        }
        Err(Link::NoAccess(p)) => {
            eprintln!("нет доступа к {p} — установите udev-правило");
            1
        }
        Err(_) => {
            eprintln!(
                "клавиатура {:04x}:{:04x} не найдена",
                device::VID,
                device::PID
            );
            1
        }
    }
}
