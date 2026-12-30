#!/usr/bin/env bash
# Установка ARDOR Control для текущего пользователя. Удаление: ./install.sh --uninstall
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if [[ $EUID -eq 0 ]]; then
    echo "Запускайте без sudo: пароль скрипт спросит сам." >&2
    exit 1
fi

data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/ardor-mouse"
desktop="$data/applications/ardor-mouse.desktop"
rules=/etc/udev/rules.d/70-ardor-mouse.rules
sizes=(16 32 48 64 128 256 512)

refresh_menu() {
    command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
}

if [[ ${1:-} == --uninstall ]]; then
    rm -f "$bin" "$desktop" "$data/icons/hicolor/scalable/apps/ardor-mouse.svg"
    for s in "${sizes[@]}"; do
        rm -f "$data/icons/hicolor/${s}x$s/apps/ardor-mouse.png"
    done
    sudo rm -f "$rules"
    refresh_menu
    echo "Удалено. Настройки остались в ~/.config/ardor-mouse"
    exit 0
fi

cargo build --release --locked

install -Dm755 target/release/ardor_mouse "$bin"
for s in "${sizes[@]}"; do
    install -Dm644 "assets/icon/ardor-mouse-$s.png" "$data/icons/hicolor/${s}x$s/apps/ardor-mouse.png"
done
install -Dm644 assets/icon/ardor-mouse.svg "$data/icons/hicolor/scalable/apps/ardor-mouse.svg"
# полный путь: ~/.local/bin не всегда есть в PATH у меню приложений
mkdir -p "$(dirname "$desktop")"
sed "s|^Exec=.*|Exec=\"$bin\"|" packaging/ardor-mouse.desktop >"$desktop"

sudo install -Dm644 packaging/70-ardor-mouse.rules "$rules"
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
refresh_menu

echo "Готово: ARDOR Control есть в меню приложений."
echo "Переподключите приёмник мыши и клавиатуру."
