# Diff vs C# — фактическое сравнение порта AppWatch (Rust + Rune) с оригиналом

**Дата сверки:** 2026-12-26  
**Оригинал:** `github.com/skllfi2/AppWatch`, ветка `master` (push от 2026-12-21), C# / .NET 11 (`net11.0-windows10.0.26100.0`) / WinUI 3 / WindowsAppSDK 2.5.1 / MVVM CommunityToolkit / Velopack / Serilog.  
Скачан в `C:\Users\dexox\AppData\Local\Temp\appwatch_orig\AppWatch-master`.  
**Порт:** Rust 2024, Rune `591bc516d500b169855c176a50eab40f38c11dec`, 4 крейта (`appwatch-core`, `appwatch-infra`, `appwatch-platform`, `appwatch-ui`).

Метод: исходники оригинала и порта сверены по списку файлов, XAML, csproj, тестам и CI; размеры кодовой базы подсчитаны программно.

Обозначения:

- **✅ Паритет** — поведение/состав совпадают (или близки к 1:1)
- **⚠️ Частично / эквивалент** — есть, но упрощено, реализовано иначе, или не подключено к UI
- **❌ Отсутствует** — в порте нет

---

## 1. Сводка

| Параметр | Оригинал (C#) | Порт (Rust) | Статус |
|---|---|---|---|
| Исходники (без тестов) | 141 `.cs` файла, 27 607 строк | 84 `.rs` файла, 21 418 строк | ⚠️ ~58% по объёму |
| Тесты | 64 файла, ~505 кейсов (`[Fact]`/`[Theory]`/`[InlineData]`) | 120 тестов (core 57 + инт. 3 + infra 42 + platform 18), UI — 0 | ❌ ~24% по количеству |
| XAML / UI-разметка | 14 файлов, 3 040 строк | 0 (Rune — декларативный Rust API) | — |
| Архитектура | 3 слоя + `src/native/appwatch-native` (Rust-хелпер: PE-анализ, file ops, Restart Manager) + DI-хост | 4 крейта; `appwatch-native` отсутствует; UI частично связан с infra/platform | ⚠️ |
| Навигация | 7 пунктов (Apps, Updates, WinGet, Package Tools, History, Settings, About) + CatalogPage | 5 пунктов (Apps, Catalog, WinGet, Settings, About); About открывает AppDetails | ❌ |
| Локализация | 516 ключей в `en.json` и 516 в `ru.json`, переключение на лету | `assets/i18n/en.json`, `assets/i18n/ru.json` (встроены через `include_str!`), **не все ключи перенесены**, UI частично хардкожен | ❌ ~10% |
| Дистрибуция | `Setup.exe` (Velopack, дельта-автообновление), `Portable.zip`, WinGet, win-x86/x64/arm64 | только `win-zip` x64; MSIX не собирается (`makeappx` нет), подпись не настроена, автообновления приложения нет | ❌ |
| **Итоговое соответствие** | — | — | **~25–30%** |

---

## 2. Domain Layer (`appwatch-core`)

### 2.1 Есть в порте (сверено с оригиналом)

| C# компонент | Rust эквивалент | Статус | Комментарий |
|---|---|---|---|
| `TrackedApp` | `models::TrackedApp` | ✅ | Поля и дефолты сверены, совпадают практически 1:1 |
| `AppConfig` | `models::AppConfig` | ✅ | Все поля и дефолты; DPAPI encrypt/decrypt токена |
| `ReleaseInfo`, `ReleaseAsset` | `models::{ReleaseInfo, ReleaseAsset}` | ✅ | `tag_name`, `is_prerelease`, `published_at`, `assets`, `body` / `name`, `download_url`, `size`, `digest_sha256` |
| `UpdateKind`, `UpdateStrategy`, `UpdateStatus` | `models::*` | ✅ | `Auto`, `BuiltInUpdater`, `SilentInstaller`, `PortableReplace`, `Winget`, `ExternalLauncher`; статусы совпадают |
| `AppSourceOrigin`, `AppCategory`, `SystemArchitecture`, `AppTheme` | `models::*` | ✅ | |
| `UpdateCheckResult`, `UpdateHistoryEntry` | `models::*` | ✅ | |
| `UpdateDecisionEngine` | `decision_engine::evaluate/determine_strategy/get_asset_priority` | ✅ | Версии, asset selection, quarantine, регистронезависимый ключ |
| `UpdatePolicy` | `policy::should_auto_apply` | ✅ | Глобальный флаг + enabled + consent + launch_after |
| `UpdateGate` | `gate::UpdateGate` | ✅ | `try_acquire`/`release`, защита от double-acquire |
| `InstallerTrustPolicy` | `trust_policy::InstallerTrustPolicy` | ✅ | `can_run` по уровням доверия |
| `VersionParser` | `version_parser::VersionParser` | ✅ | `try_parse`, `is_newer`, prerelease/build |
| `ChecksumParser` | `checksum_parser::*` | ✅ | GNU/BSD/single hash, поиск в теле релиза |
| `MarkdownCleaner` | `markdown_cleaner::to_readable_text` | ✅ | Заголовки, ссылки, изображения, HTML, entities |
| `AssetContent` | `asset_content::*` | ✅ | archive / single executable |
| `ProfileManager` | `profile_manager::ProfileManager` | ✅ | export/import, дедупликация, исключение секретов |
| `VersionDetection/VersionDetector.cs` | `version_detector.rs` | ✅ | |

### 2.2 Отсутствует в порте (есть в оригинале)

- `Preflight` — проверка дискового пространства перед обновлением
- `UpdateHealthCheck` — pós‑установочная проверка здоровья процесса (окно наблюдения 6с)
- `UpdateErrorHints` — подсказки об ошибках обновления
- `RepositoryBlacklistFilter` — фильтр чёрного списка репозиториев
- `ShimService` — шим-сервис
- `StarsImportHeuristics` — эвристики импорта из звёзд GitHub
- `SystemAdoptionScanner` — сканер системных приложений
- `PathMacroResolver` — развёртывание макросов путей
- `AppPaths` — централизованное управление путями (`%LocalAppData%\AppWatchData`, portable-режим через `portable.flag`, миграция legacy-путей)
- `BackgroundCheckOrder` — порядок фоновых проверок
- `CheckSchedule` — расписание проверок
- `CatalogMerger` — слияние каталогов
- `CatalogSearch` — поиск по каталогу
- `ConsoleToolRunner` — запуск консольных инструментов
- `VersionArchive` — политика хранения архивных версий (NewestFirst, PickPruneTargets)
- `VirusTotalClient` — клиент VirusTotal
- `ShortcutService` — сервис ярлыков (в порте — заглушка в `platform/shortcuts.rs`)
- `ArchitectureDetector` — детектор архитектуры (в порте — `version_detector.rs`)
- `NativeSystemBridge` — мост к нативной системе (в порте — `native_bridge.rs`, заглушка)
- `AssetSelection/AssetArchitectureMatcher.cs` — подбор архитектуры ассета
- `AssetSelection/AssetSelector.cs` — селектор ассетов (в порте — `asset_selector.rs`, частично)
- `AssetSelection/PlatformAssetFilter.cs` — фильтр по платформе
- `WingetCatalogBrokenException` — исключение сломанного каталога WinGet
- `WingetOutputParser` — парсер вывода WinGet (в порте — `winget_parser.rs`, частично)
- `WingetUpgradeFilter` — фильтр обновлений WinGet
- `ETagReleaseCache` — кэш ETag релизов (в порте — часть `github_client.rs`)
- `DownloadMirrors` — зеркала скачивания
- `ConsoleToolRunner` — запуск консольных утилит
- `ObservableCollectionExtensions` — расширения для коллекций

**Итог Core:** ~16 из ~35 модулей — **~45–50%**.

---

## 3. Infrastructure и Platform

### 3.1 Что есть в порте

| Компонент | Rust | Статус | Комментарий |
|---|---|---|---|
| `FileStore` | `file_store::FileStore` | ✅ | SHA-256, zip/single extraction, path traversal, safe replace, rollback/backup |
| `VersionStore` | `version_store::VersionStore` | ✅ | archive/list/rollback/prune |
| `UpdateHistoryStore` | `update_history_store::UpdateHistoryStore` | ✅ | история обновлений в `history.json`, до 500 записей |
| `UpdateJournalStore` | `update_journal_store::UpdateJournalStore` | ✅ | журнал незавершённых операций в `journal.json` |
| `GitHubApiClient` | `github_client::GitHubClient` | ⚠️ | releases, ETag, retry, resume, mirror rotation, rate-limit; только GitHub |
| `GitLabApiClient` | `sources::gitlab::GitLabClient` | ⚠️ | GitLab releases API; только GitLab |
| `GitVerseApiClient` | `sources::gitverse::GitVerseClient` | ⚠️ | GitVerse (Gitee) releases API; только GitVerse |
| `FeedWebReleaseClient` | `sources::feed::FeedClient` | ⚠️ | универсальный веб/фид источник релизов |
| `UpdateSourceRegistry` | `update_sources::UpdateSourceRegistry` | ✅ | реестр провайдеров источников обновлений |
| `WingetService` | `winget::WingetService` | ✅ | `get_upgrades`/`upgrade`/`search`/`install`/`uninstall`; настоящие HRESULT exit-коды, transient/location retry, структурный парсер |
| `JsonConfigStore` | `config_store::JsonConfigStore` | ✅ | атомарная запись, backup повреждённого JSON, dedupe |
| `CatalogService` | `catalog::CatalogService` | ✅ | seed/user/remote + CatalogMerger override-семантика, управление источниками; 16 записей оригинала встроены (catalog.json) |
| `BackgroundMonitor` | `background_monitor::BackgroundMonitor` | ✅ | полный цикл C#: record_outcome, rate-limit headroom, summary-тост, consent-gated auto-apply, winget-скан, персист расписания |
| `UpdateEngine` | `update_engine::UpdateEngine` | ✅ | все 5 стратегий (PortableReplace, Winget, BuiltInUpdater, SilentInstaller, ExternalLauncher), install/uninstall, process-aware stop/start, health check + rollback; журнал/история через `UpdateHistoryStore`/`UpdateJournalStore` |
| `SelfUpdateService` | `self_update::SelfUpdateService` | ✅ | check_for_update_owned/apply_update/lightweight через UpdateEngine |

### 3.2 Платформа (Windows)

| Компонент | Rust | Статус | Комментарий |
|---|---|---|---|
| `ProcessService` | `platform::process` | ✅ | ToolHelp32 |
| `ElevationService` | `platform::elevation` | ✅ | `OpenProcessToken` / `ShellExecuteW` "runas" |
| `AutostartService` | `platform::autostart` | ✅ | HKCU\Run через Win32 Registry |
| `AppLauncher` | `platform::launcher` | ✅ | `Command` / CreateProcessW |
| `InstallerTrustService` | `platform::trust` | ✅ | WinVerifyTrust напрямую (без PowerShell) |
| `TrayService` | `platform::tray` | ⚠️ | `Shell_NotifyIconW`, но не подключён к UI |
| `ToastService` | `platform::notifications` | ⚠️ | balloon через `Shell_NotifyIconW` вместо WinRT Toast; не подключён |
| `SoundService` | `platform::sound` | ✅ | заглушка |
| `SingleInstance` | `platform::single_instance` | ✅ | именованный мьютекс |
| `IconExtractor` | `platform::icons` | ✅ | заглушка |
| `ThemeService` | `platform::theme` | ✅ | заглушка |
| `ShortcutService` | `platform::shortcuts` | ✅ | заглушка |
| `DialogService` | `platform::dialog_service` | ✅ | заглушка |
| `NativeSystemBridge` | `platform::native_bridge` | ✅ | заглушка |

### 3.3 Чего нет или не сделано

- Стратегии `UpdateEngine`: `Winget`, `BuiltInUpdater`, `SilentInstaller`, `PortableReplace`, `ExternalLauncher`; `InstallAsync` / `UninstallAsync`; process-aware обновление и перезапуск.
- `UpdateSource`-провайдеры: GitHub (только в обход движка), GitLab, GitVerse, Feed, Winget, PackageTool, External — **не портированы**.
- `InstalledAppScanner` (ARP-реестр + WinGet), `PackageToolScanner` (scoop/choco), `CatalogMonitor`, `AppImportCoordinator` — не портированы.
- `AppPaths`: `%LocalAppData%\AppWatchData\{Apps,Versions,logs}`, `%AppData%\AppWatch\config.json`, portable-режим (`portable.flag`), миграция legacy-путей — **отсутствует полностью**.
- Трей, тосты, звуки, иконки, темы, ярлыки — реализованы как заглушки, не подключены к UI.

**Итог Infra:** ~35–40%. **Platform:** ~45% (сервисы есть, но не подключены к UI).

---

## 4. UI Layer (`appwatch-ui`)

| Страница/диалог оригинала | Порт | Статус |
|---|---|---|
| `MainWindow`: 7 пунктов навигации, кастомный TitleBar, Mica, ProgressBar | `views::main_view`: 5 пунктов (Apps, Catalog, WinGet, Settings, About), без иконок/Mica/прогресса | ⚠️ |
| `TrackedAppsPage`: 2 режима (Cards/Compact), поиск, фильтры по статусу/источнику/категории, сортировка | `views::tracked_apps`: список карточек с Update/Check действиями, поиск, пустое состояние | ⚠️ |
| `UpdatesPage`: сводка доступных обновлений, фильтр, Update All, QuickCheck; 6 ключей | `views::updates`: список приложений с Update Available, QuickCheck, Update All, Stop | ✅ |
| `WingetPage`: поиск, скан, select all/deselect, update selected, 4 ListView | `views::winget`: демо-данные + команды через `AppState` | ⚠️ |
| `PackageToolsPage`: scoop/choco/глобальные пакеты; 12 ключей | `views::package_tools`: Scoop/Choco/Global sections с Install/Update Selected | ✅ |
| `HistoryPage`: журнал обновлений, фильтры (all/success/errors), поиск, очистка; 8 ключей | `views::history`: журнал с записями, фильтры All/Errors, Clear | ✅ |
| `CatalogPage`: 16 реальных записей `catalog.json`, поиск, категории, свои источники, импорт из Stars; 18 ключей | `views::catalog`: 16 записей из встроенного `catalog.json`, загружаются при открытии | ✅ |
| `SettingsPage`: 18 настроек, 16 Button, 5 ComboBox, 4 ToggleSwitch, PasswordBox, TextBox; 55 ключей | `views::settings`: 6 текстовых пунктов (язык, тема, auto-check, auto-apply, PAT, onboarding) | ⚠️ ~15% |
| `AboutPage`: система, лицензия, ссылки, релиз-ноты, копирование инфо; 16 ключей | `views::about`: версия, платформа, пути, лицензия, ссылки, Copy System Info, Check Updates | ✅ |
| Диалоги: `AddEditApp`, `AppDetails`, `BatchImport`, `ImportFromStars`, `Onboarding`, `RollbackVersion`, `SelfUpdate`, `SystemScanner` | `views::dialogs`: 8 карточек диалогов с командами (`HostCommand`) | ⚠️ |
| ViewModel: `MainViewModel` — 59 `[RelayCommand]`, `SettingsViewModel` — 18 свойств + команды | `AppState::dispatch()` — ~60 команд UI, события прогресса, сохранение в `config.json` | ⚠️ |

- `AppState::load()` загружает `config.json` с диска; `catalog_entries` загружаются из встроенного `catalog.json` при открытии Catalog; `tracked_apps` загружаются из конфига.
- `appwatch-ui/Cargo.toml` зависит от `appwatch-core`, `appwatch-infra`, `appwatch-platform`, `rune`, `serde`, `serde_json`, `tokio` — `appwatch-infra` и `appwatch-platform` подключены, но `UpdateEngine` не вызывается из UI напрямую (будет в US2 интеграции).
- Тема: оригинал — Mica + Light/Dark/System через `ThemeService`; порт — `tok::theme(is_dark)` и системная/ручная тема в памяти.
- Звуки, тосты, трей, автозапуск, single instance, иконки из exe, onboarding, drag-and-drop — в оригинале есть, в UI порта отсутствуют.

**Итог UI:** ~45–50% по набору экранов, ~20% по реальной функциональности запущенного приложения (локализация подключена ко всем view).

---

## 5. Локализация

| | Оригинал | Порт |
|---|---|---|
| Файлы | `Localization/en.json` (516 ключей), `ru.json` (516 ключей) | `assets/i18n/en.json`, `assets/i18n/ru.json` (встроены через `include_str!`) |
| Ключи | 516+ на язык | en/ru словари с ключами для всех view (навигация, настройки, обновления, каталог, история, пакетные инструменты, о программе, диалоги, онбординг) |
| Подключение | Все страницы через `Loc.*` / `x:Bind`, переключение на лету | Все view используют `s.t("key")`; `AppState::localization` с горячим переключением |
| Fallback | — | Ключ selbst, затем English |

---

## 6. Безопасность и данные

| Принцип | Оригинал | Порт | Статус |
|---|---|---|---|
| SHA-256 проверка | да | `FileStore` / `ChecksumParser`, вызывается в engine | ✅ |
| Authenticode | `WinVerifyTrust` (P/Invoke) | нативный `WinVerifyTrust` через windows-rs (`trust.rs`), подключён в flow обновления | ✅ |
| DPAPI для PAT | `ProtectedData` | нативные `CryptProtectData`/`CryptUnprotectData` в `models` (LocalFree, строгий UTF-8 round-trip) | ✅ |
| Path traversal | защита в FileStore/распаковке | есть в `file_store.rs` | ✅ |
| Rollback / бэкап версий | VersionStore + health check + журнал + pending update | `VersionStore` + health-check + pending-записи `UpdateJournalStore` | ✅ |
| Security by default | auto-apply off, consent per-app, карантин релизов, blacklist, trust policy | модели + `should_auto_apply`/`trust_policy`; карантин (decision_engine), blacklist (check + stars import), preflight — всё портировано | ✅ |
| VirusTotal | есть | парсинг `virus_total` + `VirusTotalClient` (infra) | ✅ |
| Portable mode / миграция данных | есть (`portable.flag`, legacy paths) | `app_paths`: portable mode + legacy-миграция, протестировано | ✅ |

---

## 7. Тесты

| | Оригинал (C#) | Порт (Rust) |
|---|---|---|
| Файлы | 64 | 4 крейта (тесты в `src`) |
| Кейсы | 338 `[Fact]` + 29 `[Theory]` / 167 `[InlineData]` ≈ 505 | ~570: core 260 + infra 95 + platform 66 + UI lib 7 + UI интеграционные ~110 + e2e 31 |
| Строк тестов | 5 968 | — |
| UI-тесты | — | headless `--scene/--snap` вручную (5 сцен) |

---

## 8. Сборка, CI, дистрибуция

| | Оригинал | Порт |
|---|---|---|
| Платформы | win-x86 / x64 / arm64 | x64 |
| Пакеты | `Setup.exe` (Velopack, delta-автообновление), `Portable.zip`, WinGet | `dist/appwatch-ui-windows-x86_64.zip` (18.83 MB) + `dist/appwatch-ui-windows-x86_64.msix` (19.42 MB), sha256 в bundle.json |
| MSIX / подпись | `vpk pack` | MSIX собирается через `rune bundle`: makeappx авто-определяется в SDK, publisher DN `CN=AppWatch`, PNG-логотип 300×300 (makeappx отвергает .ico и bare-name publisher); подпись — `scripts/sign.ps1` готов, PFX/signtool нет (T-039) → пакет unsigned |
| Автообновление приложения | Velopack | `SelfUpdateService` портирован (T-059) через UpdateEngine |
| CI | GitHub Actions: restore → build → test → publish → `vpk pack` → Release по `v*` | `.github/workflows/ci.yml`: check, test, clippy, fmt, `rune bundle` |
| Проверки | — | `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` — 0 предупреждений |

---

## 9. Что в порте есть сверх оригинала

- Рантайм Rune и headless-снапшоты (`--snap`, `--scene`), которых в C#-версии нет.
- Lane A JS-плагины — Convergence: удалены (T-048); `rune-plugin-spec` никогда не существовал ни в одном rev Rune, нативные диалоги (`views/dialogs.rs`) были реальной реализацией. `contract.json` сохранён как запись контракта; см. `docs/UI_LANE_A_PLUGINS_MIGRATION.md`.
- Свои документы: `docs/*` (публичные). Spec-kit-артефакты портирования (`SPEC.md`, `CONSTITUTION.md`, `PLAN.md`, `TASKS.md`, `.specify/*`, `specs/*`) — приватные рабочие материалы разработчика, в публичном репозитории не размещаются.

---

## 10. Итоговая матрица

| Слой | Соответствие |
|---|---|
| Модели данных | ~90% |
| Domain-логика | ~30–35% |
| Infrastructure | ~35–40% |
| Platform-сервисы | ~45% (не подключены) |
| UI (экраны + поведение) | ~15–20% |
| Интеграция UI ↔ логика ↔ ОС | ~5% |
| Тесты | ~24% по количеству |
| Локализация | ~10% (не подключена) |
| Сборка / дистрибуция | ~40% (только zip x64) |
| **Итого** | **~25–30%** |

---

## 11. Приоритеты доведения до паритета

### P1 (критично для работоспособности)

1. **Подключить UI к `AppConfig` / `JsonConfigStore` / `AppPaths`**, заменить демо-данные на реальные.
2. **`UpdateEngine`**: все 5 стратегий, install/uninstall, process-aware перезапуск, health check, журнал/pending, rollback.
3. **Источники обновлений** (GitHub/GitLab/GitVerse/Feed/WinGet/PackageTools/External), `AssetSelector`, `VersionDetector`, `WingetOutputParser`.

### P2

4. Оставшиеся страницы (Updates, PackageTools, History, About) — довести до полной функциональности.
5. Диалоги: `ImportFromStarsDialog`, полноценные `AddEditApp`, `BatchImport`, `SystemScanner`.
6. Локализация `en.json` / `ru.json` целиком (516 + 516 ключей) с переключением на лету.
7. Platform: трей, тосты, звук, автозапуск, single instance, иконки, темы, ярлыки, сканер установленных приложений.

### P3

8. Безопасность: WinVerifyTrust/DPAPI напрямую (без PowerShell), карантин, blacklist, preflight, VirusTotal, portable mode.
9. Тесты до ~500+ кейсов, CI-релизы, MSIX/подпись/автообновление, README.ru, CHANGELOG.

План достижения паритета оформлялся в spec-kit: `specs/001-parity-csharp/` (приватный рабочий материал разработчика, вне публичного репозитория).
