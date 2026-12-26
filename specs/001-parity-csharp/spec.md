# Feature Specification: Паритет с оригинальным C# AppWatch

**Feature Branch**: `001-parity-csharp`

**Created**: 2026-12-25

**Status**: Draft

**Input**: User description: "Довести Rust + Rune порт AppWatch до реального функционального паритета с оригиналом skllfi2/AppWatch (master). Базовая оценка соответствия — `docs/DIFF_VS_CSHARP.md` (~25–30%)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Реальные данные, конфигурация и персистентность (Priority: P1)

Пользователь запускает AppWatch, видит свои отслеживаемые приложения, каталог, WinGet-обновления и историю, меняет настройки, добавляет или удаляет приложение — и после перезапуска всё сохраняется. Файлы и пути совпадают с оригиналом: `%AppData%\AppWatch\config.json`, `%LocalAppData%\AppWatchData\{Apps,Versions,logs}`, а при наличии `portable.flag` — портативный режим.

**Why this priority**: Без реального состояния и персистентности приложение остаётся демо-оболочкой; все остальные истории зависят от загрузки/сохранения конфига и путей.

**Independent Test**: Запустить приложение с пустым профилем, добавить приложение и изменить настройки, перезапустить — состояние восстановлено из `config.json`. Повторить с `portable.flag` рядом с exe — данные лежат в `Data/`.

**Acceptance Scenarios**:

1. **Given** чистый профиль, **When** запускается приложение, **Then** UI показывает пустой список приложений с корректным empty-state, а `AppState` загружен из `JsonConfigStore` (не демо-данные).
2. **Given** открытая страница Settings, **When** пользователь меняет язык/тему/интервал/стратегию/токен и нажимает Save, **Then** `config.json` атомарно обновляется, а после перезапуска значения те же.
3. **Given** каталог с встроенными 16 записями, **When** пользователь нажимает Install у записи, **Then** создаётся `TrackedApp` с корректными `repo_owner`, `repo_name`, `update_kind`, `executable_name`, `process_name`, `asset_extension_priority`, `category` и сохраняется в конфиг.
4. **Given** рядом с exe лежит `portable.flag`, **When** приложение запускается, **Then** `AppPaths` направляют конфиг и данные в `Data/`, а не в `%AppData%`/`%LocalAppData%`.
5. **Given** в `config.json` повреждённый JSON, **When** приложение загружает конфиг, **Then** повреждённый файл сохраняется как backup и создаётся конфиг по умолчанию.

---

### User Story 2 - Проверка и применение обновлений всеми стратегиями (Priority: P1)

Пользователь нажимает «Check», получает статус обновления для каждого приложения, затем применяет обновление (вручную или по consent). Движок поддерживает все стратегии оригинала: `Winget`, `BuiltInUpdater`, `SilentInstaller`, `PortableReplace`, `ExternalLauncher`, а также Install/Uninstall, проверку здоровья и откат при неудаче, журнал и незавершённые обновления.

**Why this priority**: Это основная ценность AppWatch; сейчас движок умеет только portable replace, а UI его вообще не вызывает.

**Independent Test**: На записанных фикстурах релизов (GitHub API) выполнить check → apply для каждой из 5 стратегий и install/uninstall; при провале health check убедиться, что восстановлена предыдущая версия; журнал содержит запись.

**Acceptance Scenarios**:

1. **Given** `TrackedApp` со стратегией `Auto` и релизом новее текущей версии, **When** выполняется check, **Then** возвращается `UpdateAvailable` с выбранным ассетом и определённой стратегией.
2. **Given** выбранный ассет и стратегия `PortableReplace`, **When** выполняется apply, **Then** ассет скачан, SHA-256 проверен, файлы заменены атомарно, health check пройден, версия и история обновлены.
3. **Given** health check завершился ошибкой, **When** apply завершается, **Then** бэкап восстановлен, статус — ошибка, запись в истории содержит причину.
4. **Given** `UpdateStrategy::Winget` и доступный `winget upgrade`, **When** выполняется apply, **Then** вызывается `winget upgrade --id <id> --silent`, результат попадает в историю.
5. **Given** `UpdateStrategy::SilentInstaller` с неподписанным установщиком и `allow_unsigned_installer = false`, **When** запускается apply, **Then** установка блокируется ошибкой trust policy.
6. **Given** два одновременных apply для одного приложения, **When** второй пытается стартовать, **Then** он отклоняется `UpdateGate` (case-insensitive ключ).

