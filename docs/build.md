# Orbit Installer 1.2.0: сборка и проверка

Исходники содержат каталог и код селектора, но не распространяют исполняемые файлы приложений. Этот выпуск разрешает ровно два исходных установщика:

| Оригинал | SHA-256 |
| --- | --- |
| [OrbitDesk-0.4.0-Setup.exe](https://github.com/Qwonto/OrbitDesk/releases/download/v0.4.0/OrbitDesk-0.4.0-Setup.exe) | `d311b92ae2a66e13da152760cee159ccfb5334b87a8f0648e0ab46e7d1c86773` |
| [OrbitVPN-0.3.8-Setup.exe](https://github.com/Qwonto/OrbitVPN/releases/download/v0.3.8/OrbitVPN-0.3.8-Setup.exe) | `72340aaccc8548db52723f32de1e7121ef72b6f530d5ea2aa1f8d8e0336bb99a` |

Размеры и SHA-256 можно проверить в списках файлов [Desk](https://github.com/Qwonto/OrbitDesk/releases/expanded_assets/v0.4.0) и [VPN](https://github.com/Qwonto/OrbitVPN/releases/expanded_assets/v0.3.8). Поместите оба файла в `payloads/` с исходными именами. Изменённые и дополнительные строки в каталоге этот выпуск не соберёт.

## Проверка готового EXE

Только Python 3.9+: команды читают EXE как данные, не запускают его. Проверяются SHA-256 всего выпуска, PE32+ x64 / Windows GUI, ASLR, DEP, манифест asInvoker, имя в ресурсах, лицензии и ровно одна копия каждого вложения.

```sh
python3 -B qa/check.py OrbitInstaller-1.2.0-Setup.exe
python3 -B qa/check.py OrbitInstaller-1.2.0-Setup.exe --restore payloads
```

Вторая команда извлечёт два проверенных оригинала в **новый** каталог; существующую папку не изменит. Проверка не требует знать или использовать пользовательские данные.

## Сборка

Rust 2024, Cargo, целевая платформа `x86_64-pc-windows-gnu`, MinGW-w64 с GCC и windres. Выпуск собран на Rust 1.100.1 и GCC 12 (posix) на Linux. Если зависимости находятся в локальном кеше, можно также указать `--offline`.

```sh
ORBIT_PREVIEW=1 cargo test --locked
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
export CC_x86_64_pc_windows_gnu="$CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-arg=-Wl,--no-insert-timestamp"
cargo build --locked --release --target x86_64-pc-windows-gnu
python3 -B qa/check.py target/x86_64-pc-windows-gnu/release/orbit-installer.exe --built
```

PNG предпросмотра появятся в `qa/`. Скрипт `qa/package.py` формирует исходный ZIP по явному белому списку после сверки готового Setup с манифестом и README. Исполняемые файлы, инструменты сборки, логи и кеши не входят в архив. Другой компилятор или путь сборки могут изменить SHA-256 внешнего EXE. Режим `--built` проверяет новую сборку по точным файлам в `payloads/`, а не по хешу оригинального EXE.

## Границы проверки

Нативный прогон Windows не заменяется кросс-компиляцией. До заявления о прохождении Windows-проверки нужны запуск обычным пользователем, проверка отказа при повышенных правах, DPI, клавиатуры и UAC, а также реальная установка/удаление в изолированной среде. Каталог показывает завершение дочернего процесса, а не факт установки. При аварийном завершении или блокировке извлечённого файла может остаться временная папка в LocalAppData.
