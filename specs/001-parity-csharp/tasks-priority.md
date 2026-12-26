# Tasks: Приоритетное закрытие gaps vs C# AppWatch (001-parity-csharp)

**Input**: [`specs/001-parity-csharp/gap-analysis.md`](./gap-analysis.md), [`specs/001-parity-csharp/spec.md`](./spec.md), [`specs/001-parity-csharp/plan.md`](./plan.md), [`specs/001-parity-csharp/tasks.md`](./tasks.md)

**Prerequisites**: plan.md (required), spec.md (required for user stories), data-model.md, contracts/

**Tests**: Обязательны для каждого P1/P2 story (integration + unit)

**Organization**: Tasks сгруппированы по приоритету (P1 → P2 → P3) и по пользовательским историям. Нумерация продолжает существующий `tasks.md` (после T030), чтобы не конфликтовать с имеющимися задачами.

### Эталонные паттерны Rune (фиксировано, не напоминать повторно)

**Источник**: https://github.com/anomalyco/opencode/tree/dev/packages/desktop

Все новые и перерабатываемые компоненты порта (bootstrap `main.rs`, `AppHandle` инъекция через `let handle = app.handle(); app = app.init(...)`, фоновая работа через `rune::task::spawn` + отдельный Tokio рантайм на задачу + `handle.update`, `text_input` с `.on_edit()`/`.on_input_change()`, scene registry через `AppSpec.scenes`) следуют паттернам этого репозитория (тот же автор, тот же Rune rev `591bc516d500b169855c176a50eab40f38c11dec`). Ссылка зафиксирована здесь, чтобы не напоминать повторно.

### Приоритет трея и уведомлений

`TrayService` и `NotificationService` реализуются **в последнюю очередь** (после всех критических gaps: вкладка "Updates", журнал, прогресс, хост-команды, диалоги, локализация). Они не блокируют MVP и не входят в P1/P2.

---

## Формат: `[ID] [P?] [Story] Description`

- **[P]**: Может выполняться параллельно (разные файлы, нет зависимостей)
- **[Story]**: Какая пользовательская история (US1–US7, или NEW-GAP-US)
- Включены точные пути к файлам в описаниях

---

## Phase 0: Gap Foundation (блокирующий prerequisite)

**Purpose**: Подготовить инфраструктуру для закрытия всех выявленных gaps без конфликта с существующими задачами T001–T030.

- [ ] T031 [P] [NEW-GAP-US] Создать `specs/001-parity-csharp/gap-analysis.md` (уже создан) — единый источник отсутствующего функционала
- [ ] T032 [P] [NEW-GAP-US] Проверить, что существующие `tasks.md` (T001–T030) не перекрываются с новыми T031+ по путям к файлам
- [ ] T033 [P] [NEW-GAP-US] Добавить в `Cargo.toml` рабочей области отсутствующие фичи `windows` для Toast/Notifications (Shell/Notifications API), если требуются

**Checkpoint**: Gap foundation готов — можно приступать к P1 историям.

---

## Phase 1: User Story NEW-GAP-US-1 — Вкладка "Updates" (Priority: P1) 🎯 MVP

**Goal**: Восстановить критично отсутствующий UI: вкладка "Updates" (отсутствует полностью) со списком доступных обновлений, Quick Check, Update All, Stop.

**Independent Test**: Headless-снимок показывает вкладку "Updates" с кнопками Quick Check / Update All / Stop; список обновлений заполняется после сканирования.

### Tests for NEW-GAP-US-1

- [ ] T034 [P] [NEW-GAP-US-1] Unit-тест: `views/updates.rs` рендерится без паники с пустым и заполненным списком обновлений
- [ ] T035 [P] [NEW-GAP-US-1] Unit-тест: `HostCommand` для Quick Check / Update All / Stop возвращает ожидаемый `CommandResult`

### Implementation for NEW-GAP-US-1

