# Research — Паритет с C# AppWatch

**Date**: 2026-12-25 | **Feature**: `001-parity-csharp`

## 1. Источники и метод

- Оригинал: `https://github.com/skllfi2/AppWatch`, ветка `master`, push 2026-12-21; скачан архивом в `%TEMP%\appwatch_orig\AppWatch-master` и сверен по файлам.
- Порт: `rust/**`, `docs/DIFF_VS_CSHARP.md` (переписан по итогам аудита).
- Измерения: количество файлов/строк, `[Fact]`/`[Theory]`/`[InlineData]`, `[RelayCommand]`, контролы XAML, ключи локализации, список модулей.

## 2. Факты аудита (исходное состояние порта)

| Область | Оригинал | Порт | Вывод |
|---|---|---|---|
| Core | ~35 модулей, 3 475 строк | 10 модулей, 2 327 строк (вкл. тесты) | ~30–35% |
| Infra | 10+ сервисов + 7 источников, 4 401 строка | 10 модулей, 2 633 строки, только GitHub | ~35–40% |
| Platform / App services | 12 файлов в `AppWatch.App/Platform` + native-крейт | 7 модулей, 1 105 строк | ~45%, не подключены |
| UI | 17 view-файлов, 7 вкладок + Catalog, 8 диалогов, MainViewModel 59 команд | 7 view-файлов, 5 пунктов, 22 `.on_press`, 10 TODO | ~15–20% экранов, ~5% функциональности |
| Локализация | 516 + 516 ключей | 126 строк, без словаря и использования | ~10% |
| Тесты | 64 файла, 338 Fact + 29 Theory + 167 InlineData ≈ 505 | 120 тестов (core 57+3, infra 42, platform 18) | ~24% |
| Сборка/поставка | Velopack Setup + Portable.zip + WinGet, win-x86/x64/arm64 | zip x64 (14.47 MB), MSIX/подпись заблокированы | ~40% |

Ключевое: `appwatch-ui/Cargo.toml` зависит только от `appwatch-core`, `rune`, `serde`, `serde_json`, `tokio`; `AppState::new()` пустой; каталог и WinGet — демо-данные во view.

## 3. Технические решения

1. **Связывание слоёв**: `appwatch-ui` → `appwatch-infra` + `appwatch-platform` + `appwatch-core`. `AppState` перестаёт быть набором демо-полей: он получает `Arc<JsonConfigStore>`, `UpdateEngine`, `CatalogService`, `WingetService`, `BackgroundMonitor`, `UpdateHistoryStore`.
2. **Состояние и команды**: каждое действие UI вызывает async-команду хоста (см. `contracts/host-commands.md`), результат обновляет `AppConfig` и перерисовывает view. Аналог MVVM-команд `MainViewModel`.
3. **AppPaths — первым делом**: точное воспроизведение оригинальных путей и `portable.flag` (FR-001). Все хранилища получают root из `AppPaths`, а не хардкодят `%AppData%`.
4. **UpdateEngine**: единый `apply()` с `match strategy`; для каждой стратегии — отдельная функция; process-aware через `platform::process`; health-check — callback/таймаут; журнал и pending — через `update_journal_store.rs`.
5. **Источники**: трейт `UpdateSourceProvider` (аналог `IUpdateSourceProvider`) + `UpdateSourceRegistry`, реализующий выбор по `AppSourceOrigin`/`update_kind`. GitHub-клиент переиспользуется; GitLab/GitVerse/Feed — новые HTTP-клиенты; WinGet/PackageTool/External — обёртки над существующими сервисами.
6. **Каталог**: встроить `catalog.json` (16 записей) в ассеты UI/infra; `CatalogService` объединяет seed + user + remote (как `CatalogMerger`).
7. **Локализация**: вынести `en.json`/`ru.json` (516+516) в `rust/appwatch-ui/assets/i18n/`; `Localization::t(key)` с fallback; в Rune-вьюхах строки берутся из состояния, переключение языка вызывает перерисовку.
8. **Win32 напрямую**: `trust.rs` — WinVerifyTrust (wintrust.dll), `models.rs`/новый модуль DPAPI — CryptProtectData/CryptUnprotectData (crypt32.dll) через `windows` crate, вместо PowerShell-вызовов; certificate pinning по thumbprint/subject.
9. **Headless-тесты UI**: сцены `default/catalog/winget/settings/about/...` + новые `updates/package-tools/history/...`; проверка рендера в CI на Windows-раннере, где доступен полный Rune host.
10. **Фикстуры**: сетевые клиенты тестируются на записанных JSON/строках; `winget` — на записанном выводе (включая не-английскую локаль); файловые операции — во временных каталогах (`TempDir`).

## 4. Открытые вопросы / риски

| Вопрос | Решение по умолчанию | Риск |
|---|---|---|
| MSIX без Windows SDK | fallback на zip; документировать | блокирует полный паритет поставки |
| Подпись без PFX | скрипт готов, шаг пропускается | нельзя публиковать подписанные сборки |
| Точный порог «паритета» | ≥ 90% по каждому слою + все FR | субъективность; фиксируется чеклистом SC |
| Скорость итераций UI | LTO-сборка 4–7 мин; пересобирать только при изменениях UI, промежуточно `cargo check` | долгий цикл |
| WinRT Toast vs balloon | сначала balloon через Shell_NotifyIconW (как в текущем порте), затем WinRT при наличии зависимостей | отличия в поведении тостов |
| Velopack | не требуется; self-update на Rust | иной механизм автообновления, чем в оригинале |

## 5. Вывод для плана

Порядок работ определяется зависимостями: AppPaths/ConfigStore → AppState/команды → UpdateEngine → источники → UI-страницы → локализация → платформа → тесты/поставка. Параллелить можно: (а) независимые модули core (asset_selector, winget_parser, localization-словари), (б) platform-сервисы (single_instance, sound, icons) после стабилизации AppPaths.
