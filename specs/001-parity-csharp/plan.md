# Implementation Plan: Паритет с оригинальным C# AppWatch (Rust + Rune)

**Branch**: `001-parity-csharp` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

**Note**: План составлен по spec-kit (шаблоны `.specify/templates/`, конституция `.specify/memory/constitution.md`). Основание — аудит `docs/DIFF_VS_CSHARP.md` и исходники `skllfi2/AppWatch@master`.

## Summary

Довести порт AppWatch (Rust 2024 + Rune) с текущих ~25–30% до реального паритета с C#/WinUI 3 оригиналом. Технический подход:

1. **Связать UI с ядром**: `appwatch-ui` получает зависимости от `appwatch-infra` и `appwatch-platform`; `AppState` строится из `JsonConfigStore`/`AppPaths`, все действия идут через сервисы, а не через демо-данные.
2. **Достроить `appwatch-core` и `appwatch-infra` до состава оригинала**: `AppPaths`, источники обновлений (7 провайдеров), `AssetSelector`, `VersionDetector`, `WingetOutputParser`, `UpdateJournalStore`/`UpdateHistoryStore`, полный `UpdateEngine` (5 стратегий + install/uninstall + health check/rollback).
3. **Расширить Rune UI**: 7 навигационных разделов + Catalog, все 8 диалогов, поиск/фильтры/сортировка, карточки/compact, прогресс; локализация из `en.json`/`ru.json` (516+516 ключей).
4. **Подключить Windows-интеграции**: трей, тосты, звуки, автозапуск, single instance, иконки, темы, ярлыки, WinVerifyTrust/DPAPI напрямую (без PowerShell).
5. **Закрыть качество и поставку**: тесты ≥ 505 кейсов, headless-сцены, CI-релизы, zip + MSIX при наличии SDK, документация.

## Technical Context

**Language/Version**: Rust 2024 edition (workspace crates); PowerShell 7 для скриптов; JS (CommonJS) для временных Lane A плагинов Rune.

**Primary Dependencies**: `rune` (рев `591bc516d500b169855c176a50eab40f38c11dec`, фичи: `animated`, `cpu-boot`, `desktop-shell`, `devtools`, `json`, `layer-effects`, `media`, `partial-damage`, `retained-paint`, `text-edit`, `text-full`, `uber-shaders`, `virtual-list`, `tooling`, `png`, `accessibility`, `tt-hinting`, `autohint`, `svg`, `svg-raster`, `ico`), `tokio`, `reqwest`, `serde`/`serde_json`, `chrono`, `thiserror`, `windows` (Win32: ToolHelp32, Shell_NotifyIconW, Registry, WinVerifyTrust, Crypt32 DPAPI, ShellExecuteW); опционально `zip`/`flate2` для распаковки. Новые зависимости — только при отсутствии аналога в уже подключённых крейтах.

**Storage**: JSON-файлы. `AppConfig` — `%AppData%\AppWatch\config.json` (или `<portable>\Data\Config\config.json`); данные — `%LocalAppData%\AppWatchData\{Apps,Versions,logs}` (или `<portable>\Data\...`). Журнал/история и pending — в `DataRoot`. Каталог — встроенный `catalog.json` + пользовательские источники с кэшем. Без SQLite.

**Testing**: `cargo test --workspace` (unit + integration в `tests/` workspace), `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`; фикстуры ответов GitHub/GitLab/GitVerse/Feed/WinGet/scoop/choco в `tests/fixtures/`; Rune headless `--scene <name> --snap <png> --scale 1` для UI-сцен; опционально `rune` tree-инспекция.

**Target Platform**: Windows 10/11 x64 (основная), Windows 11 для UI-проверок; кроссплатформенность ядра сохраняется (platform-крейт — `#[cfg(windows)]`).

**Project Type**: desktop-app (workspace: 4 Rust-крейта + UI-плагины + скрипты упаковки).

**Performance Goals**: проверка 50 приложений — параллельно с ограничением конкурентности и ETag-кэшем; cold start UI < 2 с; headless-снапшот сцены < 5 с; отклик UI на действие — немедленный (операции в async).

**Constraints**: Rune `build --release` ~4–7 мин (LTO) — пересобирать UI только после изменений в UI; `#![windows_subsystem = "windows"]`; headless `--snap`/`--tree` работают только с полным `rune::App` + `tooling`/`png`; убивать запущенный `appwatch-ui.exe` перед линковкой; MSIX/подпись зависят от SDK/PFX.

