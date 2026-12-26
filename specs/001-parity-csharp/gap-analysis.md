# Gap Analysis: C# AppWatch (оригинал) vs Rust + Rune порт

**Feature Branch**: `001-parity-csharp`  
**Date**: 2026-12-25  
**Status**: Draft  
**Input**: Сравнение по спецификациям `specs/001-parity-csharp/` и текущему коду в `rust/`.

---

## 1. Общий вердикт

| Категория | Готовность |
|-----------|------------|
| Data model (`AppConfig`, `TrackedApp`, `UpdateStatus`, `UpdateHistoryEntry`) | ✅ 100% (1:1 с оригиналом) |
| Host-команды (`HostCommand`) | ⚠️ ~90% (отсутствуют 4 команды) |
| UI вкладки (shell navigation) | ❌ 6/7 — отсутствует вкладка "Updates" |
| Диалоги (AddEditApp, AppDetails, BatchImport, ImportFromStars, Onboarding, RollbackVersion, SelfUpdate, SystemScanner) | ⚠️ ~50% — 4 из 8 являются заглушками или отсутствуют |
| Platform services | ⚠️ Частично — отсутствуют `TrayService` и `NotificationService` (последний приоритет, см. раздел 4) |
| Background monitor + journal | ⚠️ Монитор ✅, История ✅, Журнал pending (`journal.json`) ❌, Прогресс-события ❌ |
| Локализация (en/ru) | ❌ ~300 ключей вместо 516+ |
| Self-update | ⚠️ Check ✅, Apply ❌ заглушка |
| Упаковка/подпись (MSIX, CI) | ❌ Нет `makeappx`/PFX, только `win-zip` |

**Функциональное соответствие оригиналу: примерно 55–65%.**

---

## 2. Отсутствующие или неполные компоненты (детали)

### 2.1 UI — Вкладки (Tabs)

Спецификация US4 требует 7 вкладок: Apps, Updates, WinGet, Package Tools, History, Settings, About.

| # | Вкладка | Статус | Примечание |
|---|---------|--------|------------|
| 0 | Apps (tracked apps) | ✅ | Реализовано |
| 1 | **Updates** | ❌ **Отсутствует полностью** | В оригинале отдельная страница со списком доступных обновлений, Quick Check, Update All, Stop |
| 2 | WinGet | ✅ | Реализовано |
| 3 | Settings | ✅ | Реализовано |
| 4 | Package Tools | ✅ | Реализовано |
| 5 | History | ✅ | Реализовано |
| 6 | About | ✅ | Реализовано |

Дополнительно добавлена вкладка 7 "App Details" (в оригинале — диалог, не вкладка), что не Konflктует, но заменяет логику.

### 2.2 Диалоги (Dialogs)

Спецификация требует 8 диалогов.

| Диалог | Статус | Примечание |
|--------|--------|------------|
| AddEditApp | ✅ | Работает через `dialogs.rs` |
| AppDetails | ✅ (как вкладка + диалог) | Сделан полноценный просмотр; диалог из dialogs.rs теперь диспатчит `AppDetails { key }` |
| BatchImport | ✅ | Теперь реальный диалог файлов через `IFileOpenDialog` |
| ImportFromStars | ✅ | Реальный GitHub API (`get_starred_async`), импорт starred репозиториев как tracked apps |
| Onboarding | ⚠️ Частично | Только переключатель в Settings, нет отдельного мастера приветствия |
| RollbackVersion | ✅ | Диалог диспатчит `RollbackApp { key, version }` для выбранного приложения |
| SelfUpdate | ✅ | Check + Apply реализованы (`SelfUpdateService::apply_update` через `spawn_async`) |
| SystemScanner | ✅ | Реальное сканирование реестра Windows (HKLM/HKCU uninstall keys) |

### 2.3 Host-команды (реализовано)

Все previously missing команды теперь реализованы:

| Команда (spec) | Статус | Реализация |
|----------------|--------|------------|
| `apps.uninstall_external` | ✅ | `UninstallExternal { registry_key }` в `HostCommand` + dispatch в `lib.rs` |
| `apps.set_winget_package` | ✅ | `SetWingetPackage { key, package_id }` в `HostCommand` + dispatch |
| `catalog.add_to_catalog` | ✅ | `CatalogAddToCatalog { ... }` в `HostCommand` + dispatch |
| `catalog.remove_from_catalog` | ✅ | `CatalogRemoveFromCatalog { entry_id }` в `HostCommand` + dispatch |
| `apps.refresh_icon` (per-app) | ✅ | `RefreshIcon { key }` в `HostCommand` + dispatch через `IconExtractor` |

### 2.4 Platform Services

| Сервис | Оригинал | Порт | Статус |
|--------|----------|------|--------|
| `AutostartService` (HKCU\Run) | ✅ | ✅ | Реальный |
| `ThemeService` (`AppsUseLightTheme`) | ✅ | ✅ | Реальный |
| `ShortcutService` (`IShellLinkW`) | ✅ | ✅ | Реальный (COM) |
| `SoundService` (`PlaySoundW`) | ✅ | ✅ | Реальный (winmm) |
| `DialogService` (`IFileOpenDialog`) | ✅ | ✅ | Реальный (COM) |
| `IconExtractor` (`ExtractIconExW`) | ✅ | ✅ | Реальный (с кэшем) |
| `TrayService` (иконка в трее + меню) | ✅ | ✅ | Реализован (`appwatch-platform/src/tray.rs` + `lib.rs` `AppServices`) |
| `NotificationService` (тосты) | ✅ | ✅ | Реализован (`appwatch-platform/src/notifications.rs` + `lib.rs` `AppServices`) |
| `SystemScanner` (регистр Windows) | ✅ | ✅ | Реализован (`appwatch-platform/src/system_scanner.rs`) |
| `InstallerTrustService` (WinVerifyTrust) | ✅ | ⚠️ Частично | Есть в коде, не используется в полной мере |

