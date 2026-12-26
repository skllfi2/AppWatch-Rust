# Quickstart — проверка паритета (`001-parity-csharp`)

**Feature**: `001-parity-csharp` | **Date**: 2026-12-25

## 1. Сборка и базовые проверки

```powershell
# из корня F:\Development\Dev\mydev\AppWatch-Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# release-сборка UI (LTO, ~4–7 мин; перед сборкой остановить запущенный exe)
Get-Process appwatch-ui -ErrorAction SilentlyContinue | Stop-Process -Force
cargo build --release -p appwatch-ui
```

## 2. Headless-сцены UI

```powershell
# сцены из AppSpec (main.rs): default, catalog, winget, settings, about
# + добавляемые по плану: updates, package-tools, history, dialogs, app-details
.\target\release\appwatch-ui.exe --scene default --snap .\out\default.png --scale 1
.\target\release\appwatch-ui.exe --scene settings --snap .\out\settings.png --scale 1
# окно запускается без консоли (#![windows_subsystem = "windows"]), код выхода 0
```

## 3. Сценарии приёмки по US

| US | Действие | Ожидание |
|---|---|---|
| US1 | Запуск с пустым `%AppData%\AppWatch`; изменить настройки; добавить приложение; перезапуск | значения восстановлены; `config.json` в `%AppData%\AppWatch`; с `portable.flag` — в `Data\Config` |
| US1 | Испортить `config.json`; запуск | создан backup, конфиг по умолчанию, приложение работает |
| US2 | `cargo test -p appwatch-infra update_engine` (фикстуры) | 5 стратегий, install/uninstall, health-check откат, история |
| US3 | `cargo test -p appwatch-core sources asset_selector version_detector winget_parser` | все провайдеры и парсеры на фикстурах |
| US4 | headless-снапшоты всех сцен; `cargo test -p appwatch-ui` | все страницы/диалоги рендерятся; фильтры/поиск/сортировка меняют состояние |
| US5 | Переключить язык в Settings (headless/вручную) | все строки меняются EN↔RU без перезапуска; в словарях по 516 ключей |
| US6 | Свернуть окно → трей; запустить второй экземпляр; включить автозапуск; тест тоста/звука | трей-меню, фокус существующего окна, запись в HKCU\Run, тост/звук |
| US7 | `cargo test --workspace`; тег `v*` в CI; `.\scripts\package.ps1` | ≥ 505 кейсов, зелёный CI, zip + MSIX (при наличии SDK) |

## 4. Упаковка

```powershell
.\scripts\package.ps1     # собирает dist/appwatch-ui-windows-x86_64.zip + bundle.json (sha256)
# MSIX: требуется Windows SDK (makeappx) и PFX + signtool — script сообщает о недоступности
```

## 5. Порядок работ (MVP → паритет)

1. Setup + Foundational (AppPaths, config в UI, AppState) → US1.
2. UpdateEngine (5 стратегий) → US2.
3. Источники, AssetSelector, VersionDetector → US3.
4. Все страницы/диалоги UI + фильтры/поиск → US4.
5. Локализация EN/RU → US5.
6. Windows-интеграции + WinVerifyTrust/DPAPI → US6.
7. Тесты ≥ 505, CI-релизы, MSIX, документация → US7.

Подробные задачи — `tasks.md`; контракты — `contracts/`; модель данных — `data-model.md`.