**Scale/Scope**: ~35 модулей оригинала в Core, ~10 в Infra, ~12 platform-сервисов, 7 страниц + 8 диалогов + Catalog, 516 ключей × 2 языка, ~505 тестовых кейсов.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Принцип конституции | Как соблюдается в плане |
|---|---|
| 1. Security by Default | `auto_apply_consent=false` по умолчанию, SHA-256 перед распаковкой, Authenticode через WinVerifyTrust до запуска, DPAPI для PAT, карантин/blacklist/preflight, certificate pinning (`FR-008`, `FR-014`, `FR-039`). |
| 2. Rust-First | Все новые модули — Rust; C#-шим Velopack не обязателен (`self_update` на Rust, `FR-016`). |
| 3. Rune UI | Все страницы/диалоги — Rune `El`; JS Lane A плагины только как временный мост и удаляются при появлении нативных элементов. |
| 4. Testability | Domain-логика без I/O; фикстуры для сетевых источников; headless-снапшоты; портирование тестов оригинала (`FR-041`). |
| 5. Windows-First | Platform-крейт через `windows`/Win32; core остаётся переносимым. |
| 6. No Speculative Generality | Только модули и функции, присутствующие в оригинале / требуемые spec; без новых абстракций «на будущее». |
| 7. Convergence-Driven | Каждая задача завершается gate: fmt, clippy `-D warnings`, тесты, headless UI; без `unwrap`/`expect` в error-path. |
| 8. Documentation-First | Публичные API документированы; `docs/DIFF_VS_CSHARP.md` обновляется после каждой US. |
| 9. UI Layering | Диалоги/настройки — нативные Rune-элементы (приоритет) или временные Lane A плагины; тяжёлые движки (indexing, OS) — только Rust (Lane B). |
| Out of Scope | Мобильные ОС, Android NDK/Java/Kotlin/PHP/Swift — не входят. |

**Результат**: PASS (нарушений нет; отступления не требуются).

## Project Structure

### Documentation (this feature)

```text
specs/001-parity-csharp/
├── spec.md              # Спецификация (US1–US7, FR-001…FR-044, SC-001…SC-008)
├── plan.md              # Этот файл
├── research.md          # Phase 0: результаты аудита и технические решения
├── data-model.md        # Phase 1: сущности, поля, пути, схема хранения
├── quickstart.md        # Phase 1: сценарии проверки и команды
├── contracts/           # Phase 1: контракты
│   ├── host-commands.md # Команды UI ↔ сервисы (аналог 59 RelayCommand)
│   └── config-schema.md # Совместимость config.json и путей с оригиналом
├── checklists/
│   └── requirements.md  # Чеклист качества спецификации
└── tasks.md             # Phase 2: задачи по US (создаётся /speckit.tasks)
```

### Source Code (repository root)