- [ ] T037 [NEW-GAP-US-1] Создать `rust/appwatch-ui/src/views/updates.rs` — полноценная вкладка "Updates" (список приложений с доступными обновлениями, Quick Check, Update All, Stop)
- [ ] T038 [NEW-GAP-US-1] Добавить вкладку "Updates" в `views/main.rs` (индекс 1) и в `main.rs` сцены `("updates", ...)`, обновить `AppSpec.scenes`
- [ ] T039 [NEW-GAP-US-1] Добавить навигационный пункт `nav.updates` в `views/main.rs` и ключи в `en.json`/`ru.json`

**Checkpoint**: NEW-GAP-US-1 полностью функционален и тестируем независимо.

---

## Phase 2: User Story NEW-GAP-US-2 — Update Journal + Прогресс-события (Priority: P1)

**Goal**: Восстановить журнал pending обновлений (`journal.json`) и прогресс-события (`CheckProgress`, `UpdateProgress`, `UpdateAllProgress`) для UI, как в оригинале.

**Independent Test**: При фоновой проверке монитором создаётся запись в `journal.json`; при установке UI получает прогресс (Downloading → Verifying → Applying → HealthCheck → Done).

### Tests for NEW-GAP-US-2

- [ ] T045 [P] [NEW-GAP-US-2] Unit-тест: `UpdateJournalStore::create` / `update_stage` / `complete` корректно пишут и читают `journal.json`
- [ ] T046 [P] [NEW-GAP-US-2] Unit-тест: `PendingUpdate`ステージ переходят корректно без потери данных при панике (atomic write)

### Implementation for NEW-GAP-US-2

- [ ] T047 [NEW-GAP-US-2] Создать `rust/appwatch-infra/src/update_journal_store.rs` — `UpdateJournalStore` с атомарной записью `journal.json`
- [ ] T048 [NEW-GAP-US-2] Создать `rust/appwatch-core/src/models.rs` — структуры `PendingUpdate`, `UpdateStage` (Downloading/Verifying/Applying/HealthCheck/Done)
- [ ] T049 [NEW-GAP-US-2] Расширить `UpdateEngine` — запись в `UpdateJournalStore` на каждом этапе apply/install/uninstall
- [ ] T050 [NEW-GAP-US-2] Добавить прогресс-события в `AppState` (`update_progress: Arc<Mutex<...>>`) и Host-команды `GetUpdateProgress`
- [ ] T051 [NEW-GAP-US-2] Подключить прогресс в UI: вкладка "Updates" и карточки tracked apps показывают стадию и долю выполнения

**Checkpoint**: NEW-GAP-US-2 полностью функционален и тестируем независимо.

---

## Phase 3: User Story NEW-GAP-US-3 — Пропущенные Host-команды (Priority: P1)

**Goal**: Реализовать отсутствующие команды из `contracts/host-commands.md`: `apps.uninstall_external`, `apps.set_winget_package`, `catalog.add_to_catalog`, `catalog.remove_from_catalog`, `apps.refresh_icon` (per-app).

**Independent Test**: Каждая команда вызывается через `AppState::dispatch` и возвращает ожидаемый `CommandResult` без паники.

### Tests for NEW-GAP-US-3

- [ ] T052 [P] [NEW-GAP-US-3] Unit-тест: `HostCommand::UninstallExternal { registry_key }` удаляет запись из реестра и возвращает `Updated`
- [ ] T053 [P] [NEW-GAP-US-3] Unit-тест: `HostCommand::SetWingetPackage { key, package_id }` привязывает `winget_package_id` к `TrackedApp`
- [ ] T054 [P] [NEW-GAP-US-3] Unit-тест: `HostCommand::CatalogAddToCatalog { entry }` добавляет запись в `CatalogService`
- [ ] T055 [P] [NEW-GAP-US-3] Unit-тест: `HostCommand::CatalogRemoveFromCatalog { entry_id }` удаляет запись из каталога
- [ ] T056 [P] [NEW-GAP-US-3] Unit-тест: `HostCommand::RefreshIcon { key }` обновляет иконку одного приложения через `IconExtractor`

