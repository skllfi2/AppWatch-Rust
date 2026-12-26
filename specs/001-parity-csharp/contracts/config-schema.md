# Контракт: схема `config.json` и путей

**Feature**: `001-parity-csharp`

## 1. Расположение

| Режим | Путь |
|---|---|
| Обычный | `%AppData%\AppWatch\config.json` |
| Portable | `<exe-dir>\Data\Config\config.json` при наличии `<exe-dir>\portable.flag` |
| Данные | `%LocalAppData%\AppWatchData\` / `<exe-dir>\Data\` |
| Приложения | `<DataRoot>\Apps` |
| Версии | `<DataRoot>\Versions` |
| Логи | `<DataRoot>\logs` |
| История / журнал | `<DataRoot>\history.json` / `<DataRoot>\journal.json` |
| Legacy (миграция) | `%LocalAppData%\AppWatch\Apps` |

## 2. Поля `AppConfig`

Соответствуют `rust/appwatch-core/src/models.rs::AppConfig` (сверить с оригиналом `AppConfig.cs`). Обязательные значения по умолчанию:

- `schema_version`: текущая версия схемы;
- `language`: `"ru"` (оригинальный дефолт) / `"en"`;
- `theme`: `System`;
- `auto_check_enabled`: `true`, `auto_apply_updates`: `false`;
- `check_interval_hours`: `6`;
- `version_cache_count`: `3`;
- `show_onboarding`: `true`;
- `toast_notifications_enabled`: `true`;
- `download_mirrors`: список по умолчанию.

## 3. Правила совместимости

- Сериализация — через `serde` с дефолтами (`#[serde(default = ...)]`), чтобы старые/неполные файлы читались.
- Неизвестные поля игнорируются; отсутствующие заполняются дефолтами.
- Атомарная запись: временный файл в том же каталоге → rename; при ошибке — старый файл не теряется.
- Повреждённый JSON → `<config>.bak-<timestamp>` и создание конфига по умолчанию.
- `github_token` не пишется в открытом виде (DPAPI); при экспорте профиля исключается.
- `tracked_apps` дедуплицируются по регистронезависимому ключу (как `UpdateGate`).
- Миграция: при наличии legacy-каталогов и отсутствии новых — перенос/копирование согласно `AppPaths` оригинала, с записью в лог.

## 4. Проверка контракта

- Round-trip: `AppConfig` → JSON → `AppConfig` равен исходному.
- Загрузка конфига оригинала (пример из тестов/документации) не теряет поля.
- Portable-режим: при `portable.flag` `config.json` создаётся в `Data/Config`, а не в `%AppData%`.