```text
rust/
├── appwatch-core/src/
│   ├── models.rs                 # TrackedApp, AppConfig, ReleaseInfo, ...
│   ├── app_paths.rs              # НОВОЕ: AppPaths, portable.flag, legacy-миграция
│   ├── decision_engine.rs
│   ├── policy.rs, gate.rs, trust_policy.rs
│   ├── version_parser.rs
│   ├── version_detector.rs       # НОВОЕ: VersionDetector, SystemVersionResolver
│   ├── checksum_parser.rs, markdown_cleaner.rs, asset_content.rs
│   ├── asset_selector.rs         # НОВОЕ: AssetSelector, AssetArchitectureMatcher, PlatformAssetFilter
│   ├── update_sources.rs         # НОВОЕ: UpdateSourceRegistry, трейты провайдеров, FeedWebReleaseClient, GitLab/GitVerse/GitHubStars
│   ├── winget_parser.rs          # НОВОЕ: WingetOutputParser, WingetUpgradeFilter, PackageToolScanner
│   ├── catalog_logic.rs          # НОВОЕ: CatalogMerger, CatalogSearch, StarsImportHeuristics
│   ├── scheduling.rs             # НОВОЕ: CheckSchedule, BackgroundCheckOrder, PendingUpdate, UpdateStage
│   ├── preflight.rs              # НОВОЕ: Preflight, UpdateHealthCheck, UpdateErrorHints, RepositoryBlacklistFilter
│   ├── profile_manager.rs
│   └── pluggable.rs              # НОВОЕ: ShimService, PathMacroResolver, SystemAdoptionScanner, ArchitectureDetector
├── appwatch-infra/src/
│   ├── github_client.rs
│   ├── sources/                  # НОВОЕ: github.rs, gitlab.rs, gitverse.rs, feed.rs, winget.rs, package_tool.rs, external.rs
│   ├── update_engine.rs          # РАСШИРЕНИЕ: 5 стратегий, install/uninstall, process-aware, journal
│   ├── update_history_store.rs   # НОВОЕ
│   ├── update_journal_store.rs   # НОВОЕ
│   ├── file_store.rs, version_store.rs, winget.rs, package_tools.rs # package_tools.rs — НОВОЕ
│   ├── installed_apps.rs         # НОВОЕ: InstalledAppScanner (ARP + WinGet)
│   ├── config_store.rs, catalog.rs, background_monitor.rs, self_update.rs
│   └── native_bridge.rs          # НОВОЕ: PE-анализ, Restart Manager, appwatch-native
├── appwatch-platform/src/
│   ├── autostart.rs, elevation.rs, launcher.rs, process.rs
│   ├── trust.rs                  # WinVerifyTrust напрямую, DPAPI напрямую
│   ├── tray.rs, notifications.rs, single_instance.rs, sound.rs
│   ├── icons.rs                  # IconExtractor / IconGenerator
│   ├── theme.rs, shortcuts.rs, dialog_service.rs
│   └── lib.rs
├── appwatch-ui/src/
│   ├── main.rs, lib.rs, app_state.rs  # РЕАЛЬНОЕ состояние + команды (host commands)
│   ├── localization.rs           # en.json / ru.json (516+516), fallback
│   ├── assets/i18n/{en,ru}.json  # НОВОЕ
│   ├── assets/catalog.json       # НОВОЕ: 16 записей оригинала
│   ├── views/
│   │   ├── main.rs               # 7 разделов + Catalog
│   │   ├── tracked_apps.rs, updates.rs*, winget.rs, package_tools.rs*, history.rs*, settings.rs, about.rs*, catalog.rs
│   │   └── app_details.rs, dialogs.rs  # все 8 диалогов
│   └── components.rs*            # карточки, фильтры, прогресс
└── appwatch-ui/plugins/          # только временные Lane A (удалять при нативных аналогах)

tests/                            # workspace integration tests + fixtures
├── fixtures/{github,gitlab,gitverse,feed,winget,packagetools}/
└── integration/
    ├── config_persistence.rs
    ├── update_engine_strategies.rs
    ├── sources_fixtures.rs
    └── ui_state.rs
scripts/package.ps1, scripts/sign.ps1, .github/workflows/{ci,release}.yml
docs/DIFF_VS_CSHARP.md, docs/ARCHITECTURE.md, docs/USER_GUIDE.md, CHANGELOG.md, README.md, README.ru.md
```

Звёздочкой (`*`) отмечены новые файлы, создаваемые в рамках плана.

**Structure Decision**: Используется существующее разделение на 4 крейта (`core` — чистые модели и правила, `infra` — сеть/файлы/движок, `platform` — Win32, `ui` — Rune views + состояние). UI-крейт начинает зависеть от `infra` и `platform`; циклических зависимостей нет (`core` ← `infra`/`platform` ← `ui`).

## Phase 0: Research (итог — `research.md`)

Ключевые находки аудита (2026-12-25):

