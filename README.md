# ARDOR Control

Настройка мыши **ARDOR GAMING Impact PRO** и клавиатуры **ARDOR GAMING Blade PRO** в Linux.
Производитель выпускает утилиты только для Windows.

Программа написана на Rust и [syngui](https://github.com/VitaminDB/syngui), работает с
устройствами напрямую через `hidraw`: без модуля ядра, демона и `sudo`.

| DPI | Клавиатура |
|---|---|
| ![DPI](screenshots/dpi.png) | ![Клавиатура](screenshots/keyboard.png) |

| Кнопки | Сенсор |
|---|---|
| ![Кнопки](screenshots/buttons.png) | ![Сенсор](screenshots/sensor.png) |

## Возможности

**Мышь**

- до 6 ступеней DPI (50–26 000, шаг 50) со своим цветом индикатора;
- назначение шести кнопок: клики, назад и вперёд, переключение DPI, отключение;
- частота опроса 125–1000 Гц, высота отрыва 0,7 / 1 / 2 мм, debounce, angle snapping,
  ripple control, Motion Sync, режим сенсора LP/HP, время до сна;
- заряд батареи.

**Клавиатура**

- 13 эффектов подсветки: яркость, скорость, цвета, направление;
- раскраска отдельных клавиш, цвета сохраняются в самой клавиатуре (режим Fn+End);
- проверка соответствия клавиш на схеме.

Переназначение клавиш клавиатуры и макросы не поддерживаются: протокол неизвестен.
Переназначить клавиши и кнопки средствами системы можно через
[input-remapper](https://github.com/sezanzeb/input-remapper).

Интерфейс на русском и английском.

## Устройства

| Устройство | USB ID | Проверено |
|---|---|---|
| Impact PRO, 2.4G-приёмник | `3554:f53c` | сенсор PAW3395 |
| Blade PRO | `0416:b23c` | ANSI TKL, прошивка V1.05.03 |

Мышь по кабелю не поддерживается. Идентификатор `0416:b23c` встречается у разных клавиатур,
поэтому при незнакомой прошивке программа предупреждает об этом.

## Установка

Нужны свежий стабильный Rust и графический стек (Vulkan или OpenGL, Wayland или X11).

```bash
cargo build --release
sudo install -Dm644 packaging/70-ardor-mouse.rules /etc/udev/rules.d/70-ardor-mouse.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
./target/release/ardor_mouse
```

После установки правила переподключите приёмник и клавиатуру.

## Командная строка

```text
ardor_mouse                        окно настройки
ardor_mouse --simulate             демо-режим без устройств
ardor_mouse --read-only            ничего не записывать в устройства
ardor_mouse --probe                прочитать и проверить профиль мыши
ardor_mouse --probe --write-test   то же и пробная запись с откатом
ardor_mouse --probe-keyboard       найти клавиатуру и показать прошивку
ardor_mouse --dump FILE            сохранить образ памяти мыши
ardor_mouse --lang ru|en           язык на один запуск
ARDOR_TRACE=1 ardor_mouse          печатать пакеты обмена
```

## Как это устроено

```text
src/protocol/    пакеты мыши, карта EEPROM, кодек DPI, кнопки
src/transport/   hidraw и симулятор мыши
src/keyboard/    протокол, раскладка и поток клавиатуры
src/ui/          окно и страницы
src/worker.rs    поток обмена с мышью
src/probe.rs     --probe
i18n/            переводы (исходные строки — русские)
packaging/       правило udev и ярлык
```

**Мышь.** Настройки читаются из памяти мыши, записываются только изменённые участки.
Обмен — 17-байтные пакеты с Report ID `0x08`; карта памяти описана в
[`src/protocol/eeprom.rs`](src/protocol/eeprom.rs).

**Клавиатура.** Настройки с неё не читаются, поэтому последние применённые хранятся в
`~/.config/ardor-mouse/keyboard.conf`. Без вашей команды в клавиатуру ничего не пишется.

```bash
cargo test
```

## Благодарности

Проект вырос из [ardor-mouse](https://github.com/VitaminDB/ardor-mouse) (MIT): оттуда
интерфейс, транспорт и основа протокола мышей. Протокол клавиатуры описал
[DanielGibson](https://gist.github.com/DanielGibson/cd92c5faa6b2e0426351dc44193c6182),
положения клавиш сверены с OpenRGB и bootrgb; код под GPL не используется.

## Отказ от ответственности

Неофициальный проект, не связан с ARDOR GAMING. Запись в память устройств выполняется на
ваш страх и риск.

## Лицензия

[MIT](LICENSE)