---

### User Story 3 - Источники обновлений, выбор ассетов и определение версий (Priority: P2)

Пользователь добавляет приложение не только с GitHub, но и с GitLab, GitVerse, произвольного web/feed-источника, через WinGet, package-tool (scoop/choco) или внешний апдейтерер. Система сама выбирает подходящий ассет под ОС/архитектуру и умеет определять текущую версию из exe, реестра, файла или regex.

**Why this priority**: Оригинал поддерживает 7 источников; порт — фактически только GitHub. Без этого паритет по функциям недостижим, но это уже после MVP (US1–US2).

**Independent Test**: Для каждого провайдера прогнать записанные фикстуры и проверить, что `update_source`-реестр выбирает нужный провайдер, возвращает `ReleaseInfo`, а `AssetSelector` выбирает файл по ОС/архитектуре и приоритету расширений; `VersionDetector` извлекает версию из тестовых бинарников/реестра/файла.

**Acceptance Scenarios**:

1. **Given** запись с источником `GitLab`, **When** выполняется check, **Then** `GitLabApiClient` возвращает релизы и выбирает ассет.
2. **Given** запись с источником `GitVerse` или `Feed`, **When** выполняется check, **Then** провайдер возвращает релиз/версию согласно фикстуре.
3. **Given** релиз с ассетами `app-win-x64.zip`, `app-win-arm64.zip`, `app-linux.tar.gz`, **When** платформа Windows x64, **Then** `AssetSelector` выбирает `app-win-x64.zip` (с учётом `PlatformAssetFilter` и `asset_extension_priority`).
4. **Given** приложение с `auto_detect_version = true` и `version_file_path`, **When** выполняется check, **Then** текущая версия извлекается по `version_file_regex`.
5. **Given** вывод `winget upgrade --include-unknown`, **When** он передаётся в `WingetOutputParser`, **Then** возвращается структурированный список обновлений без ложных строк-заголовков.
6. **Given** репозиторий из blacklist, **When** выполняется check, **Then** статус `Error`/`Disabled` с понятной причиной (RepositoryBlacklistFilter).

---

### User Story 4 - Полноценный UI: страницы, диалоги, поиск и фильтры (Priority: P2)

Пользователь работает с приложением целиком через UI: видит 7 разделов (Apps, Updates, WinGet, Package Tools, History, Settings, About), каталог, все диалоги; ищет, фильтрует по статусу/источнику/категории, сортирует, переключает вид Cards/Compact, видит контекстное меню и прогресс операций.

**Why this priority**: Сейчас в UI 5 пунктов и моковые данные; без экранов пользователь не может воспользоваться возможностями US1–US3.

**Independent Test**: Headless-снапшоты всех сцен и диалогов рендерятся без ошибок; на сценарии с посеянным состоянием проверяется, что фильтры/поиск/сортировка меняют выдачу, а действия вызывают команды state/сервисов.

**Acceptance Scenarios**:

1. **Given** приложение запущено, **When** открывается главное окно, **Then** в навигации 7 пунктов + каталог: Apps, Updates, WinGet, Package Tools, History, Settings, About.
2. **Given** 3 приложения с разными статусами, **When** выбран фильтр «Updates», **Then** показываются только `UpdateAvailable`; фильтр сбрасывается кнопкой Reset.
3. **Given** строка поиска на Apps, **When** введено имя, **Then** список фильтруется регистронезависимо; при отсутствии совпадений — `NoMatchingApps` с подзаголовком.
4. **Given** страница Updates, **When** есть доступные обновления, **Then** показываются карточки, фильтр и кнопки Update All / QuickCheck.
5. **Given** страница History, **When** есть записи success/error, **Then** фильтры All/Errors/Success и поиск работают, Clear очищает историю.
6. **Given** любой диалог (AddEditApp, AppDetails, BatchImport, ImportFromStars, Onboarding, RollbackVersion, SelfUpdate, SystemScanner), **When** он открыт, **Then** он рендерится и его действия меняют состояние.
7. **Given** страница Winget, **When** запущен Scan, **Then** список заполняется из `winget upgrade` (реальный вызов или фикстура в тестовом режиме), Select All / Deselect All / Update Selected работают.

---

### User Story 5 - Локализация English / Russian (Priority: P2)

Пользователь переключает язык в Settings, и все строки интерфейса (заголовки, кнопки, подсказки, диалоги, ошибки) мгновенно меняются между `en` и `ru` без перезапуска.

