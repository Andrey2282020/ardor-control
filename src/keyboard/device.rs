//! Поиск управляющего интерфейса клавиатуры и обмен через `/dev/hidrawN`.

use super::protocol::{parse_version, version_request, Report, REPORT_LEN};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x0416;
pub const PID: u16 = 0xB23C;
const USAGE_PAGE: u32 = 0xFF1B;
const USAGE: u32 = 0x91;
/// Пауза между отчётами.
const GAP: Duration = Duration::from_millis(10);

/// Есть ли в дескрипторе коллекция с нужными Usage Page и Usage.
fn is_control_interface(desc: &[u8]) -> bool {
    let (mut i, mut page, mut usage) = (0, 0u32, None);
    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            i += 3 + usize::from(*desc.get(i + 1).unwrap_or(&0));
            continue;
        }
        let size = match prefix & 3 {
            3 => 4,
            n => usize::from(n),
        };
        let value = desc
            .get(i + 1..i + 1 + size)
            .unwrap_or_default()
            .iter()
            .rev()
            .fold(0u32, |a, &b| a << 8 | u32::from(b));
        match prefix & 0xFC {
            0x04 => page = value,
            0x08 => usage = usage.or(Some(value)),
            0xA0 => {
                if page == USAGE_PAGE && usage == Some(USAGE) {
                    return true;
                }
                usage = None;
            }
            0x80 | 0x90 | 0xB0 | 0xC0 => usage = None,
            _ => {}
        }
        i += 1 + size;
    }
    false
}

/// Путь `/dev/hidrawN` интерфейса подсветки.
pub fn find() -> Option<PathBuf> {
    let id = format!("HID_ID=0003:0000{VID:04X}:0000{PID:04X}");
    std::fs::read_dir("/sys/class/hidraw")
        .ok()?
        .flatten()
        .find(|e| {
            let dev = e.path().join("device");
            std::fs::read_to_string(dev.join("uevent")).is_ok_and(|u| u.lines().any(|l| l == id))
                && std::fs::read(dev.join("report_descriptor"))
                    .is_ok_and(|d| is_control_interface(&d))
        })
        .map(|e| PathBuf::from("/dev").join(e.file_name()))
}

pub struct Keyboard {
    file: File,
}

impl Keyboard {
    pub fn open(path: &PathBuf) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)?;
        Ok(Self { file })
    }

    fn read(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        let mut pfd = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(1000) as libc::c_int;
        // SAFETY: один корректный pollfd, дескриптор жив, пока жив self.file.
        if unsafe { libc::poll(&mut pfd, 1, ms) } <= 0 {
            return Ok(None);
        }
        if pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
            return Err(io::Error::from_raw_os_error(libc::ENODEV));
        }
        let mut buf = [0u8; REPORT_LEN];
        match self.file.read(&mut buf) {
            Ok(n) => Ok(Some(buf[..n].to_vec())),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write(&mut self, report: &Report) -> io::Result<()> {
        if std::env::var_os("ARDOR_TRACE").is_some() {
            eprintln!("kb -> {}", crate::protocol::packet::to_hex(report));
        }
        // Отчёт уходит одним вызовом write(): делить его нельзя.
        match self.file.write(report)? {
            REPORT_LEN => Ok(()),
            n => Err(io::Error::new(
                io::ErrorKind::WriteZero,
                format!("{n}/{REPORT_LEN}"),
            )),
        }
    }

    /// Строка прошивки; команда ничего не меняет. `seen` получает каждый
    /// пришедший отчёт — для диагностики, если ответ не разобран.
    pub fn version(&mut self, mut seen: impl FnMut(&[u8])) -> io::Result<Option<String>> {
        for _ in 0..3 {
            self.write(&version_request())?;
            let deadline = Instant::now() + Duration::from_millis(700);
            while Instant::now() < deadline {
                let Some(raw) = self.read(Duration::from_millis(150))? else {
                    continue;
                };
                seen(&raw);
                if let Some(v) = parse_version(&raw) {
                    return Ok(Some(v));
                }
            }
        }
        Ok(None)
    }

    pub fn send(&mut self, reports: &[Report]) -> io::Result<()> {
        for r in reports {
            self.write(r)?;
            std::thread::sleep(GAP);
            // ответы не нужны, но очередь не должна копиться
            while self.read(Duration::ZERO)?.is_some() {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_usage_page_and_usage() {
        let ours = [0x06, 0x1B, 0xFF, 0x09, 0x91, 0xA1, 0x01, 0x85, 0x01, 0xC0];
        assert!(is_control_interface(&ours));
        let boot = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        assert!(!is_control_interface(&boot));
        // usage 0x91 на чужой странице
        let other = [0x06, 0x00, 0xFF, 0x09, 0x91, 0xA1, 0x01, 0xC0];
        assert!(!is_control_interface(&other));
    }
}
