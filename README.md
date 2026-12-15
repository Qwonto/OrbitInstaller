<div align="center">
  <h1>Orbit Installer</h1>
  <p><strong>17 программ для Windows в одном файле.</strong><br>
  Выберите нужную и откройте её мастер. Остальные останутся внутри установщика.</p>
  <p><a href="https://github.com/Qwonto/OrbitInstaller/releases/download/v1.1.0/OrbitInstaller-1.1.0-Setup.exe"><strong>↓ Скачать EXE для Windows x64</strong></a> · <a href="../../releases">Все выпуски</a> · v1.1.0 · 62,3 МиБ</p>
  <img src="docs/preview.png" width="940" alt="Первая страница каталога Orbit Installer. Выбран Orbit Desk.">
</div>

## Программы

| Приложение | Версия | Для чего |
|:--|:--|:--|
| **Orbit Desk** | 0.4.0 | Запускает задачи через отдельно установленный и авторизованный Codex CLI или Claude Code. |
| **Orbit Pulse** | 0.2.2 | Показывает нагрузку на компьютер, трафик и задержку до публичных точек. |
| **OrbitVPN** | 0.3.8 | Подключается к серверам из вашей подписки. Серверы и подписка в комплект не входят. |
| **Qwan Browser** | 0.2.0 | Экспериментальный браузер с вкладками, историей и выбором поисковика. Не используйте для конфиденциальных аккаунтов. |

Для Pulse и Browser требуется установленная среда Microsoft Edge WebView2 Runtime. В комплект входит загрузчик, но не сама среда. Интернет нужен для сетевых функций приложений, а не для выбора и распаковки мастера.

## 13 консольных утилит Orbit Tools

<img src="docs/tools.png" width="940" alt="Вторая страница: CSV Contract, Photo Sequence, Font Pair Check и Archive Plan">

У каждой утилиты собственный мастер из [Orbit Tools 0.1.0](https://github.com/Qwonto/OrbitTools/releases/tag/v0.1.0). Он не меняет PATH и не добавляет автозапуск. Если выбрать создание ярлыка, он откроет папку, где находятся программа и **START.txt** с примерами команд. В папке программы откройте PowerShell и введите, например, `.\csv-contract.exe --help`. Для удаления завершите утилиту, снова запустите тот же мастер и выберите **Удалить**.

| Утилита | Версия | Назначение |
|:--|:--|:--|
| [**CSV Contract**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/csv-contract) · `csv-contract.exe` | 0.1.0 | Проверка структуры и данных выгрузки CSV. |
| [**Photo Sequence**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/photo-sequence) · `photo-sequence.exe` | 0.1.0 | Пропуски в сериях и пары RAW / JPEG. |
| [**Font Pair Check**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/font-pair-check) · `font-pair-check.exe` | 0.1.0 | Проверка шрифтов для макета. |
| [**Archive Plan**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/archive-plan) · `archive-plan.exe` | 0.1.0 | Имена и конфликты путей до распаковки. |
| [**TZ Overlap**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/tz-overlap) · `tz-overlap.exe` | 0.1.0 | Рабочие часы разных часовых поясов. |
| [**Receipt Split**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/receipt-split) · `receipt-split.exe` | 0.1.0 | Счёт на компанию с точностью до цента. |
| [**Print Grid**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/print-grid) · `print-grid.exe` | 0.1.0 | Печатная разметка SVG в миллиметрах. |
| [**Paste Table**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/paste-table) · `paste-table.exe` | 0.1.0 | Из электронной таблицы в Markdown. |
| [**Subtitle Shift**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/subtitle-shift) · `subtitle-shift.exe` | 0.1.0 | Синхронизация дорожки субтитров SRT. |
| [**Markdown Assets**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/markdown-assets) · `markdown-assets.exe` | 0.1.0 | Проверка ссылок в документах Markdown. |
| [**Chapter Clock**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/chapter-clock) · `chapter-clock.exe` | 0.1.0 | Проверка и разметка глав видео. |
| [**Cut List**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/cut-list) · `cut-list.exe` | 0.1.0 | Раскрой реек с учётом ширины пропила. |
| [**Manifest Diff**](https://github.com/Qwonto/OrbitTools/tree/v0.1.0/apps/manifest-diff) · `manifest-diff.exe` | 0.1.0 | Сравнение двух списков SHA-256. |

## Установка

1. Откройте **OrbitInstaller-1.1.0-Setup.exe** обычным двойным щелчком. Выбор программ не требует прав администратора. Установщик не примет запуск с повышенными правами.
2. Выберите программу и нажмите **Открыть мастер**. Для установки подтвердите действие в отдельном окне выбранного приложения. Остальные программы не установятся.
3. После закрытия мастера можно выбрать другую программу. Статус «Мастер закрыт» не означает, что установка завершилась: результат показывает сам мастер.

Листайте страницы колёсиком, кнопками вверху или клавишами **Page Up / Page Down**. Стрелки выбирают программу, **Tab** перемещает фокус, **Enter** нажимает выбранную кнопку, **Esc** возвращает назад или закрывает каталог. Пока открыт мастер, сначала закройте его окно.

> **OrbitVPN.** Перед обновлением отключите VPN и закройте клиент. Мастер может заменить прежнюю версию. При запуске самого клиента Windows запросит права администратора (UAC).

<details>
  <summary>Экран подтверждения для OrbitVPN</summary>
  <img src="docs/vpn.png" width="940" alt="Предупреждение о замене старой версии OrbitVPN и о запросе прав администратора">
</details>

Сохраните файл установщика. Чтобы удалить Desk, Pulse или Browser, закройте приложение, в том числе в трее, снова откройте его мастер в этом выпуске и выберите **Удалить**. Пользовательские настройки сохранятся. Для замены этих версий сначала удалите старую программу через её мастер. В OrbitVPN действует собственная схема установки.

## Проверка файла

Каталог не подключается к серверам, не ставит себя в автозагрузку и не добавляет службу обновления. Он встраивает версии из [каталога сборки](assets/catalog.tsv). Перед запуском проверяются SHA-256 исходных данных и записанного файла. Мастер открывается в новой папке текущего пользователя, после завершения каталог пытается убрать только свой временный файл и пустую папку. Для нового набора программ нужен новый выпуск.

**Файл не подписан сертификатом издателя.** Скачивайте его только из доверенного источника. Проверка SHA-256 позволяет сравнить файл с выпуском, но не заменяет цифровую подпись. В PowerShell:

~~~powershell
Get-FileHash .\OrbitInstaller-1.1.0-Setup.exe -Algorithm SHA256
~~~

SHA-256 версии 1.1.0:

~~~text
223c73ad27c75f94dc701d4c19565b43a4a7af3d609901b60c3bbf4c8976a0bd
~~~

## Для разработчиков

[Сборка, проверка и добавление приложений](docs/build.md) · [Состав выпуска](qa/release.json) · [Лицензии библиотек и шрифтов каталога](assets/NOTICES.txt)

Интерфейс написан на Rust с egui и Win32. Изображения получены из рендерера самого каталога. Выпуск собран кросс-компиляцией, проверены формат PE, содержимое и логика. Нативный запуск и установка на Windows пока не проверены.