**Why this priority**: Оригинал содержит 516 ключей в каждом языке; порт не использует локализацию вообще. Требование зафиксировано в SPEC (R3) и видно пользователю.

**Independent Test**: Загрузить оба словаря из ресурсов, проверить наличие всех 516 ключей в каждом, переключить язык в headless-сцене и убедиться, что строки изменились; проверить отсутствие захардкоженных пользовательских строк в view.

**Acceptance Scenarios**:

1. **Given** язык English, **When** пользователь открывает Settings и переключает на Russian, **Then** подписи навигации и страниц становятся русскими без перезапуска.
2. **Given** запрошен ключ, **When** он отсутствует в активном языке, **Then** используется fallback на English, а не пустая строка/ключ.
3. **Given** собранный UI, **When** выполняется аудит строк, **Then** все пользовательские подписи берутся из локализации (кроме имён приложений и системных данных).

---

### User Story 6 - Интеграция с Windows и платформенные сервисы (Priority: P3)

Пользователь получает знакомый опыт Windows-приложения: иконка в трее с меню, тосты, звуки событий, автозапуск, единственный экземпляр, иконки приложений из exe, тема System/Light/Dark, ярлыки на рабочем столе/в меню Пуск, скан установленных приложений, прямое WinVerifyTrust/DPAPI.

**Why this priority**: Важно для повседневного использования, но вторично по отношению к реальным данным и обновлениям.

**Independent Test**: Запустить приложение, свернуть — трей-иконка и меню; повторный запуск фокусирует существующее окно (single instance); включить автозапуск — запись в HKCU\Run; сгенерировать тост/звук; сменить тему; просканировать установленные приложения.

**Acceptance Scenarios**:

