---

description: "Task list for feature implementation"
---

# Tasks: Паритет с оригинальным C# AppWatch (Rust + Rune)

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/](./contracts/), [quickstart.md](./quickstart.md)

**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/

**Tests**: Обязательны — конституция требует `diff` vs C# и ≥ 436 (цель ≥ 505) тестов; тестовые задачи включены в каждую историю.

**Organization**: Задачи сгруппированы по пользовательским историям (US1–US7); каждая история независимо проверяема.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Можно выполнять параллельно (разные файлы, нет зависимостей)
- **[Story]**: К какой истории относится (US1…US7)
- Указаны точные пути файлов

## Path Conventions

Workspace-проект: `rust/appwatch-{core,infra,platform,ui}/src/`, `tests/`, `specs/001-parity-csharp/`, `docs/`, `scripts/`, `.github/workflows/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Подготовка зависимостей, ассетов и структуры под паритет

- [ ] T001 Подключить `appwatch-infra` и `appwatch-platform` в `rust/appwatch-ui/Cargo.toml`; проверить общие зависимости workspace (`Cargo.toml`)
- [ ] T002 [P] Создать структуру фикстур `tests/fixtures/{github,gitlab,gitverse,feed,winget,packagetools}/` и каркас `tests/integration/`
- [ ] T003 [P] Перенести `en.json`/`ru.json` (516+516 ключей) в `rust/appwatch-ui/assets/i18n/` и `catalog.json` (16 записей) в `rust/appwatch-infra/assets/catalog.json`
- [ ] T004 [P] Сверить 1:1 поля `AppConfig`/`TrackedApp` (`rust/appwatch-core/src/models.rs`) с `AppConfig.cs`/`TrackedApp.cs`; расхождения зафиксировать в `docs/DIFF_VS_CSHARP.md`
- [ ] T005 Настроить загрузку встроенных ассетов (`include_str!`) в `appwatch-ui`/`appwatch-infra`; расширить `.github/workflows/ci.yml` проверкой текущих 5 headless-сцен
- [ ] T006 [P] Объявить новые модули в `rust/appwatch-core/src/lib.rs`, `rust/appwatch-infra/src/lib.rs`, `rust/appwatch-platform/src/lib.rs`, `rust/appwatch-ui/src/lib.rs`

**Checkpoint**: каркас готов.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Пути, хранилища и AppState — без них нельзя начинать US1–US7

- [ ] T007 [US1] Реализовать `AppPaths` в `rust/appwatch-core/src/app_paths.rs`: `data_root`, `config_directory`, `install_root`, `versions_root`, `logs_root`, `portable.flag`, legacy-пути + unit-тесты
- [ ] T008 [US1] Перевести `file_store.rs`, `version_store.rs`, `config_store.rs`, `catalog.rs` на переданный `AppPaths`/root (убрать хардкод `%AppData%`)
- [ ] T009 [US1] Реализовать `UpdateHistoryStore` (`rust/appwatch-infra/src/update_history_store.rs`) и `UpdateJournalStore` (`rust/appwatch-infra/src/update_journal_store.rs`) с атомарной записью и тестами
- [ ] T010 [US1] Создать `rust/appwatch-ui/src/app_state.rs`: `AppState` с `JsonConfigStore`, `AppConfig`, `CatalogService`, `WingetService`, `UpdateEngine`, `UpdateHistoryStore`, `AppPaths`, `Localization`; загрузка без panic
- [ ] T011 [US1] Реализовать шину команд `AppState::dispatch(HostCommand)` и события (`contracts/host-commands.md`); unit-тесты состояния
- [ ] T012 [US1] Подключить `views/tracked_apps.rs`, `views/settings.rs`, `views/catalog.rs` к реальному `AppState`; убрать демо-константы
- [ ] T013 [P] [US1] Написать `tests/integration/config_persistence.rs`: пути, portable-режим, повреждённый `config.json`
- [ ] T014 [US1] Обновить `rust/appwatch-ui/src/main.rs`: сцены рендерятся из реального `AppState`; seed-данные — только для явно помеченных headless-сцен

**Checkpoint**: UI читает/пишет настоящий конфиг — можно переходить к US1.

---

## Phase 3: User Story 1 — Реальные данные, конфигурация и персистентность (Priority: P1) 🎯 MVP

**Goal**: Настройки, приложения, каталог и история сохраняются и восстанавливаются после перезапуска; пути совпадают с оригиналом.

**Independent Test**: Запуск с чистым профилем → изменение настроек и добавление приложения → перезапуск → всё на месте; с `portable.flag` данные в `Data/`.

### Implementation for User Story 1

- [ ] T015 [US1] Сохранение Settings по команде `settings.save` (язык, тема, auto-check, интервал, стратегия, PAT через DPAPI, onboarding) в `views/settings.rs`/`app_state.rs`
- [ ] T016 [US1] Каталог: 16 реальных записей, `CatalogService` (seed/user/remote), поиск и категории; `catalog.install` создаёт корректный `TrackedApp` (`views/catalog.rs`, `appwatch-infra/src/catalog.rs`)
- [ ] T017 [US1] Экспорт/импорт приложений, полный бэкап/восстановление, очистка кэша версий и временных файлов (`ProfileManager`, команды `settings.*`)
- [ ] T018 [US1] Миграция legacy-путей и backup повреждённого `config.json` при загрузке
- [ ] T019 [US1] Интеграционный тест US1 (`tests/integration/config_persistence.rs`): сценарий «изменить → перезапустить → восстановлено», portable-режим, миграция

**Checkpoint**: US1 полностью работает независимо от US2–US7.

---

## Phase 4: User Story 2 — Проверка и применение обновлений всеми стратегиями (Priority: P1)

**Goal**: `UpdateEngine` умеет все 5 стратегий, install/uninstall, process-aware, health check/rollback, журнал/pending; UI вызывает его.

**Independent Test**: `tests/integration/update_engine_strategies.rs` на фикстурах: check → apply для каждой стратегии; провал health check → откат; запись в истории.

### Implementation for User Story 2

- [x] T020 [US2] `UpdateEngine::apply` — диспетчер по `UpdateStrategy` (5 стратегий) в `rust/appwatch-infra/src/update_engine.rs`
- [x] T021 [US2] Стратегия `Winget`: `winget upgrade --id <id> --silent` в `apply_winget`
- [x] T022 [US2] Стратегия `BuiltInUpdater`: запуск встроенного апдейтера в `apply_builtin_updater`
- [x] T023 [US2] Стратегия `SilentInstaller`: тихая установка + `InstallerTrustPolicy` (Authenticode) в `apply_silent_installer`
- [x] T024 [US2] Стратегия `ExternalLauncher`: запуск внешнего лаунчера в `apply_external_launcher`
- [x] T025 [US2] `UpdateEngine::install` и `UpdateEngine::uninstall` в `rust/appwatch-infra/src/update_engine.rs`
- [x] T026 [US2] Process-aware: `stop_process_if_running` + перезапуск с `launch_after_update`
- [x] T027 [US2] Health check + rollback: `health_check` callback, `restore_backup` на ошибке
- [x] T028 [US2] `UpdateJournalStore`/`PendingUpdate` + `UpdateHistoryStore` для отслеживания операций
- [x] T029 [US2] Интеграционные тесты в `rust/appwatch-infra/src/update_engine.rs` (7 тестов: portable replace, health check success/failure, rollback, result variants)
- [ ] T030 [US2] Подключить `apps.check_one/check_all/update_one/update_all/cancel_check/stop_update_all` и события прогресса в UI (`app_state.rs`, `views/tracked_apps.rs`)

**Checkpoint**: US2 работает независимо; US1 не сломана.

---

## Phase 5: User Story 3 — Источники обновлений, выбор ассетов и определение версий (Priority: P2)

**Goal**: 7 провайдеров источников, выбор ассета по ОС/архитектуре, определение версии, парсер WinGet, сканеры.

**Independent Test**: `tests/integration/sources_fixtures.rs` — каждый провайдер на фикстуре; `AssetSelector` и `VersionDetector` на тестовых данных.

### Implementation for User Story 3

- [x] T031 [P] [US3] `UpdateSourceRegistry` + трейт `UpdateSourceProvider` в `rust/appwatch-core/src/update_sources.rs`
- [x] T032 [P] [US3] `AssetSelector`, `PlatformAssetFilter`, `asset_arch_rank`, `is_windows_compatible` в `rust/appwatch-core/src/asset_selector.rs` + тесты
- [x] T033 [P] [US3] `VersionDetector`, `SystemVersionResolver` в `rust/appwatch-core/src/version_detector.rs` + тесты (version file, exe, in-place)
- [x] T034 [P] [US3] `WingetOutputParser`, `WingetUpgradeFilter` в `rust/appwatch-core/src/winget_parser.rs` + тесты
- [x] T035 [US3] `GitLabApiClient`/провайдер в `rust/appwatch-infra/src/sources/gitlab.rs`
- [x] T036 [US3] `GitVerseApiClient`/провайдер в `rust/appwatch-infra/src/sources/gitverse.rs`
- [x] T037 [US3] `FeedWebReleaseClient`/провайдер в `rust/appwatch-infra/src/sources/feed.rs`
- [ ] T038 [US3] `Winget`/`PackageTool`/`External` провайдеры в `rust/appwatch-infra/src/sources/{winget,package_tool,external}.rs`
- [ ] T039 [US3] `GitHubStarsService` + `StarsImportHeuristics` (импорт из звёзд GitHub)
- [ ] T040 [US3] `PackageToolScanner` (scoop/choco, `package_tools.rs`) и `InstalledAppScanner` (ARP-реестр + WinGet, `installed_apps.rs`)
- [ ] T041 [US3] `Preflight`, `RepositoryBlacklistFilter`, `UpdateErrorHints`, `UpdateHealthCheck` в `rust/appwatch-core/src/preflight.rs`
- [ ] T042 [US3] `CatalogMerger`, `CatalogSearch`, `CatalogMonitor`; `CheckSchedule`, `BackgroundCheckOrder` в `rust/appwatch-core/src/scheduling.rs`/`catalog.rs`
- [ ] T043 [US3] `SystemAdoptionScanner`, `PathMacroResolver`, `ShimService`, `ArchitectureDetector` в `rust/appwatch-core/src/pluggable.rs`
- [ ] T044 [US3] Интеграционные тесты источников `tests/integration/sources_fixtures.rs`

**Checkpoint**: US3 работает на фикстурах; движок US2 использует реестр источников.

---

## Phase 6: User Story 4 — Полноценный UI: страницы, диалоги, поиск и фильтры (Priority: P2)

**Goal**: 7 разделов + Catalog, все 8 диалогов, поиск/фильтры/сортировка/Cards-Compact, прогресс.

**Independent Test**: headless-снапшоты всех сцен рендерятся; `tests/integration/ui_state.rs` проверяет фильтры/поиск/сортировку и действия.

### Implementation for User Story 4

- [x] T045 [US4] Навигация 7 разделов + Catalog в `rust/appwatch-ui/src/views/main.rs`: Apps, Updates, WinGet, Package Tools, History, Settings, About
- [x] T046 [US4] `views/tracked_apps.rs`: Cards/Compact, поиск, фильтры по статусу/источнику/категории, сортировка, сброс, пустые состояния
- [x] T047 [US4] Действия `TrackedAppsPage`: Add/Edit/Check/Update/Rollback/Skip/Pin/Reset/Remove/Uninstall/Launch/Shortcut/Scan/Batch/Stars/Stop
- [x] T048 [US4] `views/updates.rs`: доступные обновления, фильтр, QuickCheck, Update All, Stop
- [x] T049 [US4] `views/winget.rs`: поиск, скан, select all/deselect, update selected, установка — через `AppState`
- [x] T050 [US4] `views/package_tools.rs`: scoop/choco/global, фильтр, установка/обновление выбранных
- [x] T051 [US4] `views/history.rs`: журнал, фильтры All/Errors/Success, поиск, Clear
- [x] T052 [US4] `views/catalog.rs`: 16 записей, поиск, категории, свои источники (add/remove/toggle/refresh), импорт из Stars
- [x] T053 [US4] `views/settings.rs`: все 18 настроек и команды (16 кнопок, 5 combo, 4 toggle, password, text)
- [x] T054 [US4] `views/about.rs`: система, лицензия, ссылки, релиз-ноты, копирование системной информации
- [x] T055 [US4] Диалоги (`views/dialogs.rs`): AddEditApp, BatchImport, System Scanner, Self-Update, Import from Stars, Rollback Version, App Details, About
- [x] T056 [US4] Компонент прогресса/занятости и отмены; контекстное меню карточек (по возможностям Rune)
- [x] T057 [US4] Headless-сцены новых страниц/диалогов в `main.rs` (AppSpec) + проверка в CI

**Checkpoint**: US4 работает; US1–US3 доступны из UI.

---

## Phase 7: User Story 5 — Локализация English / Russian (Priority: P2)

**Goal**: Полные словари 516+516, переключение на лету, fallback EN.

**Independent Test**: тест полноты словарей; смена языка меняет строки headless-сцены; аудит захардкоженных строк.

- [x] T058 [P] [US5] Загрузить `en.json`/`ru.json` (516+ ключей) в `rust/appwatch-ui/src/localization.rs`, `t(key)` с fallback EN, тесты
- [x] T059 [US5] Заменить все захардкоженные пользовательские строки во всех view на локализованные ключи (`s.t()`); аудит строк
- [x] T060 [US5] Переключение языка на лету из Settings + тест смены строк

**Checkpoint**: US5 работает независимо; все экраны двуязычны.

---

## Phase 8: User Story 6 — Интеграция с Windows и платформенные сервисы (Priority: P3)

**Goal**: Трей, single instance, автозапуск, тосты, звуки, иконки, тема, ярлыки, прямой WinVerifyTrust/DPAPI, native bridge.

**Independent Test**: ручной/автотест сценариев US6 (`quickstart.md`): трей, второй экземпляр, HKCU\Run, тост/звук, тема, подпись/DPAPI.

- [x] T061 [P] [US6] `SingleInstance` в `rust/appwatch-platform/src/single_instance.rs`
- [x] T062 [P] [US6] `TrayService` в `rust/appwatch-platform/src/tray.rs`
- [x] T063 [P] [US6] `SoundService` в `rust/appwatch-platform/src/sound.rs`
- [x] T064 [US6] `ToastService` в `rust/appwatch-platform/src/notifications.rs`
- [x] T065 [US6] `IconExtractor`/`IconGenerator` в `rust/appwatch-platform/src/icons.rs`
- [x] T066 [US6] `ThemeService`/`SystemThemeHelper` в `rust/appwatch-platform/src/theme.rs`
- [x] T067 [US6] `ShortcutService` в `rust/appwatch-platform/src/shortcuts.rs`
- [x] T068 [US6] `DialogService` в `rust/appwatch-platform/src/dialog_service.rs`
- [x] T069 [US6] `trust.rs`: WinVerifyTrust напрямую + DPAPI через Crypt32 напрямую (без PowerShell) + тесты
- [x] T070 [US6] `NativeSystemBridge`/PE-анализ в `rust/appwatch-platform/src/native_bridge.rs`
- [ ] T071 [US6] Подключить автозапуск, трей, тосты, звуки, иконки, темы, ярлыки к UI и жизненному циклу

**Checkpoint**: US6 работает; поведение совпадает с оригиналом.

---

## Phase 9: User Story 7 — Тесты, CI, дистрибуция и документация (Priority: P3)

**Goal**: ≥ 505 тестов, зелёный CI, релизы по тегам, MSIX при наличии SDK, документация.

- [ ] T071 [US7] Дописать unit-тесты по новым модулям до ≥ 505 кейсов (портировать тесты оригинала)
- [ ] T072 [US7] Headless-тесты UI в CI (Windows runner) для всех сцен
- [ ] T073 [US7] `.github/workflows/ci.yml`: fmt, clippy, test, UI snapshots, package
- [ ] T074 [US7] `.github/workflows/release.yml`: по тегу `v*` — сборка, package, sha256, GitHub Release
- [ ] T075 [US7] `scripts/package.ps1`: zip + MSIX при наличии SDK; понятные сообщения при отсутствии `makeappx`/PFX/`signtool`
- [ ] T076 [US7] `README.ru.md`, `CHANGELOG.md`, `DESIGN.md`, актуализация `docs/ARCHITECTURE.md` и `docs/USER_GUIDE.md`
- [ ] T077 [US7] Обновить `docs/DIFF_VS_CSHARP.md` (≥ 90% по слоям) и отметки в `specs/001-parity-csharp/tasks.md`

**Checkpoint**: релизное качество.

---

## Phase 10: Polish & Cross-Cutting Concerns

- [ ] T078 [P] Финальный gate: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, все headless-сцены, `scripts/package.ps1`
- [ ] T079 Удалить/заменить временные Lane A плагины при появлении нативных Rune-эквивалентов; обновить `rust/appwatch-ui/plugins/contract.json`
- [ ] T080 Ревью: нет `unwrap`/`expect`/`panic!` в error-путях новых модулей, нет секретов в коде/логах, PAT шифруется

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: без зависимостей.
- **Foundational (Phase 2)**: после Phase 1; блокирует все US.
- **US1 (Phase 3)**: после Foundational; MVP.
- **US2 (Phase 4)**: после US1 (использует AppPaths/ConfigStore/историю); может разрабатываться параллельно с US3 в части чистых модулей.
- **US3 (Phase 5)**: после Foundational; движок US2 использует реестр источников.
- **US4 (Phase 6)**: после US1–US2 (страницы показывают реальные данные); частично параллельно с US3.
- **US5 (Phase 7)**: после Setup (ассеты) и US4 (разметка строк).
- **US6 (Phase 8)**: после US1 (настройки) и US4 (UI-кнопки).
- **US7 (Phase 9)**: после US1–US6.
- **Polish (Phase 10)**: после всех.

### Within Each User Story

- Тесты пишутся до/вместе с реализацией и должны падать до неё (для ключевых модулей).
- Модели → сервисы → вызовы из UI → интеграционные тесты.

### Parallel Opportunities

- T002–T004, T006 — параллельно (Setup).
- T031–T034 — параллельно (чистые модули core).
- T035–T038 — параллельно после T031 (sources).
- T061–T064 — параллельно (platform curves).
- T071–T077 — частично параллельно (тесты, CI, доки).

---

## Parallel Example: Phase 5 (US3)

```text
Task: "AssetSelector in rust/appwatch-core/src/asset_selector.rs"
Task: "VersionDetector in rust/appwatch-core/src/version_detector.rs"
Task: "WingetOutputParser in rust/appwatch-core/src/winget_parser.rs"
Task: "UpdateSourceRegistry in rust/appwatch-core/src/update_sources.rs"
```

## Implementation Strategy

### MVP First

1. Phase 1 → Phase 2 → Phase 3 (US1).
2. Остановка и проверка US1 (персистентность, portable, reload).
3. Далее Phase 4 (US2) → проверка на фикстурах → Phase 5 (US3) → Phase 6 (US4) → Phase 7 (US5) → Phase 8 (US6) → Phase 9 (US7).

### Incremental Delivery

- US1: приложение перестаёт быть моком.
- US2: реальные обновления GitHub.
- US3: все источники и автоопределение версий.
- US4: все экраны и диалоги.
- US5: EN/RU.
- US6: Windows-интеграции.
- US7: тесты/CI/поставка/доки.

## Notes

- `[P]` — задачи по разным файлам, без взаимных зависимостей.
- После каждого значимого этапа обновлять `docs/DIFF_VS_CSHARP.md` и прогонять gate конституции.
- Полный `cargo build --release -p appwatch-ui` — 4–7 мин (LTO); перед сборкой остановить запущенный `appwatch-ui.exe`.