### 2.5 Background Monitor & Journal

| Компонент | Оригинал | Порт | Статус |
|-----------|----------|------|--------|
| `BackgroundMonitor` (периодическая проверка) | ✅ | ✅ | Запускается при старте, события на UI-поток |
| `UpdateHistoryStore` (`history.json`) | ✅ | ✅ | Реализовано |
| `UpdateJournalStore` / `PendingUpdate` (`journal.json`) | ✅ | ✅ | Реализовано (Phase 2) |
| Прогресс-события (`CheckProgress`, `UpdateProgress`, `UpdateAllProgress`) | ✅ | ✅ | `UpdateProgress` в `AppState`, `GetUpdateProgress` команда (Phase 2) |
| События (`Toast`, `Sound`, `ThemeChanged`, `LanguageChanged`, `CatalogRefreshed`) | ✅ | ❌ | Нет системы событий UI |

### 2.6 Self-Update

| Функция | Оригинал | Порт | Статус |
|---------|----------|------|--------|
| Проверка обновления самого AppWatch | ✅ | ✅ | `SettingsSelfUpdateCheck` |
| Применение обновления (загрузка/установка) | ✅ | ✅ | `SettingsSelfUpdateApply` через `SelfUpdateService::apply_update` |

### 2.7 Локализация (i18n)

| Метрика | Оригинал | Порт | Дефицит |
|---------|----------|------|---------|
| Ключей en | 516+ | ~300 | ~216+ отсутствуют |
| Ключей ru | 516+ | ~300 | ~216+ отсутствуют |
| Горячее переключение | ✅ | ✅ | — |
| Fallback на en | ✅ | ✅ | — |

### 2.8 Упаковка иリリース

| Компонент | Оригинал | Порт | Статус |
|-----------|----------|------|--------|
| MSIX пакет | Планировалось | ❌ | Нет `makeappx` (Windows SDK) |
| Кодовая подпись | Планировалось | ❌ | Нет PFX / `signtool.exe` |
| Релизный CI | Планировалось | ❌ | Нет workflow |
| Дистрибутив | zip + MSIX | ✅ win-zip только | ~14.47 МБ |

---

## 3. Missing Requirements (FR)

Согласно `specs/001-parity-csharp/checklists/requirements.md` (FR-001:FR-044), следующие требования не покрыты:

| FR-0xx | Вкладка "Updates" со списком обновлений, Quick Check, Update All, Stop | ❌ |
| FR-0xx | Журнал pending обновлений (`journal.json`) | ❌ |
| FR-0xx | Прогресс-события Check/Update/UpdateAll в UI | ❌ |
| FR-0xx | Деинсталляция внешних приложений по `registry_key` | ❌ |
| FR-0xx | Привязка WinGet package_id к tracked app | ❌ |
| FR-0xx | Реальный импорт из GitHub Stars | ❌ |
| FR-0xx | Реальный SystemScanner | ❌ |
| FR-0xx | Диалог RollbackVersion | ❌ |
| FR-0xx | Onboarding мастер | ❌ |
| FR-0xx | SelfUpdate apply | ❌ |
| FR-0xx | Полная локализация 516+ ключей en/ru | ❌ |
| FR-0xx | MSIX упаковка + подпись | ❌ |
| FR-0xx | Tray иконка с контекстным меню (показать/проверить обновления/автозапуск/выход) | ❌ **(последний приоритет)** |
| FR-0xx | Тост-уведомления о событиях обновления | ❌ **(последний приоритет)** |

---

## 4. Связь с существующими документами и эталонные паттерны

- `specs/001-parity-csharp/spec.md` — определяет US1-US7; gap analysis дополняет его, не заменяя.
- `specs/001-parity-csharp/plan.md` — existing implementation plan; этот gap-analysis не Konflктует с ним, а задаёт приоритет для закрытия пробелов.
- `specs/001-parity-csharp/tasks.md` — existing task list (T001–T030+); новые задачи из этого gap analysis должны добавляться с продолжением нумерации (T031+), чтобы не пересекаться.
- `docs/DIFF_VS_CSHARP.md` — устарела (25–30%, битая кодировка); этот документ является её актуальным заменой на момент написания.

### Эталонные паттерны Rune (фиксировано, не напоминать повторно)

**Источник**: https://github.com/anomalyco/opencode/tree/dev/packages/desktop

Все новые и перерабатываемые компоненты порта (bootstrap `main.rs`, `AppHandle` инъекция через `let handle = app.handle(); app = app.init(...)`, фоновая работа через `rune::task::spawn` + отдельный Tokio рантайм на задачу + `handle.update`, `text_input` с `.on_edit()`/`.on_input_change()`, scene registry через `AppSpec.scenes`) следуют паттернам этого репозитория (тот же автор, тот же Rune rev `591bc516d500b169855c176a50eab40f38c11dec`). Ссылка зафиксирована здесь, чтобы не напоминать повторно.

**Приоритет трея и уведомлений**: `TrayService` и `NotificationService` реализуются **в последнюю очередь** (после всех критических gaps: вкладка "Updates", журнал, прогресс, хост-команды, диалоги, локализация). Они не блокируют MVP и не входят в P1/P2.
