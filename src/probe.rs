//! `--probe`: проверка мыши из терминала без окна — для отладки и для
//! проверки новой версии на железе.
//!
//! * чтение профиля, разбор, сверка: участки, собранные из разобранного
//!   профиля, должны совпасть с прочитанными байтами;
//! * `--write-test` — обратимая запись: debounce меняется на 1 мс, профиль
//!   перечитывается, затем возвращается исходное значение, и образ памяти
//!   должен совпасть с исходным байт в байт.

use crate::protocol::eeprom::DeviceConfig;
use crate::protocol::packet::to_hex;
use crate::protocol::{dpi, model};
use crate::transport::hidraw::HidrawTransport;
use crate::transport::sim::SimTransport;
use crate::transport::{Device, Result};

pub fn run(simulate: bool, write_test: bool) -> i32 {
    let dev = if simulate {
        Ok(Device::new(Box::new(SimTransport::new())))
    } else {
        HidrawTransport::open().map(|t| Device::new(Box::new(t)))
    };
    let mut dev = match dev {
        Ok(d) => d,
        Err(e) => {
            eprintln!("ошибка: {e}");
            return 2;
        }
    };
    match probe(&mut dev, write_test) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            eprintln!("ошибка: {e}");
            2
        }
    }
}

fn probe(dev: &mut Device, write_test: bool) -> Result<bool> {
    println!("устройство: {}", dev.name());
    println!(
        "связь с мышью: {}",
        if dev.is_connected()? {
            "есть"
        } else {
            "нет (спит?)"
        }
    );
    let b = dev.battery()?;
    println!(
        "батарея: {}%{}",
        b.percent,
        if b.charging {
            ", заряжается"
        } else {
            ""
        }
    );

    let mem = dev.read_profile()?;
    let (cfg, warn) = DeviceConfig::decode(&mem);
    println!("профиль: {} байт", mem.len());
    for chunk in mem.chunks(16).enumerate() {
        println!("  {:02X}: {}", chunk.0 * 16, to_hex(chunk.1));
    }
    print_config(&cfg);
    let mut ok = true;
    if !warn.is_empty() {
        println!("ПРЕДУПРЕЖДЕНИЯ: {}", warn.join(", "));
        ok = false;
    }
    for r in cfg.regions() {
        let a = r.addr as usize;
        if mem.get(a..a + r.data.len()) != Some(&r.data[..]) {
            println!("НЕ СОВПАЛО: участок «{}» @0x{:02X}", r.name, r.addr);
            ok = false;
        }
    }
    println!(
        "сверка участков: {}",
        if ok {
            "байты воспроизводятся 1:1"
        } else {
            "есть расхождения"
        }
    );

    if write_test && ok {
        ok = reversible_debounce_write(dev, &mem)?;
        if ok {
            ok = reversible_dpi_write(dev, &mem)?;
        }
    }
    Ok(ok)
}

// Сначала проверяется двухбайтовое поле debounce.
// Исходные байты восстанавливаются даже при ошибке записи или чтения.
fn reversible_debounce_write(dev: &mut Device, mem: &[u8]) -> Result<bool> {
    const ADDR: u16 = 0xA9;

    let expected = &mem[ADDR as usize..ADDR as usize + 2];
    let original = dev.read_eeprom(ADDR, 2)?;

    if original.as_slice() != expected {
        eprintln!("Исходный debounce изменился с момента чтения профиля; запись отменена");
        return Ok(false);
    }

    let next = if original[0] < 30 {
        original[0] + 1
    } else {
        original[0] - 1
    };
    let changed_bytes = [next, 0x55u8.wrapping_sub(next)];

    println!(
        "тест debounce: {} -> {} мс; EEPROM 0xA9: {:02X?} -> {:02X?}",
        original[0], next, original, changed_bytes
    );

    let write_result = dev.write_eeprom(ADDR, &changed_bytes);
    let changed_result = if write_result.is_ok() {
        dev.read_eeprom(ADDR, 2)
    } else {
        Ok(Vec::new())
    };

    // Откат выполняется независимо от результата проверочной записи/чтения.
    println!("  восстанавливаем исходные байты...");
    dev.write_eeprom(ADDR, &original)?;
    let restored = dev.read_eeprom(ADDR, 2)?;

    let write_ok = write_result.is_ok();
    let changed = changed_result?;

    let changed_ok = write_ok && changed == changed_bytes;
    let restored_ok = restored == original;

    println!(
        "  проверка новой записи: {}",
        if changed_ok {
            "успешна"
        } else {
            "НЕ УДАЛАСЬ"
        }
    );
    println!(
        "  проверка восстановления: {}",
        if restored_ok {
            "успешна"
        } else {
            "ОШИБКА"
        }
    );

    write_result?;

    Ok(changed_ok && restored_ok)
}

