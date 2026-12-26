# Diff vs C# — фактическое сравнение порта AppWatch (Rust + Rune) с оригиналом

**Дата сверки:** 2026-12-25
**Оригинал:** `github.com/skllfi2/AppWatch`, ветка `master` (push от 2026-12-21), C# / .NET 11 (`net11.0-windows10.0.26100.0`) / WinUI 3 / WindowsAppSDK 2.5.1 / MVVM CommunityToolkit / Velopack / Serilog.
**Порт:** Rust 2024, Rune `591bc516d500b169855c176a50eab40f38c11dec`, 4 крейта (`appwatch-core`, `appwatch-infra`, `appwatch-platform`, `appwatch-ui`).

Метод: исходники оригинала скачаны в `%TEMP%\appwatch_orig\AppWatch-master` и сверены построчно по файлам, XAML, csproj, тестам и CI; порт сверен по исходникам `rust/**`.

Обозначения:

- **✅ Паритет** — поведение/состав совпадают
- **⚠️ Частично / эквивалент** — есть, но упрощено либо реализовано иначе
- **❌ Отсутствует** — в порте нет

> Предыдущая версия этого документа заявляла «~97% / 100% по всем слоям». Это не соответствует действительности: запущенное приложение — работающая Rune-оболочка, но она **не подключена** к `appwatch-infra`/`appwatch-platform` (в `appwatch-ui/Cargo.toml` только `appwatch-core`, `rune`, `serde`, `serde_json`, `tokio`), данные демонстрационные, настройки не сохраняются.

---

## 1. Сводка

