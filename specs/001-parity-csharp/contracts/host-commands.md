# Контракт: команды UI ↔ сервисы (host commands)

**Feature**: `001-parity-csharp`

Заменяет `MainViewModel` (59 `[RelayCommand]`) и `SettingsViewModel`. Все команды асинхронные, возвращают `Result`, публикуют события прогресса и обновляют `AppState`/`AppConfig`.

## 1. Команды приложений (TrackedApps)

| Команда | Параметры | Результат / побочный эффект |
|---|---|---|
| `apps.add` | `TrackedApp` (поля AddEditApp) | валидация, добавление в `config.tracked_apps`, сохранение |
| `apps.edit` | `key`, `TrackedApp` | обновление, сохранение |
| `apps.remove` | `key` | удаление из конфига (с опциональным uninstall) |
| `apps.check_one` | `key` | `UpdateCheckResult`, статус и `last_check_utc` обновляются |
| `apps.check_all` | — | параллельная проверка всех enabled; события `CheckProgress`; отмена |
| `apps.cancel_check` | — | остановка текущей проверки |
| `apps.update_one` | `key` | `UpdateEngine::apply`, запись в историю, обновление версии |
| `apps.update_all` | — | последовательное/параллельное применение доступных обновлений; `UpdateAllProgress` |
| `apps.stop_update_all` | — | отмена оставшихся |
| `apps.rollback` | `key`, `version` | откат через `VersionStore`, запись в историю |
| `apps.skip_version` | `key` | `skipped_version = available_version`, сохранение |
| `apps.pin_current` | `key` | `pinned_version = current_version`, сохранение |
| `apps.reset_rules` | `key` | сброс pinned/skipped и правил |
| `apps.install` | `CatalogEntry` / `key` | установка через `UpdateEngine::install`, запись в историю |
| `apps.uninstall` | `key` | `UpdateEngine::uninstall` |
| `apps.uninstall_external` | `registry_key` | удаление внешнего установленного приложения |
| `apps.launch` | `key` | `AppLauncher::launch` |
| `apps.shortcut_desktop` / `apps.shortcut_start_menu` | `key` | `ShortcutService` |
| `apps.scan_system` | — | `SystemScannerDialog` / `InstalledAppScanner`, список кандидатов |
| `apps.batch_import` | список путей/записей | массовое добавление |
| `apps.import_from_stars` | `username` | `GitHubStarsService`, предпросмотр и импорт |
| `apps.details` | `key` | открытие `AppDetailsDialog` (release notes, история, действия) |
| `apps.refresh_icon` / `apps.refresh_all_icons` | `key` / — | `IconExtractor`, обновление `avatar_url`/кэша |
| `apps.set_view_mode` | `Cards`/`Compact` | `state.view_mode` |
| `apps.set_filter` / `apps.search` / `apps.sort` / `apps.reset_filter` | фильтр/строка/поле | фильтрация списка |
| `apps.set_winget_package` / `apps.scan` / `apps.winget_search` / `apps.winget_select_all` / `apps.winget_deselect_all` / `apps.winget_update_selected` / `apps.winget_install` | — / `id` | WinGet-страница |
| `apps.set_package_tool_filter` / `apps.update_selected_tools` / `apps.install_package` | — / `tool` | Package Tools |
| `apps.history_filter` / `apps.history_search` / `apps.history_clear` | — | History |

## 2. Каталог

| Команда | Параметры | Результат |
|---|---|---|
| `catalog.install` | `entry_id` | `TrackedApp` создаётся и сохраняется |
| `catalog.add_to_catalog` / `catalog.remove_from_catalog` | запись/имя | пользовательский каталог |
| `catalog.add_source` / `catalog.remove_source` / `catalog.toggle_source` / `catalog.refresh_source` | имя, URL | источники в каталоге |
| `catalog.clear_my` | — | очистка пользовательского каталога |
| `catalog.search` / `catalog.category` | строка/категория | фильтрация каталога |

## 3. Настройки (Settings)

| Команда | Параметры | Результат |
|---|---|---|
| `settings.load` | — | значения из `AppConfig` |
| `settings.save` | `SettingsPatch` | валидация + сохранение в `config.json` |
| `settings.browse_portable_dir` / `settings.reset_portable_dir` | — | выбор/сброс `install_root` |
| `settings.export_apps` / `settings.import_apps` | путь | `ProfileManager` (без токена) |
| `settings.export_full_backup` / `settings.restore_full_backup` | путь | полный бэкап/восстановление |
| `settings.copy_apps_list` | — | копирование списка в буфер обмена |
| `settings.clean_temp_files` / `settings.clear_version_cache` | — | чистка `DataRoot`, размеры обновляются |
| `settings.refresh_icons_now` | — | массовое обновление иконок |
| `settings.test_notification` / `settings.test_sound` | — | тост/звук |
| `settings.self_update_check` / `settings.self_update_apply` | — | `SelfUpdateService` |
| `settings.open_data_folder` | — | открыть `DataRoot` в проводнике |
| `settings.copy_system_info` | — | About: копирование сведений о системе |
| `onboarding.complete` / `onboarding.skip` | — | `show_onboarding = false` + сохранение |

## 4. События состояния (UI ← сервисы)

- `CheckProgress { key, status, fraction }`
- `UpdateProgress { key, stage, fraction }` (Downloading → Verifying → Applying → HealthCheck → Done)
- `UpdateAllProgress { done, total, current_key }`
- `Toast { title, body, kind }` / `Sound { kind }`
- `ThemeChanged { theme }` / `LanguageChanged { lang }`
- `CatalogRefreshed { source, count }`

## 5. Инварианты

- Любая мутирующая команда → сохранение `AppConfig` (кроме временных UI-настроек: фильтр/поиск/вид).
- Длительные команды (`check_all`, `update_all`, `scan`, `self_update`) поддерживают отмену и не блокируют UI.
- Ошибки возвращаются как значение (для показа пользователю) и не приводят к panic.
- Токен PAT никогда не возвращается в UI в открытом виде (только маска/замена).