1. **Given** приложение запущено, **When** пользователь закрывает окно, **Then** приложение сворачивается в трей, а выход — через меню трея.
2. **Given** приложение уже запущено, **When** пользователь запускает второй экземпляр, **Then** фокус переходит к существующему окну, второй процесс завершается.
3. **Given** Settings → Autostart включён, **When** настройка сохранена, **Then** в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` появляется запись AppWatch, при выключении — удаляется.
4. **Given** обновление завершено, **When** включены тосты/звуки, **Then** показывается тост и проигрывается звук.
5. **Given** система в тёмной/светлой теме или выбрана System, **When** тема применяется, **Then** интерфейс соответствует выбору.
6. **Given** установленный установщик, **When** проверяется подпись, **Then** используется прямой WinVerifyTrust, а токен шифруется/расшифровывается через DPAPI (Win32) без PowerShell.

---

### User Story 7 - Тесты, CI, дистрибуция и документация (Priority: P3)

Разработчик и пользователь получают: тестовое покрытие на уровне оригинала, CI, собирающий и публикующий релизы, упаковку (zip + MSIX/установщик с подписью и автообновлением), актуальную документацию (README/README.ru, CHANGELOG, DESIGN, DIFF).

**Why this priority**: Завершает проект, но не блокирует функциональный MVP.

**Independent Test**: `cargo test --workspace` (≥ 505 кейсов или паритет по каждому модулю), `cargo clippy -- -D warnings`, `cargo fmt --check`; CI workflow проходит; релизный тег создаёт артефакты; `scripts/package.ps1` собирает zip, а при наличии SDK — MSIX.

**Acceptance Scenarios**:

1. **Given** изменения в master, **When** запускается CI, **Then** fmt, clippy, тесты, headless-снапшоты и сборка проходят.
2. **Given** тег `v*`, **When** запускается release workflow, **Then** публикуются артефакты с контрольными суммами.
3. **Given** Windows SDK установлен, **When** запускается упаковка, **Then** создаётся MSIX/установщик; при отсутствии SDK — понятная ошибка и fallback на zip.
4. **Given** документация, **When** пользователь открывает README, **Then** актуальны состав, сборка, упаковка, запуск и сравнение с оригиналом.

---

### Edge Cases

- Повреждённый или неполный `config.json` → backup + дефолты; недоступный для записи каталог → ошибка без падения.
- `portable.flag` рядом с exe, но каталог `Data/` не создан → создаётся автоматически.
- `winget` отсутствует или возвращает не-английский вывод/кодировку → парсер не падает, показывает понятную ошибку.
- Ассет без контрольной суммы в релизе → поведение как в оригинале (предупреждение/политика trust), не молчаливая установка.
- Очень большой релиз/несколько ассетов/нет подходящего ассета → `NoMatchingAsset`.
- Параллельные check/apply одного приложения и одновременные apply разных приложений.
- Обрыв сети/таймаут/429 rate limit GitHub → retry, затем статус `Error`; ETag 304 → использование кэша.
- Установщик требует UAC и пользователь отменяет → отмена фиксируется как ошибка, состояние не меняется.
- Приложение запущено во время обновления → process-aware остановка/перезапуск согласно оригиналу.
- Язык/тема меняются во время открытого диалога → применяется сразу.
- Неизвестный ключ локализации → fallback на English.
- Отсутствие `makeappx`/`signtool`/PFX → сборка не падает, сообщает о недоступных шагах.

## Requirements *(mandatory)*

### Functional Requirements

**Данные и состояние (US1)**

- **FR-001**: Система MUST реализовать `AppPaths` с `DataRoot` (`%LocalAppData%\AppWatchData` или `<portable>/Data`), `ConfigDirectory` (`%AppData%\AppWatch` или `<portable>/Data/Config`), `InstallRoot`, `VersionsRoot`, `LogsRoot`, расширением `portable.flag` и миграцией legacy-путей.
- **FR-002**: UI MUST загружать и сохранять `AppConfig` через `JsonConfigStore`; изменения в Settings, TrackedApps, Catalog, History MUST персиститься.
- **FR-003**: `AppState` MUST не использовать демо-данные: каталог берётся из встроенного `catalog.json` (16 записей), WinGet-обновления — из `WingetService`, история — из `UpdateHistoryStore`.
- **FR-004**: Система MUST хранить `UpdateHistoryStore` (журнал) и `UpdateJournalStore` (незавершённые операции/pending) в `DataRoot` и восстанавливать/показывать их.
- **FR-005**: Система MUST поддерживать операции экспорта/импорта приложений, полного бэкапа/восстановления и очистки временных файлов/кэша версий (порт `ProfileManager` и `SettingsViewModel`-команд).

**Движок обновлений (US2, US3)**

- **FR-006**: `UpdateEngine` MUST реализовывать стратегии `Winget`, `BuiltInUpdater`, `SilentInstaller`, `PortableReplace`, `ExternalLauncher` с диспетчеризацией как в оригинале.
- **FR-007**: `UpdateEngine` MUST реализовывать `InstallAsync` и `UninstallAsync` (включая uninstall внешних установленных приложений по реестру).
- **FR-008**: Движок MUST проверять SHA-256 (при наличии), применять `InstallerTrustPolicy` (Authenticode для установщиков, `allow_unsigned_installer`), выполнять health check и откат при его провале.
- **FR-009**: Движок MUST быть process-aware: останавливать/перезапускать приложение и `launch_after_update` согласно оригиналу.
- **FR-010**: Система MUST реализовать `UpdateSourceRegistry` и 7 источников: GitHub, GitLab, GitVerse, Feed/Web, WinGet, PackageTool (scoop/choco), External; `GitHubApiClient` MUST сохранять ETag-кэш, retry, resume, зеркала.
- **FR-011**: Система MUST реализовать `AssetSelector`, `AssetArchitectureMatcher`, `PlatformAssetFilter` по ОС и архитектуре.
- **FR-012**: Система MUST реализовать `VersionDetector` и `SystemVersionResolver` (exe, реестр, файл по regex, автоопределение).
- **FR-013**: Система MUST реализовать `WingetOutputParser`, `WingetUpgradeFilter`, `PackageToolScanner` и `InstalledAppScanner` (ARP-реестр + WinGet).
- **FR-014**: Система MUST реализовать `Preflight`, `RepositoryBlacklistFilter`, `UpdateErrorHints`, `SystemAdoptionScanner`, `CatalogMerger`, `CatalogSearch`, `CheckSchedule`, `BackgroundCheckOrder`, `CatalogMonitor`.
- **FR-015**: `BackgroundMonitor` MUST выполнять плановые проверки приложений и каталога, учитывать rate limit и выдавать уведомления.
- **FR-016**: Система MUST реализовать `SelfUpdateService` полностью на Rust (проверка и применение обновления самого AppWatch, без заглушки).

**UI (US4)**

- **FR-017**: Навигация MUST содержать Apps, Updates, WinGet, Package Tools, History, Settings, About + доступ к Catalog.
- **FR-018**: `TrackedAppsPage` MUST поддерживать режимы Cards/Compact, поиск, фильтры по статусу/источнику/категории (включая GitHub, WinGet, External, GitVerse, GitLab, InPlace, Dev, AI, System), сортировку и сброс фильтров.
- **FR-019**: `TrackedAppsPage` MUST поддерживать действия: Add, Edit, Check, Update, Rollback, Skip version, Pin current, Reset rules, Remove, Uninstall, Launch, Create desktop/start-menu shortcut, Scan system, Batch import, Import from stars, Stop.
- **FR-020**: `UpdatesPage` MUST показывать доступные обновления, фильтр, QuickCheck, Update All, Stop.
- **FR-021**: `WingetPage` MUST выполнять поиск по `winget`, скан обновлений, Select All/Deselect All, обновление выбранных, установку пакета.
- **FR-022**: `PackageToolsPage` MUST показывать пакеты scoop/choco и глобальные пакеты, поддерживать установку/обновление выбранных.
- **FR-023**: `HistoryPage` MUST показывать журнал, фильтры All/Errors/Success, поиск и Clear.
- **FR-024**: `CatalogPage` MUST показывать встроенный каталог (16 записей) с поиском, категориями, своими источниками (add/remove/toggle/refresh), импортом из GitHub Stars и установкой в отслеживаемые.
- **FR-025**: `SettingsPage` MUST содержать все настройки оригинала: язык, тему, auto-check, интервал, toast, звук, авто-обновление иконок, стратегию, каталог portable-приложений, хранение версий, кэш версий/временные файлы, PAT, self-update, следующий запуск проверок, экспорт/импорт/бэкап/очистку.
- **FR-026**: `AboutPage` MUST показывать системную информацию (ОС, версии, пути), лицензию, ссылки, релиз-ноты и копировать системную информацию.
- **FR-027**: Диалоги AddEditApp, AppDetails, BatchImport, ImportFromStars, Onboarding, RollbackVersion, SelfUpdate, SystemScanner MUST быть реализованы и подключены к действиям.
- **FR-028**: UI MUST показывать прогресс/занятость длительных операций (check, download, apply, scan, self-update) и позволять отмену/остановку, где это есть в оригинале.
- **FR-029**: `OnboardingDialog` MUST показываться при первом запуске (флаг `show_onboarding`) с 4 фичами и кнопкой Start.

**Локализация (US5)**

- **FR-030**: Система MUST содержать полные словари `en` и `ru` (516 ключей каждый, перенесённые из оригинала) и переключение языка на лету.
- **FR-031**: Все пользовательские строки UI MUST использовать локализацию; при отсутствии ключа — fallback на English.

**Платформа и безопасность (US6)**

- **FR-032**: Система MUST реализовать `TrayService` (иконка, меню, balloon) и подключить его к жизненному циклу приложения (закрытие → трей, выход через меню).
- **FR-033**: Система MUST реализовать `SingleInstance` (повторный запуск фокусирует существующее окно).
- **FR-034**: Система MUST реализовать `AutostartService` (HKCU\Run) и подключить к Settings.
- **FR-035**: Система MUST реализовать `ToastService` (WinRT-тосты или эквивалент), `SoundService` (звуки событий, тестовый звук), привязку к событиям.
- **FR-036**: Система MUST реализовать `IconExtractor`/`IconGenerator` (иконки из exe, кэш, автоматическое обновление иконок).
- **FR-037**: Система MUST реализовать `ThemeService`/`SystemThemeHelper` (System/Light/Dark, применение к корню UI).
- **FR-038**: Система MUST реализовать `ShortcutService` (ярлыки рабочего стола и меню Пуск) и `DialogService` (открытие диалогов/файловых пикеров).
- **FR-039**: Система MUST выполнять Authenticode-проверку через прямой WinVerifyTrust и DPAPI через Win32 API (без PowerShell) с поддержкой certificate pinning.
- **FR-040**: Система MUST реализовать `NativeSystemBridge`/PE-анализ и Restart Manager (или Rust-эквивалент `appwatch-native`).

**Тесты, CI, дистрибуция (US7)**

- **FR-041**: Тестовый набор MUST покрывать все портированные модули core/infra/platform и UI-сцены (headless), суммарно ≥ 505 кейсов или эквивалентное покрытие по модулям.
- **FR-042**: CI MUST выполнять fmt, clippy (`-D warnings`), тесты, статическую проверку сборки UI и упаковку; релизный workflow по тегу `v*` MUST публиковать артефакты с sha256.
- **FR-043**: `scripts/package.ps1` MUST собирать zip и (при наличии Windows SDK) MSIX/установщик; подпись — при наличии PFX/`signtool`.
- **FR-044**: Документация MUST быть обновлена: `README.md`, `README.ru.md`, `docs/DIFF_VS_CSHARP.md`, `docs/ARCHITECTURE.md`, `docs/USER_GUIDE.md`, `CHANGELOG.md`, `DESIGN.md`/`docs/design`.

### Key Entities

- **AppConfig** — глобальные настройки, `tracked_apps`, расписания, зеркала, флаги UI (язык, тема, toast, звук, auto-check, consent), токен (DPAPI).
- **TrackedApp** — отслеживаемое приложение: источник, репозиторий, `update_kind`, стратегия, версии, install/executable/process, consent, pinned/skipped, правила определения версии.
- **ReleaseInfo / ReleaseAsset** — релиз и ассеты с размером/дайджестом/URL.
- **UpdateCheckResult** — статус, доступная версия, выбранный ассет/стратегия, причина.
- **UpdateHistoryEntry** — запись журнала: приложение, from/to версии, стратегия, статус, ошибка, время.
- **PendingUpdate / UpdateJournal** — незавершённая операция обновления.
- **CatalogEntry / CatalogSource** — запись каталога (16 встроенных + пользовательские) и источники.
- **WingetUpgrade / PackageToolItem** — элементы WinGet и package-tools.
- **LocalizedString** — ключ → строка для `en`/`ru`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Свежий запуск приложения читает и пишет реальный `config.json` в путях оригинала; любые изменения настроек/приложений переживают перезапуск; `portable.flag` переключает пути на `Data/` — проверяется интеграционным тестом.
- **SC-002**: Все 5 стратегий обновления и Install/Uninstall проходят на фикстурах; при провале health check выполняется откат; журнал содержит запись — 100% сценариев US2.
- **SC-003**: Все 7 провайдеров источников, `AssetSelector` (ОС/архитектура) и `VersionDetector` проходят на фикстурах; доля успешных кейсов ≥ 95%.
- **SC-004**: Присутствуют 7 навигационных разделов + Catalog, все 8 диалогов; headless-снапшоты всех сцен рендерятся без ошибок; поиск/фильтры/сортировка покрыты тестами состояния.
- **SC-005**: В `en` и `ru` по 516 ключей; переключение языка меняет строки без перезапуска; захардкоженных пользовательских строк в view нет.
- **SC-006**: Трей, single instance, автозапуск, тосты, звуки, иконки, тема, ярлыки работают и подключены к UI; WinVerifyTrust/DPAPI — без PowerShell.
- **SC-007**: `cargo test --workspace` — ≥ 505 кейсов (или эквивалент по модулям), `clippy -D warnings` и `fmt --check` — 0 замечаний; UI-сцены в headless-режиме проходят.
- **SC-008**: CI зелёный; релиз по тегу публикует артефакты с sha256; `docs/DIFF_VS_CSHARP.md` показывает ≥ 90% соответствия по каждому слою (кроме сознательно исключённого: мобильные ОС, Velopack как C#-зависимость).

## Assumptions

- Оригинал `skllfi2/AppWatch` (`master`) — эталон поведения; при расхождении приоритет у оригинала.
- Целевая платформа — Windows 10/11 x64; Rune остаётся UI-фреймворком (рев `591bc516`), допустимо использовать JS-плагины Lane A только как временный мост.
- Сетевые вызовы в тестах заменяются записанными фикстурами (без реального GitHub/WinGet в unit-тестах).
- `winget`/`scoop`/`choco` могут отсутствовать на машине — функции gracefully degrade.
- MSIX-упаковка и подпись зависят от наличия Windows SDK / PFX / `signtool` в среде; без них остаётся рабочий zip-артефакт.
- C#-шим Velopack не требуется: self-update и автообновление допускается реализовать на Rust (в т.ч. через собственный механизм).
- Существующая визуальная оболочка Rune (5 сцен, нативные заголовки) сохраняется и расширяется, а не переписывается с нуля.
- Порядок реализации — по приоритетам US1 → US7; каждый этап завершается прохождением quality gate из `CONSTITUTION.md` (fmt, clippy, тесты, headless UI, diff vs C#).