| Параметр | Оригинал (C#) | Порт (Rust) | Статус |
|---|---|---|---|
| Строк кода | Core 3 475 + Infra 4 401 + App 10 800 C# (без XAML) = 18 676; тесты 5 097 | Core 2 327 + Infra 2 633 + Platform 1 105 + UI 1 385 = 7 450 (включая тесты) | ⚠️ ~40% объёма |
| Архитектура | 3 слоя + `src/native/appwatch-native` (Rust-хелпер: PE-анализ, file ops, Restart Manager) + DI-хост | 4 крейта; `appwatch-native` отсутствует; UI не связан с infra/platform | ⚠️ |
| Навигация | 7 вкладок (Apps, Updates, WinGet, Package Tools, History, Settings, About) + CatalogPage | 5 пунктов (Apps, Catalog, WinGet, Settings, About); About открывает AppDetails | ❌ |
| Локализация | 516 ключей в `en.json` и 516 в `ru.json`, переключение на лету | `localization.rs` (~126 строк, 2 языка, ~55 строк), **нигде не используется**; UI захардкожен на английском | ❌ ~10% |
| Тесты | 64 файла, 338 `[Fact]` + 29 `[Theory]` / 167 `[InlineData]` ≈ 505 кейсов | 120 тестов (core 57+3, infra 42, platform 18), UI — 0 | ❌ ~24% |
| CI/CD | restore → build → test → publish → `vpk pack` (Velopack) → SHA256 → GitHub Release по `v*` | `cargo check/test/clippy/fmt` + `rune bundle`; релизов по тегам нет | ⚠️ |
| Дистрибуция | `Setup.exe` (Velopack, дельта-автообновление), `Portable.zip`, WinGet, win-x86/x64/arm64 | только `win-zip` x64 (14.47 MB); MSIX не собирается (`makeappx` нет), подпись не настроена, автообновления приложения нет | ❌ |
| **Итоговое соответствие** | — | — | **~25–30%** |

---

## 2. Domain Layer (`appwatch-core`)

### 2.1 Есть в порте (сверено с оригиналом)

| C# Компонент | Rust Эквивалент | Статус | Комментарий |
|---|---|---|---|
| `TrackedApp` | `models::TrackedApp` | ✅ | Поля и дефолты сверены, совпадают практически 1:1 |
| `AppConfig` | `models::AppConfig` | ✅ | Все поля и дефолты; DPAPI encrypt/decrypt токена |
| `ReleaseInfo`, `ReleaseAsset` | `models::{ReleaseInfo, ReleaseAsset}` | ✅ | tag_name, is_prerelease, published_at, assets, body / name, download_url, size, digest_sha256 |
| `UpdateKind`, `UpdateStrategy`, `UpdateStatus` | `models::*` | ✅ | Auto, BuiltInUpdater, SilentInstaller, PortableReplace, Winget, ExternalLauncher, Manual; статусы совпадают |
| `AppSourceOrigin`, `AppCategory`, `SystemArchitecture`, `AppTheme` | `models::*` | ✅ | |
| `UpdateCheckResult`, `UpdateHistoryEntry` | `models::*` | ✅ | |
| `UpdateDecisionEngine` | `decision_engine::evaluate/determine_strategy/get_asset_priority` | ✅ | Версии, asset selection, quarantine, регистронезависимый ключ |
| `UpdatePolicy` | `policy::should_auto_apply` | ✅ | Глобальный флаг + enabled + consent + launch_after |
| `UpdateGate` | `gate::UpdateGate` | ✅ | try_acquire/release, защита от double-acquire |
| `InstallerTrustPolicy` | `trust_policy::InstallerTrustPolicy` | ✅ | can_run по уровням доверия |
| `VersionParser` | `version_parser::VersionParser` | ✅ | try_parse, is_newer, prerelease/build |
| `ChecksumParser` | `checksum_parser::*` | ✅ | GNU/BSD/single hash, поиск в теле релиза |
| `MarkdownCleaner` | `markdown_cleaner::to_readable_text` | ✅ | Заголовки, ссылки, изображения, HTML, entities |
| `AssetContent` | `asset_content::*` | ✅ | archive / single executable |
| `ProfileManager` | `profile_manager::ProfileManager` | ✅ | export/import, дедупликация, исключение секретов |

### 2.2 Отсутствует в порте (есть в оригинале)

- `Preflight`, `UpdateHealthCheck`, `UpdateErrorHints`, `RepositoryBlacklistFilter`, `ShimService`, `StarsImportHeuristics`, `SystemAdoptionScanner`, `PathMacroResolver`, `AppPaths`
- `BackgroundCheckOrder`, `CheckSchedule`, `CatalogMerger`, `CatalogSearch`, `ConsoleToolRunner`, `VersionArchive`, `VirusTotalClient`
- `ShortcutService`, `ArchitectureDetector`, `NativeSystemBridge`, PE-анализатор и Restart Manager (в оригинале — `src/native/appwatch-native`)

**Итог Core:** ~16 из ~35 модулей — **~45–50%**.

---

## 3. Infrastructure и Platform

### 3.1 Что есть в порте

| Компонент | Rust | Статус | Комментарий |
|---|---|---|---|
| `FileStore` | `file_store::FileStore` | ✅ | SHA-256, zip/single extraction, path traversal, safe replace, rollback/backup |
| `VersionStore` | `version_store::VersionStore` | ✅ | archive/list/rollback/prune; версия хранит бэкапы для отката |
| `UpdateHistoryStore` | `update_history_store::UpdateHistoryStore` | ✅ | история обновлений в `history.json`, до 500 записей |
| `UpdateJournalStore` | `update_journal_store::UpdateJournalStore` | ✅ | журнал незавершённых операций в `journal.json`, стадии Downloading→Done |
| `GitHubApiClient` | `github_client::GitHubClient` | ⚠️ | releases, ETag, retry, resume, mirror rotation, rate-limit; только GitHub |
| `GitLabApiClient` | `sources::gitlab::GitLabClient` | ⚠️ | GitLab releases API; только GitLab |
| `GitVerseApiClient` | `sources::gitverse::GitVerseClient` | ⚠️ | GitVerse (Gitee) releases API; только GitVerse |
| `FeedWebReleaseClient` | `sources::feed::FeedClient` | ⚠️ | Универсальный веб/фид источник релизов |
| `UpdateSourceRegistry` | `update_sources::UpdateSourceRegistry` | ✅ | Реестр провайдеров источников обновлений |
| `WingetService` | `winget::WingetService` | ⚠️ | get_upgrades/upgrade/search/install/uninstall; парсер упрощён (split по пробелам) |
| `JsonConfigStore` | `config_store::JsonConfigStore` | ✅ | атомарная запись, backup повреждённого JSON, dedupe |
| `CatalogService` | `catalog::CatalogService` | ⚠️ | базовый: seed/user/remote merge, кэш, вкл/выкл источников; 16 реальных записей оригинала не встроены |
| `BackgroundMonitor` | `background_monitor::BackgroundMonitor` | ⚠️ | базовый scheduled-check, без порядка проверок/каталога |
| `UpdateEngine` | `update_engine::UpdateEngine` | ⚠️ | все 5 стратегий (PortableReplace, Winget, BuiltInUpdater, SilentInstaller, ExternalLauncher), install/uninstall, process-aware stop/start, health check + rollback; журнал/история через `UpdateHistoryStore`/`UpdateJournalStore` |
| `SelfUpdateService` | `self_update::SelfUpdateService` | ❌ | заготовка/заглушка |
| Platform: `ProcessService` | `platform::process` | ✅ | ToolHelp32 |
| Platform: `ElevationService` | `platform::elevation` | ✅ | OpenProcessToken / ShellExecuteW |
| Platform: `AutostartService` | `platform::autostart` | ✅ | HKCU\Run через Win32 Registry |
| Platform: `AppLauncher` | `platform::launcher` | ✅ | `Command` / CreateProcessW |
| Platform: `InstallerTrustService` | `platform::trust` | ✅ | WinVerifyTrust напрямую (без PowerShell) |
| Platform: `TrayService` | `platform::tray` | ⚠️ | Shell_NotifyIconW, но не подключён к UI |
| Platform: `ToastService` | `platform::notifications` | ⚠️ | balloon через Shell_NotifyIconW вместо WinRT Toast; не подключён |
| Platform: `SoundService` | `platform::sound` | ✅ | заглушка |
| Platform: `SingleInstance` | `platform::single_instance` | ✅ | именованный мьютекс |
| Platform: `IconExtractor` | `platform::icons` | ✅ | заглушка |
| Platform: `ThemeService` | `platform::theme` | ✅ | заглушка |
| Platform: `ShortcutService` | `platform::shortcuts` | ✅ | заглушка |
| Platform: `DialogService` | `platform::dialog_service` | ✅ | заглушка |
| Platform: `NativeSystemBridge` | `platform::native_bridge` | ✅ | заглушка |

### 3.2 Чего нет или не сделано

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
| MainWindow: 7 вкладок, кастомный TitleBar, Mica, ProgressBar | `views::main_view`: 7 пунктов (Apps, Catalog, WinGet, Settings, Package Tools, History, About), без иконок/Mica/прогресса | ⚠️ |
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
| Подключение | Все страницы через `Loc.*` / x:Bind, переключение на лету | Все view используют `s.t("key")`; `AppState::localization` с горячим переключением |
| Fallback | — | Ключ selbst, затем English |

---

## 6. Безопасность и данные

| Принцип | Оригинал | Порт | Статус |
|---|---|---|---|
| SHA-256 проверка | да | `FileStore` / `ChecksumParser`, вызывается в engine | ✅ |
| Authenticode | WinVerifyTrust (P/Invoke) | PowerShell `Get-AuthenticodeSignature` (platform, не подключено) | ⚠️ |
| DPAPI для PAT | `ProtectedData` | PowerShell `ProtectedData` в `models` | ⚠️ |
| Path traversal | защита в FileStore/распаковке | есть в `file_store.rs` | ✅ |
| Rollback / бэкап версий | VersionStore + health check + журнал + pending update | `VersionStore` + health-check callback; журнала/pending нет | ⚠️ |
| Security by default | auto-apply off, consent per-app, карантин релизов, blacklist, trust policy | модели + `should_auto_apply`/`trust_policy`; карантин/blacklist/preflight не портированы | ⚠️ |
| VirusTotal | есть | ❌ | ❌ |
| Portable mode / миграция данных | есть (`portable.flag`, legacy paths) | ❌ | ❌ |

---

## 7. Тесты

| | Оригинал (C#) | Порт (Rust) |
|---|---|---|
| Файлы | 64 | 4 крейта (тесты в `src`) |
| Кейсы | 338 `[Fact]` + 29 `[Theory]` / 167 `[InlineData]` ≈ 505 | 120: core 57 + integration 3 + infra 42 + platform 18; UI 0 |
| Строк тестов | 5 097 | — |
| UI-тесты | — | headless `--scene/--snap` вручную (5 сцен) |

---

## 8. Сборка, CI, дистрибуция

| | Оригинал | Порт |
|---|---|---|
| Платформы | win-x86 / x64 / arm64 | x64 |
| Пакеты | `Setup.exe` (Velopack, delta-автообновление), `Portable.zip`, WinGet | `dist/appwatch-ui-windows-x86_64.zip` (14.47 MB, sha256 в bundle.json) |
| MSIX / подпись | `vpk pack` | `scripts/sign.ps1` есть, PFX/signtool нет; `makeappx` отсутствует — MSIX не собирается |
| Автообновление приложения | Velopack | отсутствует (self-update — заглушка) |
| CI | GitHub Actions: restore/build/test/publish/vpk pack/Release по тегам | `.github/workflows/ci.yml`: check, test, clippy, fmt, `rune bundle` |
| Проверки | — | `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` — 0 предупреждений |

---

## 9. Что в порте есть сверх оригинала

- Рантайм Rune и headless-снапшоты (`--snap`, `--scene`), которых в C#-версии нет.
- 6 JS-плагинов (`add-edit-app`, `batch-import`, `system-scanner`, `settings-*`) + `contract.json` — **декларативные заглушки** (Lane A bridge): Rune-хост их не загружает, `appwatch.host` не зарегистрирован.
- Свои документы `SPEC.md`, `CONSTITUTION.md`, `PLAN.md`, `TASKS.md`, `docs/*`, `.specify/*`.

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

### Приоритеты доведения до паритета

1. **P1** — подключить UI к `AppConfig` / `JsonConfigStore` / `AppPaths`, реальные данные вместо моков.
2. **P1** — `UpdateEngine`: все 5 стратегий, install/uninstall, process-aware перезапуск, health check, журнал/pending, rollback.
3. **P2** — источники обновлений (GitHub/GitLab/GitVerse/Feed/WinGet/PackageTools/External), `AssetSelector`, `VersionDetector`, `WingetOutputParser`.
4. **P2** — страницы Updates / PackageTools / History / About + диалоги, поиск/фильтры/сортировка, реальный каталог (16 записей).
5. **P2** — локализация `en.json` / `ru.json` целиком (516 + 516) с переключением на лету.
6. **P3** — platform: трей, тосты, звуки, автозапуск, single instance, иконки, темы, ярлыки, сканер установленных приложений.
7. **P3** — безопасность: WinVerifyTrust/DPAPI напрямую, карантин, blacklist, preflight, VirusTotal, portable mode.
8. **P3** — тесты до ~500+ кейсов, CI-релизы, MSIX/подпись/автообновление, README.ru, CHANGELOG.

План достижения паритета оформлен в spec-kit: `specs/001-parity-csharp/`.