// Проверяется одна запись DPI: первая ступень меняется на шаг сетки и обратно.
fn reversible_dpi_write(dev: &mut Device, mem: &[u8]) -> Result<bool> {
    const ADDR: u16 = 0x0C;

    let start = ADDR as usize;
    let Some(expected) = mem.get(start..start + 4) else {
        eprintln!("В дампе нет полной записи DPI по адресу 0x0C");
        return Ok(false);
    };
    let Some(current) = dpi::decode_level(expected) else {
        eprintln!("Запись DPI по адресу 0x0C повреждена; тест отменён");
        return Ok(false);
    };
    let next = if current + dpi::STEP <= dpi::MAX {
        current + dpi::STEP
    } else {
        current - dpi::STEP
    };
    let changed_record = dpi::encode_level(next);

    let original = dev.read_eeprom(ADDR, 4)?;
    if original.as_slice() != expected {
        eprintln!(
            "EEPROM DPI изменился с момента чтения профиля: {:02X?}. Запись отменена",
            original
        );
        return Ok(false);
    }

    println!(
        "тест DPI: {current} -> {next}; EEPROM 0x0C: {:02X?} -> {:02X?}",
        original, changed_record
    );

    let write_result = dev.write_eeprom(ADDR, &changed_record);
    let changed_result = if write_result.is_ok() {
        dev.read_eeprom(ADDR, 4)
    } else {
        Ok(Vec::new())
    };

    // Откат выполняется даже при ошибке проверочной записи или чтения.
    println!("  восстанавливаем исходную запись DPI...");
    dev.write_eeprom(ADDR, &original)?;
    let restored = dev.read_eeprom(ADDR, 4)?;
    let full_profile = dev.read_profile()?;

    let write_ok = write_result.is_ok();
    let changed = changed_result?;
    let changed_ok = write_ok && changed == changed_record;
    let restored_ok = restored == original;
    let profile_ok = full_profile == mem;

    println!(
        "  проверка новой записи: {}",
        if changed_ok {
            "успешна"
        } else {
            "НЕ УДАЛАСЬ"
        }
    );
    println!(
        "  восстановление записи: {}",
        if restored_ok {
            "успешно"
        } else {
            "ОШИБКА"
        }
    );
    println!(
        "  сверка всего EEPROM: {}",
        if profile_ok {
            "байты совпадают 1:1"
        } else {
            "ЕСТЬ РАСХОЖДЕНИЯ"
        }
    );

    write_result?;

    Ok(changed_ok && restored_ok && profile_ok)
}

fn print_config(c: &DeviceConfig) {
    println!("  частота опроса: {} Гц", c.polling.hz());
    let stages: Vec<String> = c.dpi[..c.dpi_count as usize]
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let star = if i == c.dpi_active as usize { "*" } else { "" };
            format!("{}{star} {}", l.dpi, l.color.to_hex())
        })
        .collect();
    println!("  DPI: {}", stages.join(" | "));
    println!(
        "  LOD: {}, debounce: {} мс, сон: {} с",
        c.lod,
        c.debounce_ms,
        c.sleep_x10s as u32 * 10
    );
    println!("  angle snapping: {}, ripple: {}", c.angle_snap, c.ripple);
    println!("  motion sync: {}", c.motion_sync);
    println!("  режим сенсора: {}", if c.sensor_hp { "HP" } else { "LP" });
    println!("  сенсор: {}", model::SENSOR);
    let buttons: Vec<String> = crate::protocol::buttons::PHYSICAL
        .iter()
        .map(|&(_, slot)| format!("{:?}", c.buttons[slot]))
        .collect();
    println!("  кнопки: {}", buttons.join(", "));
}