### Implementation for NEW-GAP-US-3

- [ ] T057 [NEW-GAP-US-3] Добавить варианты в `HostCommand` enum: `UninstallExternal { registry_key }`, `SetWingetPackage { key, package_id }`, `CatalogAddToCatalog { ... }`, `CatalogRemoveFromCatalog { entry_id }`, `RefreshIcon { key }`
- [ ] T058 [NEW-GAP-US-3] Реализовать обработку в `AppState::dispatch` для каждой новой команды
- [ ] T059 [NEW-GAP-US-3] Подключить `RefreshIcon` в `views/tracked_apps.rs` (кнопка обновления иконки у отдельного приложения)

**Checkpoint**: NEW-GAP-US-3 полностью функционален и тестируем независимо.

---

## Phase 4: User Story NEW-GAP-US-4 — Диалоги и мастера (Priority: P2) ✅ ЗАВЕРШЕНО

**Goal**: Довести до реальной работы оставшиеся диалоги: ImportFromStars, SystemScanner, RollbackVersion, SelfUpdate apply, Onboarding мастер.
**Статус**: Все диалоги реализованы без заглушек.

### Выполнено (вместо запланированных T060–T068):

- [x] T064 [NEW-GAP-US-4] `ImportFromStars` — реальный GitHub API вызов (`get_starred_async`), импорт starred репозиториев как tracked apps (`lib.rs` dispatch + `github_client.rs`)
- [x] T065 [NEW-GAP-US-4] `SystemScanner` — реальное сканирование реестра Windows (HKLM/HKCU uninstall keys) (`appwatch-platform/src/system_scanner.rs` + `lib.rs` ScanSystem handler)
- [x] T066 [NEW-GAP-US-4] `RollbackVersion` — диалог вызывает `RollbackApp { key, version }` для выбранного приложения (`views/dialogs.rs`)
- [x] T067 [NEW-GAP-US-4] `SelfUpdateApply` — реальный вызов `SelfUpdateService::apply_update` через `spawn_async` (выполнено в Phase 4, `lib.rs`)
- [x] T068 [NEW-GAP-US-4] `AppDetails` как диалог — убран no-op, теперь диспатчит `AppDetails { key }` с выбранным приложением (`views/dialogs.rs`)

**Checkpoint**: NEW-GAP-US-4 полностью функционален и тестируем независимо.

---

## Phase 5: User Story NEW-GAP-US-5 — Локализация (Priority: P2) ✅ ЗАВЕРШЕНО

**Goal**: Дополнить `en.json` и `ru.json` до 516+ ключей каждый, как в оригинале.
**Статус**: выполнено 2026-12-26 — en/ru по 570 ключей, полный паритет наборов ключей.

**Independent Test**: Все `text("...")` в представлениях имеют соответствующие ключи в обоих JSON; язык переключается горячо без перезапуска.

### Tests for NEW-GAP-US-5

- [x] T069 [P] [NEW-GAP-US-5] Unit-тест: локализация содержит все ключи, используемые в коде (`tests/integration/localization.rs::t069_all_keys_used_in_code_exist_in_both_dictionaries` — сканирует все строковые литералы `src/**/*.rs`; + `t069_en_ru_key_parity` — равенство наборов ключей en/ru)
- [x] T070 [P] [NEW-GAP-US-5] Unit-тест: переключение en ↔ ru меняет текст во всех представлениях (`t070_hot_language_switch_changes_text_for_all_view_families` — 12 ключей по одному на вкладку; + регресс `t070_state_starts_in_configured_language`)

### Implementation for NEW-GAP-US-5

