# Data Model — Паритет с C# AppWatch

**Feature**: `001-parity-csharp` | **Date**: 2026-12-25

Сущности уже определены в `rust/appwatch-core/src/models.rs` и сверены с оригиналом; ниже — состав, связи и хранение.

## 1. Сущности

### AppConfig (глобальная конфигурация)
- `schema_version: i32` — версия схемы.
- `github_token: Option<String>` — PAT, при хранении шифруется DPAPI (Win32).
- `language: String` (`"ru"`/`"en"`), `theme: AppTheme` (System/Light/Dark).
- `auto_check_enabled`, `auto_apply_updates`, `check_interval_hours`, `health_check_seconds`, `default_update_strategy`.
- `install_root: Option<String>` — корень установки portable-приложений.
- `tracked_apps: Vec<TrackedApp>`.
- `background_check_next_run_utc`, `catalog_check_next_run_utc`, `last_check_utc`.
- `download_mirrors: Vec<String>`, `version_cache_count`, `show_onboarding`.
- `toast_notifications_enabled`, `sound_effects_enabled`, `auto_refresh_icons`.

**Хранение**: `%AppData%\AppWatch\config.json` (или `<portable>\Data\Config\config.json`); атомарная запись tmp+rename, backup при повреждении.

### TrackedApp (отслеживаемое приложение)
- Идентификация: `name`, `repo_owner`, `repo_name` (или `feed_url`/`external` для не-GitHub), `description`, `avatar_url`.
- Источник: `AppSourceOrigin` (GitHub/GitLab/GitVerse/Feed/WinGet/External/PackageTool/LocalInPlace), `update_kind` (PortableZip/Installer/...), `update_strategy`.
- Установка: `install_directory`, `executable_name`, `process_name`, `registry_key_name`, `winget_package_id`.
- Версии: `current_version`, `version_exe_name`, `version_file_path`, `version_file_regex`, `auto_detect_version`, `pinned_version`, `skipped_version`.
- Правила: `launch_after_update`, `auto_apply_consent`, `allow_unsigned_installer`, `ignore_pre_releases`, `asset_extension_priority`, `enabled`.
- Состояние: `last_check_status`, `last_check_utc`, `consecutive_error_count`.
- `AppCategory` (Utility/Development/Media/Network/Productivity/Security/...).

**Связи**: `TrackedApp` 1—* `UpdateHistoryEntry`; 0—1 `PendingUpdate`.

### ReleaseInfo / ReleaseAsset
- `ReleaseInfo`: `tag_name`, `is_prerelease`, `published_at`, `assets: Vec<ReleaseAsset>`, `body`.
- `ReleaseAsset`: `name`, `download_url`, `size`, `digest_sha256`.

### UpdateCheckResult
- `status: UpdateStatus` (UpToDate/UpdateAvailable/Pinned/NoMatchingAsset/Disabled/Error), `current_version`, `available_version`, `selected_asset: Option<ReleaseAsset>`, `strategy`, `release_info`, `error_message`.

### UpdateHistoryEntry
- `app_name`, `repo`, `from_version`, `to_version`, `strategy`, `status` (Success/Error/Cancelled), `error_message`, `timestamp_utc`.

**Хранение**: `UpdateHistoryStore` в `DataRoot/history.json` (новый модуль; аналог `UpdateHistoryStore` оригинала).

### PendingUpdate / UpdateJournal
- `app_key`, `stage` (Downloading/Verifying/Applying/HealthCheck), `from_version`, `to_version`, `started_utc`, `backup_path`.

**Хранение**: `UpdateJournalStore` в `DataRoot/journal.json`; при старте — восстановление/пометка прерванных операций.

### CatalogEntry / CatalogSource
- `CatalogEntry`: `name`, `repo_owner`, `repo_name`, `update_kind`, `executable_name`, `process_name`, `asset_extension_priority`, `ignore_pre_releases`, `description`, `category` (как в `catalog.json` оригинала, 16 записей).
- `CatalogSource`: `name`, `url`, `enabled`, `last_fetched_utc`, кэш записей.

### WingetUpgrade / PackageToolItem
- `WingetUpgrade`: `name`, `id`, `current_version`, `available_version`, `source`.
- `PackageToolItem`: `tool` (Scoop/Choco), `name`, `current_version`, `available_version`, `is_global`.

### LocalizedString
- Ключ → строка; словари `en` и `ru` по 516 ключей; fallback на `en`.

## 2. Пути и хранилище (AppPaths)

| Назначение | Обычный режим | Portable (`portable.flag` рядом с exe) |
|---|---|---|
| Конфиг | `%AppData%\AppWatch\config.json` | `<exe>\Data\Config\config.json` |
| Данные | `%LocalAppData%\AppWatchData\` | `<exe>\Data\` |
| Приложения | `DataRoot\Apps` | `<exe>\Data\Apps` |
| Версии | `DataRoot\Versions` | `<exe>\Data\Versions` |
| Логи | `DataRoot\logs` | `<exe>\Data\logs` |
| История/журнал | `DataRoot\history.json`, `DataRoot\journal.json` | `<exe>\Data\...` |
| Legacy-пути | `%LocalAppData%\AppWatch\Apps` (миграция) | — |

## 3. Правила валидации / инварианты

- `tracked_apps`: ключ приложения — регистронезависимый (`update_gate`), дубликаты при импорте дедуплицируются.
- `config.json`: неизвестные поля игнорируются; отсутствующие — дефолты; повреждённый JSON → backup + дефолтный конфиг.
- Токен никогда не попадает в экспорт профиля и логи.
- `pinned_version`/`skipped_version` исключают автообновление до этой версии.
- `allow_unsigned_installer=false` блокирует установщики без валидной подписи.