1. Порт использует только `appwatch-core` в UI; `appwatch-infra`/`appwatch-platform` не подключены — интеграционный слой ~5%.
2. В `config.rs`/`models.rs` поля `TrackedApp` и `AppConfig` совпадают с оригиналом; расхождение — в отсутствии `AppPaths` и персистентного состояния UI.
3. Оригинальный `UpdateEngine` содержит 5 стратегий + install/uninstall + process-aware + pending/journal; порт — только portable replace.
4. Оригинал имеет 7 `UpdateSourceProvider`, `AssetSelection/`, `VersionDetection/`, `WingetOutputParser`, `PackageToolScanner`, `InstalledAppScanner`, `IconExtractor`/`IconGenerator`, `SoundService`, `SingleInstance`, `ThemeService`, `CatalogMonitor`, `ShortcutService`, `NativeSystemBridge` — в порте их нет.
5. UI: 7 вкладок + Catalog, 8 диалогов, `MainViewModel` 59 команд, `SettingsViewModel` 18 свойств; порт — 5 пунктов, 22 `.on_press`, 10 TODO, демо-данные.
6. Локализация: 516+516 ключей в оригинале; в порте `localization.rs` без словаря и без использования.
7. Тесты: 64 файла / ~505 кейсов в оригинале; в порте 120.
8. Дистрибуция: Velopack `Setup.exe` + Portable.zip + WinGet; порт — только zip x64, MSIX/подпись заблокированы отсутствием SDK/PFX.
9. Решения: Rune `App::new(spec).color_scheme(System).run()` (не `rune::run`); нативный TitleBar; `text(...)` для видимых подписей; headless-сцены `--scene`/`--snap`; фикстуры вместо сети в тестах.
10. Риски: LTO-сборка UI 4–7 мин; `appwatch-ui.exe` нужно останавливать перед линковкой; отсутствие `makeappx`/`signtool` в среде; возможные различия в выводе `winget` (локаль/кодировка).

## Phase 1: Design (итог — `data-model.md`, `contracts/`, `quickstart.md`)

- **data-model.md** — сущности `AppConfig`, `TrackedApp`, `ReleaseInfo`/`ReleaseAsset`, `UpdateCheckResult`, `UpdateHistoryEntry`, `PendingUpdate`, `CatalogEntry`/`CatalogSource`, `WingetUpgrade`, `PackageToolItem`, `LocalizedString`; пути и portable-режим; правила совместимости `config.json`.
- **contracts/host-commands.md** — таблица команд UI→сервисы (add/edit/remove/check/update/rollback/pin/skip/install/uninstall/launch/shortcut/scan/import/export/backup/self-update/settings и т.д.), их сигнатуры, события прогресса и результаты; соответствует 59 командам `MainViewModel` + командам `SettingsViewModel`.
- **contracts/config-schema.md** — поля `config.json` (camelCase/PascalCase совместимость как в оригинале), значения по умолчанию, миграция legacy-путей, portable-режим.
- **quickstart.md** — команды сборки/тестов/headless-снапшотов, сценарии ручной проверки по каждой US, порядок фикстур.

## Implementation Phases (соответствуют `tasks.md`)

| Phase | Содержание | US | Результат |
|---|---|---|---|
| 1. Setup | Зависимости UI от infra/platform; фикстуры; `app_paths.rs`; ассеты локализации и каталога; #[cfg] структура | — | Каркас и данные готовы |
| 2. Foundational | `JsonConfigStore` в UI, `AppState` из конфига, `AppPaths`, `UpdateHistoryStore`/`JournalStore`, шина команд | US1 | UI читает/пишет реальные данные |
| 3. US1 (P1) MVP | Settings/TrackedApps/Catalog persist, portable mode, legacy-миграция, экспорт/импорт/бэкап | US1 | Персистентный MVP |
| 4. US2 (P1) | Все 5 стратегий, install/uninstall, process-aware, health/rollback, тесты на фикстурах | US2 | Реальные обновления GitHub |
| 5. US3 (P2) | 7 источников, AssetSelector, VersionDetector, WingetOutputParser, PackageToolScanner, InstalledAppScanner, blacklist/preflight | US3 | Паритет источников |
| 6. US4 (P2) | 7 разделов + Catalog + 8 диалогов, поиск/фильтры/сортировка/compact, прогресс, headless-сцены | US4 | Полный UI |
| 7. US5 (P2) | en.json/ru.json (516+516), `t()` во всех view, fallback, аудит строк | US5 | Двуязычный UI |
| 8. US6 (P3) | Трей, single instance, autostart, тосты, звуки, иконки, тема, ярлыки, WinVerifyTrust/DPAPI напрямую, Native bridge | US6 | Windows-интеграция |
| 9. US7 (P3) | Тесты ≥ 505, CI release workflow, MSIX/подпись, README.ru/CHANGELOG/DESIGN, обновление DIFF | US7 | Релизное качество |

**Checkpoints**: после Phase 3 — остановка и проверка US1 (реальные данные переживают перезапуск); после Phase 4 — US2; далее по одной US; финальный gate — `cargo test`, `clippy`, `fmt`, headless-сцены, `scripts/package.ps1`.

## Complexity Tracking

> Нарушений Constitution Check нет; таблица не заполняется.

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