- [x] T071 [NEW-GAP-US-5] Добавить отсутствующие ключи в `assets/i18n/en.json` и `assets/i18n/ru.json` — добавлено 39 ключей в en.json (статус/настройки/ярлычки/прогресс/тема), удалено 11 дубликатов ключей в обоих файлах; теперь 570 = 570, сортировка сохранена
- [x] T072 [NEW-GAP-US-5] Проверить, что все `text("...")` в представлениях заменены на `s.t("...")` или имеют fallback — проверено: сырых вызовов `t("...")` во `src/views/**` нет, только `s.t(...)`/`AppState::t`

### Попутно исправлены баги (обнаружены при T069/T070)

- **Баг горячего переключения языка**: `HostCommand::SetLanguage` сохранял язык в config, но не вызывал `localization.set_language()` — UI никогда не переключался на английский. Исправлено в `lib.rs` (+ синхронизация при construction в `with_config`).
- **Утечка тестов в реальный конфиг**: `AppState::new()` резолвил пути через `AppPaths::default()` → `%APPDATA%\AppWatch\config.json`; тесты, диспатчащие команды с `save_config()` (OnboardingComplete, SetLanguage и др.), перезаписывали реальный конфиг пользователя. `AppState::new()` теперь использует изолированный temp-каталог на каждый вызов.

**Checkpoint**: NEW-GAP-US-5 полностью функционален и тестируем независимо.

---

## Phase 6: User Story NEW-GAP-US-6 — Упаковка, подпись, CI (Priority: P3)

**Goal**: MSIX пакет, кодовая подпись, релизный CI workflow (как в оригинале планировалось).

**Independent Test**: `scripts/package.ps1` собирает win-zip; если доступен Windows SDK — собирает MSIX и подписывает.

### Tests for NEW-GAP-US-6

- [ ] T073 [P] [NEW-GAP-US-6] Проверка: `cargo build --release -p appwatch-ui` проходит без ошибок
- [ ] T074 [P] [NEW-GAP-US-6] Проверка: `scripts/package.ps1` создаёт win-zip дистрибутив

### Implementation for NEW-GAP-US-6

- [ ] T075 [NEW-GAP-US-6] Получить/создать `makeappx` (Windows SDK) и PFX для подписи
- [ ] T076 [NEW-GAP-US-6] Обновить `scripts/package.ps1` — поддержка MSIX + подпись signtool.exe
- [ ] T077 [NEW-GAP-US-6] Добавить `.github/workflows/release.yml` — релизный CI со сборкой zip/MSIX
- [ ] T078 [NEW-GAP-US-6] Обновить `docs/DIFF_VS_CSHARP.md` — актуальное сравнение (заменить битую кодировку и устаревшие 25–30%)

**Checkpoint**: NEW-GAP-US-6 полностью функционален и тестируем независимо.

---

## Phase 7 (последний приоритет): TrayService + NotificationService (Priority: P3, Last) ✅ ЗАВЕРШЕНО

**Goal**: Восстановить иконку в трее с контекстным меню и тост-уведомления — реализуются в последнюю очередь, так как не блокируют MVP.
**Статус**: выполнено 2026-12-25/26 — трей + тосты реализованы и подключены.

**Independent Test**: Трей-иконка создаётся в области уведомлений Windows; контекстное меню открывается; тост-уведомление доставляется при событии обновления.

### Tests

- [x] T079 [P] [NEW-GAP-US-7] Unit-тест: `TrayService::new()` создаёт иконку и контекстное меню — `appwatch-platform/tests/tray_notifications.rs::tray_service_new_creates_service` (graceful на headless CI)
- [x] T080 [P] [NEW-GAP-US-7] Unit-тест: `NotificationService::show()` отправляет тост — `tray_notifications.rs::notification_service_new_creates_service` + `notification_show_summary_works`

### Implementation

- [x] T081 [NEW-GAP-US-7] `rust/appwatch-platform/src/tray.rs` — реальная `TrayService` с `Shell_NotifyIconW` (иконка + контекстное меню: показать, проверить обновления, автозапуск, выход)
- [x] T082 [NEW-GAP-US-7] `rust/appwatch-platform/src/notifications.rs` — реальная `NotificationService` с тостами Windows (`Shell_NotifyIconW` + NIF_INFO)
- [x] T083 [NEW-GAP-US-7] Подключены в `AppServices` (`lib.rs`): `notifications: Option<Arc<Mutex<NotificationService>>>`, `unsafe impl Send` для HWND-совместимости
- [x] T084 [NEW-GAP-US-7] Host-команды (фактические имена): `TrayShow`, `TrayHide`, `NotificationShow { title, body }`, `NotificationSummary { count }` — покрывают plan-набор `SettingsShowTray`/`TrayToggle`/`NotificationSend`/`ToastUpdateAvailable`; тесты `appwatch-ui/tests/integration/onboarding_tray.rs`
- [x] T085 [NEW-GAP-US-7] Интеграция с `BackgroundMonitor` — при `CheckCompleted` со статусом `UpdateAvailable` и включённом `toast_notifications_enabled` отправляется тост `notification.update_available` через `AppHandle::update` (реализовано 2026-12-26 в `start_background_monitor`)

**Checkpoint**: NEW-GAP-US-7 полностью функционален и тестируем независимо.

---

## Phase N: Polish & Cross-Cutting Concerns

**Purpose**: Улучшения, затрагивающие несколько историй.

- [ ] T086 [P] [NEW-GAP-US] Обновить `docs/DIFF_VS_CSHARP.md` с реальным состоянием порта (см. T078)
- [ ] T087 [P] [NEW-GAP-US] Провести `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` после всех изменений
- [ ] T088 [P] [NEW-GAP-US] Дымовый тест: `--scene default --snap` производит PNG с реальным окном и контентом

---

## Dependencies & Execution Order

### Приоритет выполнения

1. **Phase 0 (Gap Foundation)**: T031–T033 — без зависимостей, может начаться сразу
2. **Phase 1 (NEW-GAP-US-1, P1)**: T034–T039 — зависит от Phase 0; вкладка "Updates" (без трея/уведомлений)
3. **Phase 2 (NEW-GAP-US-2, P1)**: T045–T051 — зависит от Phase 0; может параллелиться с Phase 1
4. **Phase 3 (NEW-GAP-US-3, P1)**: T052–T059 — зависит от Phase 0
5. **Phase 4 (NEW-GAP-US-4, P2)**: T060–T068 — зависит от Phase 1 (UI инфраструктура)
6. **Phase 5 (NEW-GAP-US-5, P2)**: T069–T072 — может выполняться параллельно с любыми фазами
7. **Phase 6 (NEW-GAP-US-6, P3)**: T073–T078 — зависит от наличия Windows SDK/PFX; не блокирует функционал
8. **Phase 7 (NEW-GAP-US-7, P3, Last)**: T079–T085 — **последний приоритет**; TrayService + NotificationService не блокируют MVP

### Parallel Opportunities

- T031–T033 (Foundation) — параллельно
- T034–T039 (US-1) и T045–T051 (US-2) — параллельно после Foundation
- T052–T059 (US-3) — параллельно с US-1 и US-2
- T069–T072 (US-5) — параллельно с любой фазой
- T079–T085 (US-7, трей/уведомления) — только после всех остальных фаз

### Notes

- [P] задачи = разные файлы, нет зависимостей
- [Story] метка связывает задачу с конкретной пользовательской историей для трассируемости
- Каждая пользовательская история должна быть независимо завершима и тестируема
- Тесты пишутся ДО реализации и должны падать (Red-Green-Refactor)
- Коммит после каждой задачи или логической группы
- Останавливаться на чекпоинте для независимой валидации истории
- Не конфликтует с существующими `specs/001-parity-csharp/tasks.md` (T001–T030); новые задачи начинаются с T031
