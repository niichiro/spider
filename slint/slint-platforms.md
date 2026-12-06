---
name: slint-platforms
description: Справочник Slint по платформам и упаковке — desktop (Windows/Linux/macOS), MSIX/Flatpak/DMG, Web/Wasm, бэкенды и рендереры, embedded/mobile; читать при сборке, таргетинге, выборе renderer/backend.
metadata:
  type: reference
---

# Slint: платформы, упаковка, бэкенды и рендереры

**Что здесь:** поддерживаемые платформы (desktop: Windows/Linux/macOS; web/Wasm; embedded; mobile), упаковка (MSIX, Flatpak, DMG/App Store), бэкенды (winit, qt, linuxkms) и рендереры (Skia, FemtoVG, software, Vello), Cargo-фичи и переменные окружения, troubleshooting Skia.

**Когда читать:** сборка/дистрибуция под конкретную ОС, выбор бэкенда/рендерера, кросс-компиляция (wasm/Android/iOS/MCU), переменные окружения Slint. Rust-сетап и API окон — [slint-rust-setup](slint-rust-setup.md), [slint-rust-window-platform](slint-rust-window-platform.md); экосистема — [slint-ecosystem](slint-ecosystem.md). Контекст: spider — десктопный чат-клиент, основная платформа Windows.

## Desktop: общее

Slint работает на Windows, macOS и популярных Linux-дистрибутивах. Официально тестируются перечисленные ниже версии; цель — поддерживать каждую версию ОС, которую вендор ещё поддерживает на момент релиза Slint. Остальные платформы — по запросу (https://slint.dev/contact).

Источник: docs/astro/src/content/docs/guide/platforms/desktop/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/general.md

## Desktop: Windows

| Operating System | Architecture    |
|------------------|-----------------|
| Windows 10       | x86-64          |
| Windows 11       | x86-64, aarch64 |

### Handle the Console Window

По умолчанию показывается консоль (MSVC subsystem `CONSOLE`). Убрать — подсистема `WINDOWS`; тогда `stdout` из командной строки не выводится (если нужен — `FreeConsole()`). Подробности: issue [#3235](https://github.com/slint-ui/slint/issues/3235).

Rust — в начало `.rs` файла с `fn main()`:

```rust
#![windows_subsystem = "windows"]
// с консолью в debug:
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```

C++ — свойство цели `WIN32_EXECUTABLE`:

```cmake
add_executable(my_program ...)
set_property(TARGET my_program APPEND PROPERTY WIN32_EXECUTABLE TRUE)
```

NodeJS: `node.exe` — console-подсистема. Копия `node.exe` с `WINDOWS` через `create-nodew-exe`: `npx create-nodew-exe (Get-Command node).Source my-app.exe`; или `editbin` (workload "Desktop development with C++" из Visual Studio / [Build Tools for Visual Studio](https://visualstudio.microsoft.com/visual-cpp-build-tools/)) в Developer PowerShell: `Copy-Item (Get-Command node).Source my-app.exe` + `editbin /SUBSYSTEM:WINDOWS my-app.exe`; запуск `.\my-app.exe main.js`. К исполнимому файлу из Packaging (запускается без аргументов): `npx create-nodew-exe myapp.exe myapp.exe` (вывод `console.log()` теряется — при отладке шаг пропустить). Python: расширение `.pyw` или запуск `pythonw.exe`.

### Rust: Stack Overflows

На Windows возможен abort с `STATUS_STACK_OVERFLOW`, особенно в debug: высокий расход стека + меньший дефолтный стек main-потока у MSVC. Лечение — `.cargo\config.toml` проекта:

```toml
[target.x86_64-pc-windows-msvc]
# Increase default stack size to avoid running out of stack
# space in debug builds. The size matches Linux's default.
rustflags = ["-C", "link-arg=/STACK:8000000"]
[target.aarch64-pc-windows-msvc]
# Increase default stack size to avoid running out of stack
# space in debug builds. The size matches Linux's default.
rustflags = ["-C", "link-arg=/STACK:8000000"]
```

Источник: docs/astro/src/content/docs/guide/platforms/desktop/windows/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/windows/general.md

## Desktop: Linux

Slint должен работать на любом дистрибутиве при наличии Wayland или X11, glibc и D-Bus. Для дистрибутивов с LTS — последняя актуальная LTS или новее на момент релиза версии Slint.

Источник: docs/astro/src/content/docs/guide/platforms/desktop/linux/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/linux/general.md

## Desktop: macOS

| Operating System  | Architecture |
|-------------------|--------------|
| macOS 15 Sequoia  | aarch64      |
| macOS 26          | aarch64      |

Источник: docs/astro/src/content/docs/guide/platforms/desktop/macos/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/macos/general.md

## Packaging: подготовка к релизу

Шаг 1 — подготовка под релиз (по языку), шаг 2 — сборка пакета по платформе (Windows/macOS/Linux).

**Rust:** `cargo build --release` — оптимизированный исполняемый файл, содержит скомпилированные `.slint`, их изображения/шрифты; зависит только от системных библиотек.

**C++:** release (`CMAKE_BUILD_TYPE=Release`); встроить ресурсы в исполняемый файл (по умолчанию грузятся по путям сборочной машины):

```cmake
set_property(TARGET my_application PROPERTY SLINT_EMBED_RESOURCES embed-files)
```

Прочие варианты — CMake «Resource Embedding». В пакет входит и shared-библиотека Slint — платформенные страницы указывают, куда класть.

**Node.js:** single executable application (SEA) — исполняемый файл из бинарника Node.js; код внутри, Slint native addon и `.slint` рядом. Требуется Node.js 25.5+; собирать на каждой платформе (npm ставит native addons под текущую). Бандлинг — esbuild с плагином `slint-ui` (`npm install --save-dev esbuild`), чтобы работал `import { MainWindow } from "./ui/main.slint"`. `build.mjs`:

```js
import * as esbuild from "esbuild";
import { slint } from "slint-ui/esbuild";

await esbuild.build({
    entryPoints: ["main.js"],
    bundle: true,
    platform: "node",
    format: "esm",
    outfile: "main.bundle.mjs",
    plugins: [slint()],
});
```

`node build.mjs` пишет `main.bundle.mjs` и копирует addon; плагин компилирует импорт `.slint` в `loadFile()` по пути относительно бандла; `import.meta.url` в модуле = место бандла, от него строить прочие пути. Описание исполнимого файла — `sea-config.json` (на Windows выход `myapp.exe`):

```json
{
    "main": "main.bundle.mjs",
    "mainFormat": "module",
    "output": "myapp",
    "disableExperimentalSEAWarning": true
}
```

Сборка `node --build-sea sea-config.json`; файл грузит addon `slint-ui.<platform>.node` из своей директории, `.slint`/ассеты — по путям бандла. Без esbuild: другой бандлер годится, если `.slint` грузится через `loadFile()` и addon рядом; ломающиеся при бандлинге зависимости — без бандлера (код и `node_modules` рядом; встроенный скрипт SEA грузит только встроенные модули): собирать из `sea-main.cjs` с `require("node:module").createRequire(__filename)("./start.cjs")`, где `start.cjs` = `import("slint-ui/register").then(() => import("./main.js"));`.

Источник: docs/astro/src/content/docs/guide/platforms/desktop/packaging/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/packaging/general.md

## Packaging: Windows (MSIX) — подробно

Сначала подготовка к релизу и подсистема `WINDOWS`. Rust: `cargo build --release`. C++: release + `slint_cpp.dll` рядом с исполняемым файлом. Node.js: `node build.mjs` + `node --build-sea sea-config.json`; иконку/версию Node.js в файле заменяет `resedit-cli`:

```powershell
npx resedit-cli --in myapp.exe --out myapp.exe --ignore-signed --icon 1,myapp.ico `
    --product-name "My App" --file-description "My App" --product-version 1.0.0.0 --file-version 1.0.0.0
```

Addon требует Visual C++ runtime (ниже) и подписывается `signtool` как и исполняемый файл.

### MSIX

Гайд готовит приложение к [Microsoft Store](https://learn.microsoft.com/en-us/windows/apps/publish/); единственный формат десктоп-приложений в Store — [MSIX](https://learn.microsoft.com/en-us/windows/msix/overview): архив с исполняемым файлом, ассетами и манифестом. Вне Store MSIX тоже работает, но есть альтернативы: [WiX](https://wixtoolset.org/) и другие MSI-инструменты, инсталляторы [Inno Setup](https://jrsoftware.org/isinfo.php), [NSIS](https://nsis.sourceforge.io/), plain `.zip` (вне документации Slint). Пререквизиты: [Windows SDK](https://developer.microsoft.com/windows/downloads/windows-sdk/) — `makeappx` (пакет) и `makepri` (ресурсный индекс).

### The Manifest

`AppxManifest.xml` в корне пакета; минимальный для Slint:

```xml
<?xml version="1.0" encoding="utf-8"?>
<Package
    xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
    xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
    xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
    xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
    IgnorableNamespaces="uap uap10 rescap"
>
  <Identity
      Name="YourOrganization.YourApp"
      Publisher="CN=YourOrganization"
      Version="1.0.0.0"
      ProcessorArchitecture="x64"
  />
  <Properties>
    <DisplayName>Your App</DisplayName>
    <PublisherDisplayName>Your Organization</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
  </Resources>
  <Applications>
    <Application
        Id="YourApp"
        Executable="your-app.exe"
        uap10:TrustLevel="mediumIL"
        EntryPoint="Windows.FullTrustApplication"
    >
      <uap:VisualElements
          DisplayName="Your App"
          Description="What your app does"
          BackgroundColor="transparent"
          Square150x150Logo="Assets\Square150x150Logo.png"
          Square44x44Logo="Assets\Square44x44Logo.png"
      />
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
</Package>
```

**Full Trust:** упакованное приложение по умолчанию — app container (sandbox). Slint нужен full trust: файлы, выбранные пользователем, GPU для рендеринга, Win32 API. Три обязательные части: `EntryPoint="Windows.FullTrustApplication"`, `uap10:TrustLevel="mediumIL"` (процесс от имени пользователя), capability `runFullTrust`. Все пути в манифесте относительные внутри пакета.

### The Visual C++ Runtime

MSVC-бинарники линкуют C runtime динамически; Skia renderer добавляет C++ standard library; обе части — [Visual C++ redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). Зависимость на framework-пакет — Windows ставит runtime вместе с приложением:

```xml
<Dependencies>
  <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  <PackageDependency
      Name="Microsoft.VCLibs.140.00.UWPDesktop"
      MinVersion="14.0.30704.0"
      Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"
  />
</Dependencies>
```

Проверка: `dumpbin /dependents your-app.exe`; `MSVCP140.dll`/`VCRUNTIME140.dll` — из redistributable, `api-ms-win-crt-*` — часть Windows.

### Building the Package

```powershell
# layout/  = AppxManifest.xml, your-app.exe, Assets/...
makeappx pack /d layout /p YourApp_1.0.0.0_x64.msix /o
```

Результат не подписан (как требует Store) и пока не устанавливается.

### Supporting Both x64 and arm64

Windows on Arm гоняет x64 через эмуляцию; нативный arm64 быстрее. Собрать исполняемый файл на каждую архитектуру, layout на каждую (`ProcessorArchitecture` в манифесте), упаковать каждую, объединить:

```powershell
makeappx bundle /d slices /p YourApp_1.0.0.0_arm64_x64.msixbundle /bv 1.0.0.0 /o
```

Всё, кроме `ProcessorArchitecture`, идентично между срезами; манифесты — из одного шаблона.

### Icons

Шаги: (1) логотип в размерах 16, 24, 32, 48, 256 с квалификатором `targetsize`; (2) unplated-варианты каждого размера — `altform-unplated` (тёмные taskbar) и `altform-lightunplated` (светлые):

```
Assets/Square44x44Logo.png                                      # named in the manifest
Assets/Square44x44Logo.targetsize-48.png
Assets/Square44x44Logo.targetsize-48_altform-unplated.png       # dark backgrounds
Assets/Square44x44Logo.targetsize-48_altform-lightunplated.png  # light backgrounds
```

Квалификаторы: `.` отделяет имя от первого, `_` — последующие. (3) Ресурсный индекс (`priconfig.xml` держать вне layout — иначе запакуется):

```powershell
makepri createconfig /cf priconfig.xml /dq en-US /o
makepri new /pr layout /cf priconfig.xml /of resources.pri /o
Copy-Item resources.pri layout\resources.pri
```

### Signing

Store перек подписывает сертификатом Microsoft — пакет для Store оставлять **unsigned**, код-сертификат не нужен. Вне Store Windows не ставит недоверенный пакет; subject сертификата должен точно совпадать с `Identity/Publisher` манифеста (см. «signing a package with SignTool» в документации Microsoft).

### Testing Without Signing

С [Developer Mode](https://learn.microsoft.com/en-us/windows/apps/get-started/enable-your-device-for-development) Windows регистрирует пакет прямо из каталога:

```powershell
Add-AppxPackage -Register layout\AppxManifest.xml
```

Приложение в меню `Start` с настоящей package identity — важно: framework-зависимости (C++ runtime) попадают в DLL search path только при старте через identity. Удаление: `Get-AppxPackage YourOrganization.YourApp | Remove-AppxPackage`. Проблемы: `0x80070005` — deployment service не читает layout, дать доступ `icacls layout /grant "*S-1-15-2-1:(OI)(CI)(RX)" /T`; `0x80073D2C` — publisher вне unsigned namespace: `Add-AppxPackage -AllowUnsigned` принимает только Publisher со специальным OID «unsigned», с реальным identity не работает — регистрировать layout или подписывать.

Источник: docs/astro/src/content/docs/guide/platforms/desktop/packaging/windows.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/packaging/windows.md

## Packaging: Linux (Flatpak)

Проще старт — [Flatpak](https://flatpak.org/) (sandboxed, кросс-дистрибутивный); альтернативы [Snap](https://snapcraft.io/), [AppImage](https://appimage.org/), пакетный менеджер дистрибутива. Инструменты `flatpak` + `flatpak-builder`, remote Flathub (runtime и SDK):

```bash
flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

Сборка sandboxed, без сети — зависимости объявляются заранее. По языкам: Rust — конвертация `Cargo.lock` скриптом [`cargo`](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo); C++ — встроить ресурсы (Packaging general) и вендорить зависимости; Node.js — готовый SEA-файл копируется; Python — конвертация lockfile скриптами `pip`/`poetry`.

### Build-файл и права

Имя build-файла = package ID (домен наоборот), напр. `com.yourorganization.YourApp.yml`. Минимальные права Slint-приложения:

```yaml
id: com.yourorganization.YourApp
runtime: org.freedesktop.Platform
runtime-version: "26.08"     # новый major каждый август, поддержка 2 года
command: your-app
sdk: org.freedesktop.Sdk
finish-args:
  - --device=dri             # OpenGL/Vulkan rendering
  - --share=ipc              # IPC (required by Wayland and X11)
  - --socket=wayland         # через Freedesktop sandbox protocol extensions
  - --socket=fallback-x11    # перекрывает --socket=x11
```

Частые добавки: `--share=network`, `--socket=pulseaudio` (звук), `--allow=bluetooth`, `--talk-name=org.kde.StatusNotifierWatcher` (`SystemTrayIcon`).

### Rust-модуль

Генерация cargo-источников (скрипт имеет inline-зависимости, запускается через `uv` без venv; с `python3` — сначала `aiohttp`, `tomlkit`; без `-o` пишет `generated-sources.json`):

```bash
curl -O https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py
uv run flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json
```

Модуль приложения:

```yaml
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
modules:
  - name: your-app
    buildsystem: simple
    build-options:
      append-path: /usr/lib/sdk/rust-stable/bin
      env:
        CARGO_HOME: /run/build/your-app/cargo
        CARGO_NET_OFFLINE: "true"
    build-commands:
      - cargo --offline fetch --manifest-path Cargo.toml --verbose
      - cargo build --release --offline
      - install -Dm0755 target/release/your-app ${FLATPAK_DEST}/bin/your-app
    sources:
      - type: git
        path: ./
        branch: HEAD     # строит текущий коммит чекаута
      - cargo-sources.json
```

### Skia renderer во Flatpak

Skia (большая C++-библиотека) обычно скачивается прекомпилированной, но в sandbox сети нет — компилируется из исходников (сотни МБ источников в манифесте). Скрипт `flatpak-skia-generator.py` (из `scripts/` репозитория Slint) находит нужную Skia-ревизию и пиннит её зависимости по коммитам; запуск из корня проекта при изменении зависимостей (`python3 flatpak-skia-generator.py`, только stdlib). Четыре добавки:

```yaml
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
  - org.freedesktop.Sdk.Extension.llvm22     # clang и libclang для bindings generator
build-options:
  append-path: /usr/lib/sdk/rust-stable/bin:/usr/lib/sdk/llvm22/bin
cleanup:
  - /bin/gn                                   # gn нужен только при сборке Skia
modules:
  - name: gn
    buildsystem: simple
    build-commands:
      - python3 build/gen.py --out-path=out --allow-warnings
      - ninja -C out gn
      - install -Dm0755 out/gn ${FLATPAK_DEST}/bin/gn
    sources:
      - type: git
        url: https://gn.googlesource.com/gn.git
        commit: b2afae122eeb6ce09c52d63f67dc53fc517dbdc8
        disable-shallow-clone: true           # gn берёт версию из тега
  - name: your-app
    # ...
    build-options:
      env:
        SKIA_SOURCE_DIR: /run/build/your-app/deps/skia-src   # компилировать, а не скачивать
        LIBCLANG_PATH: /usr/lib/sdk/llvm22/lib
        SKIA_GN_COMMAND: /app/bin/gn
    sources:
      # ...
      - skia-sources.json
```

Сборка Skia долгая; все входы запиннены — воспроизводимо и на всех архитектурах runtime. Для FemtoVG: убрать `llvm22`, модуль `gn`, `cleanup`, три Skia-переменных, `skia-sources.json`.

C++-вариант: Slint и Corrosion — git-источники, Slint собирается модулем `slint-cpp` (`buildsystem: cmake-ninja`, `subdir: api/cpp`) в `/app`; `config-opts`: `-DCMAKE_INSTALL_LIBDIR=lib`, `-DFETCHCONTENT_SOURCE_DIR_CORROSION=...`, `-DSLINT_FEATURE_INTERPRETER=OFF`, `-DSLINT_FEATURE_TESTING=OFF`; Skia — `-DSLINT_FEATURE_RENDERER_SKIA=ON` + тот же gn/llvm22-набор. lockfile crates — из `build/_deps/slint-src/Cargo.lock` того же чекаута, что pin ревизии (иначе cargo не разрешит зависимости). Node.js-вариант: готовый SEA-файл, addon и `.slint` в `dist` (источник `type: dir`); копируются в `${FLATPAK_DEST}/lib/your-app/`, линк из `bin`.

### Иконки, .desktop, metainfo

`.desktop` (установка в `${FLATPAK_DEST}/share/applications/`):

```ini
[Desktop Entry]
Version=1.0
Type=Application
Terminal=false
Exec=your-app                        # = command из yaml
Name=Your App
Icon=com.yourorganization.YourApp    # = Flatpak package ID
```

Проверка `desktop-file-validate` из Freedesktop SDK. Иконки: `.png` в `${FLATPAK_DEST}/share/icons/hicolor/WIDTHxHEIGHT/apps/` (до 512), `.svg` в `.../hicolor/scalable/apps/`; имя = package ID. Минимальный `.metainfo.xml` (в `${FLATPAK_DEST}/share/metainfo/`): `<component type="desktop-application">` с `<id>` = package ID, `<name>`, `<summary>`, `<categories>`, `<keywords>`, `<developer>`, `<icon type="stock">`, `<metadata_license>`, `<project_license>`, `<description>`, `<url type="homepage">`, `<launchable type="desktop-id">`, `<content_rating type="oars-1.1"/>`, `<releases>`. Валидация: `flatpak run --command=appstreamcli org.flatpak.Builder validate --no-net com.yourorganization.YourApp.metainfo.xml`. Flathub требует хотя бы один `<screenshots>` (пустая секция валидацию не проходит).

### Сборка, запуск, экспорт

```bash
flatpak-builder --user --install --force-clean --install-deps-from=flathub \
    build-dir com.yourorganization.YourApp.yml
flatpak run com.yourorganization.YourApp
```

Первый билд качает пару ГБ; кэш — `.flatpak-builder` (в `.gitignore` вместе с генерированными sources). Передача другим:

```bash
flatpak-builder --user --force-clean --repo=repo build-dir com.yourorganization.YourApp.yml
flatpak build-bundle repo com.yourorganization.YourApp.flatpak com.yourorganization.YourApp \
    --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo
```

Установка: `flatpak install ./com.yourorganization.YourApp.flatpak`. Bundle — снапшот (`flatpak update` его не обновляет); для обновлений раздавать `repo` по HTTPS как remote.

Источник: docs/astro/src/content/docs/guide/platforms/desktop/packaging/linux.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/packaging/linux.md

## Packaging: macOS

Два пути: [Mac App Store](https://www.apple.com/app-store/) и direct distribution; Slint поддерживает оба через стандартные Xcode-проекты. Вне App Store нужно членство в [Apple Developer Program](https://developer.apple.com/programs/) — иначе только self-sign для локальной разработки. Пререквизиты: Mac с [Xcode](https://developer.apple.com/xcode/); [XcodeGen](https://github.com/yonaskolb/XcodeGen); Rust + таргет (напр. `aarch64-apple-darwin`); Developer Program для signing/notarization/App Store.

### Xcode-проект через XcodeGen

Проект генерируется из YAML-спеки `project.yml` и **не коммитится** — правится YAML и регенерируется (`xcodegen generate --spec project.yml --use-cache`; без изменений спеки проект не трогается). Предупреждения Xcode «project is out of date» — ожидаемы. Cargo-сборка делегируется скрипту `scripts/build_macos_app_with_cargo.bash` из репозитория Slint (`chmod +x`); Xcode передаёт `TARGET_BUILD_DIR`/`EXECUTABLE_PATH`, `--profile` выбирает Cargo-профиль, остальные аргументы — в `cargo build`; билд в `target/xcode-cargo/` (по `MACOSX_CARGO_TARGET_DIR_NAME`/bundle id/бинарнику), чтобы не конфликтовать с обычным `cargo build`.

```yaml
name: My Slint App
options:
  deploymentTarget:
    macOS: "12.0"
settings:
  ENABLE_HARDENED_RUNTIME: YES
targets:
  My Slint App:
    type: application
    platform: macOS
    deploymentTarget: "12.0"
    scheme: {}
    settings:
      base:
        PRODUCT_BUNDLE_IDENTIFIER: com.example.my-slint-app
        DEVELOPMENT_TEAM: ABCDE12345
        ASSETCATALOG_COMPILER_APPICON_NAME: AppIcon
    info:
      path: Info.plist
      properties:
        CFBundleDisplayName: My Slint App
        CFBundleExecutable: "$(EXECUTABLE_NAME)"
        # ... CFBundleIdentifier, CFBundlePackageType: APPL, LSMinimumSystemVersion, NSHighResolutionCapable ...
    postCompileScripts:
      - name: Build with Cargo
        script: |
          ./scripts/build_macos_app_with_cargo.bash --bin my-slint-app --profile release
        outputFiles:
          - $(TARGET_BUILD_DIR)/$(EXECUTABLE_PATH)
```

C++: исполняемый в `Contents/MacOS`, `libslint_cpp.dylib` в `Contents/Frameworks`; rpath `install_name_tool -add_rpath @executable_path/../Frameworks ...`, при FetchContent заменить абсолютный путь на `@rpath/libslint_cpp.dylib` (`install_name_tool -change`), ad-hoc переподпись `codesign --sign - --force "My App.app"`. Node.js: addon `slint-ui.darwin-arm64.node` в `MacOS`, ассеты в `Resources` (`slint({ runtimeDir: "../Resources" })` в build.mjs; `output` в sea-config = `My App.app/Contents/MacOS/myapp`); для дистрибуции entitlements с `com.apple.security.cs.allow-jit` и `com.apple.security.cs.allow-unsigned-executable-memory` (Node компилирует JS в рантайме), подпись addon до app, Developer ID.

### Direct distribution (DMG)

Разово: сертификат Developer ID Application в keychain; `xcrun notarytool store-credentials`; спеки/скрипты. Каждый релиз: генерация проекта → build/archive (`xcodebuild`) → подпись bundle с hardened runtime → notarization → stapler + валидация → DMG (`hdiutil`) → подпись DMG → notarization DMG → stapler DMG → проверка (`spctl`). Пример notarization:

```sh
hdiutil create -volname "My App" -srcfolder "$APP" -format UDZO myapp.dmg
codesign --timestamp --sign "Developer ID Application: Your Name" myapp.dmg
xcrun notarytool submit myapp.dmg --keychain-profile notary --wait
xcrun stapler staple myapp.dmg
```

### TestFlight и Mac App Store

TestFlight — беты (не production-канал; store signing через App Store Connect). App Store: архив через Xcode/Xcode Cloud, затем review в App Store Connect. [Xcode Cloud](https://developer.apple.com/xcode-cloud/) встроен в Xcode/App Store Connect (есть бесплатные compute-часы в членстве); требует Xcode-проект файла — без коммита `.xcodeproj` его создаёт `ci_scripts/ci_post_clone.sh` (brew install xcodegen; rustup; `xcodegen generate --spec project.yml --use-cache`; репозиторий через `CI_PRIMARY_REPOSITORY_PATH`).

**Коммитить:** `project.yml`, Cargo build-скрипт, иконки/entitlements/launch assets/ресурсы, скрипты package/sign/notarize/verify. **Не коммитить:** сгенерированный `.xcodeproj` — регенерировать из YAML.

Источник: docs/astro/src/content/docs/guide/platforms/desktop/packaging/macos.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/packaging/macos.md

## Web / Wasm

Rust- и C++-приложения кросс-компилируются в WebAssembly и работают в браузере. Rust — Winit backend + FemtoVG renderer; C++ — сборка [Emscripten](https://emscripten.org), Emscripten backend Slint с FemtoVG или software renderer. Рендеринг в HTML `<canvas>` через [WebGL](https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API), без DOM и CSS. Ограничения: свой text rendering (без браузерного); accessibility (screen readers) недоступна; UI не ведёт себя как типичное веб-приложение (нет стандартных HTML-элементов). Браузер **не рекомендуется** для general-purpose веб-приложений; подходит для демо/примеров без установки, приложений с вебом не как основной платформой, инструментов/дашбордов, где native-style rendering важнее веб-интеграции.

### Rust

`Cargo.toml`: crate type `"cdylib"` + `wasm-bindgen` для wasm-таргета:

```toml
[lib]
#...
crate-type = ["cdylib"]

[target.'cfg(target_family = "wasm")'.dependencies]
wasm-bindgen = { version = "0.2" }
```

Точка входа — `wasm_bindgen(start)`; UI как обычно:

```rust
#[cfg(target_family = "wasm")]
use wasm_bindgen::prelude::*;

slint::include_modules!(); // or slint!(...)

#[cfg_attr(target_family = "wasm", wasm_bindgen(start))]
pub fn main() {
    // Usual application code
    let main_window = MainWindow::new().unwrap();
    main_window.run().unwrap();
}
```

Сборка [wasm-pack](https://wasm-bindgen.github.io/wasm-pack/): `wasm-pack build --release --target web` → `pkg/` с `.wasm` и `.js`. В HTML нужен `<canvas>` с `id = "canvas"`:

```html
<canvas id="canvas"></canvas>
<script type="module">
  import init from "./pkg/YOUR_APPLICATION.js";
  init();
</script>
```

Многие браузеры грузят `.wasm` только в trusted contexts: при permission errors раздавать файлы веб-сервером, а не с файловой системы.

### C++ (Emscripten)

Стандартный CMake-проект под тулчейн Emscripten. Пререквизиты: Emscripten SDK; `rustup target add wasm32-unknown-emscripten`; CMake 3.21+ (опц. Ninja). При конфигурации тулчейном Emscripten `CMakeLists.txt` Slint автоматически: собирает Slint под `wasm32-unknown-emscripten` статической библиотекой; включает FemtoVG на WebGL 2 и software renderer; встраивает изображения/шрифты; добавляет link options в `Slint::Slint`. `main()` не меняется; `run()` передаёт управление браузеру и не возвращается — код после не выполняется. Caution: без поддержки исключений (дефолт Emscripten) — не передавать `-fexceptions`/`-fwasm-exceptions`: выход из `main()` идёт через JavaScript exception, и код с исключениями выполнит деструкторы в `main()`, разрушив окно.

HTML от Emscripten (свой вариант: `<canvas id="canvas">` + загрузка `my_app.js`; Slint подгоняет canvas под окно, размер может задать страница через `style`, напр. `width: 100%; height: 100vh`):

```cmake
add_executable(my_app main.cpp)
if(EMSCRIPTEN)
    set_target_properties(my_app PROPERTIES SUFFIX ".html")
endif()
```

```bash
emcmake cmake -S . -B build-web -GNinja -DCMAKE_BUILD_TYPE=Release
cmake --build build-web
python3 -m http.server -d build-web   # открыть my_app.html
```

Software renderer вместо FemtoVG — `SLINT_BACKEND` до старта:

```js
var Module = {
    preRun: [() => { ENV.SLINT_BACKEND = "emscripten-software"; }],
};
```

Исключить FemtoVG: `-DSLINT_FEATURE_RENDERER_FEMTOVG=OFF`. Ограничения Emscripten backend (пока): одно окно (рендер в canvas); Slint interpreter недоступен; copy/paste и IME не поддерживаются.

Источник: docs/astro/src/content/docs/guide/platforms/web.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/web.md

## Backends & Renderers: общая модель

Backend — модуль, инкапсулирующий взаимодействие с ОС (прежде всего windowing subsystem). Можно скомпилировать несколько; один выбирается в рантайме на старте. Возможна сборка без встроенных бэкендов и свой backend (platform abstraction + window adapter interfaces). Порядок выбора: (1) свой backend программно; (2) `SLINT_BACKEND`; (3) перебор: `qt`, `winit`, `linuxkms`.

| Backend Name | Description                                                                                             | Built-in by Default |
|--------------|---------------------------------------------------------------------------------------------------------|---------------------|
| qt           | The Qt library is used for windowing system integration, rendering, and native widget styling.          | No                  |
| winit        | The [winit](https://docs.rs/winit/latest/winit/) library is used to interact with the windowing system. | Yes                 |
| linuxkms     | Linux's KMS/DRI infrastructure is used for rendering. No windowing system or compositor is required.    | No                  |

Backend выбирает renderer; переопределение — имя через дефис в `SLINT_BACKEND`: `SLINT_BACKEND=winit-software`, `SLINT_BACKEND=linuxkms-skia`. Включение renderer'ов: Rust — Cargo-фичи `renderer-*`; C++ — CMake `SLINT_FEATURE_RENDERER_*`; Node.js/Python — все renderer'ы встроены в пакеты.

### Renderers

| Renderer | Ускорение | Доступен в | Особенности |
|----------|-----------|------------|-------------|
| Qt Renderer | Нет (software, QPainter) | Только Qt backend | Software rendering, no GPU acceleration |
| Software | Нет | `no_std`, Winit, LinuxKMS; публичные Rust и C++ API | Портативный, лёгкий; partial rendering; line-by-line rendering; подходит для MCU |
| FemtoVG | OpenGL (обязателен); `renderer-femtovg-wgpu` — Metal, Vulkan, Direct3D через wgpu | Winit, LinuxKMS; публичный Rust API | Переносимый; качество текста/path иногда субоптимальное |
| Vello | Metal, Vulkan, Direct3D через compute pipelines [Vello](https://github.com/linebender/vello) на WGPU | Winit, LinuxKMS | **Experimental**: никогда не выбирается автоматически, даже если единственный скомпилированный; включать `SLINT_BACKEND=winit-vello` / `linuxkms-vello`; нужен GPU с compute shaders, software fallback нет |
| Skia | OpenGL, Metal, Vulkan, Direct3D | Winit, LinuxKMS; публичный C++ API | Продвинутое GPU-ускорение; тяжёлый disk-footprint |

Ограничения Software renderer (пока не реализовано): нет rotations/scaling; нет text stroking/outlining в bitmap/embedded шрифтах; `Path` при line-by-line rendering не рисуется (только в буфер). Text rendering ограничен западными письменностями. `Path` в `no_std` требует feature `software-renderer-path`. FemtoVG на Windows: прозрачные окна с `renderer-femtovg-wgpu` требуют Direct3D (Vulkan-драйверы там в основном только opaque windows) — `require_d3d()` на `BackendSelector` или `WGPU_BACKEND=dx12`.

### Troubleshooting Skia

| Симптом | Причина / решение |
|---------|-------------------|
| clang-cl: `cannot specify '/Fo...obj' when compiling multiple source files` + `'linker' input unused` (Windows) | Путь Skia sources (в `CARGO_HOME`) с пробелами (логин с пробелом → `%HOMEPATH%\.cargo`). `CARGO_HOME` без пробелов, напр. `c:\cargo_home` |
| `GetFullPathNameA(...): The filename or extension is too long` + ninja fail (Windows) | Skia-билд ограничен 260 символами пути. Приблизить к корню: `CARGO_TARGET_DIR=c:\t`, `CARGO_HOME=c:\cargo_home` |
| `gnu/stubs-soft.h file not found` (ARMv7 hard-float) | Чувствительность к флагам floating point ABI (`-mfloat-abi=hard`). `BINDGEN_EXTRA_CLANG_ARGS` с теми же флагами, что у C++ компилятора (для Yocto SDK — `OECORE_TUNE_CCARGS`) |
| `linking with link.exe failed: exit code: 1120`, unresolved `__std_init_once_begin_initialize_clr` / `__std_find_trivial_8` | Нужен Microsoft Visual Studio 2022 с последними патчами |
| macOS: `xcrun: error: unable to lookup item 'PlatformVersion'` | Не поддерживается Xcode command line tools. Один раз: `sudo xcode-select -switch /Applications/Xcode.app/Contents/Developer` |
| Yocto: `unknown target arm-org-linux-gnueabi` | Комбинация обновлений crate `cc` и Skia bindings. Workaround: `cargo update -p cc --precise 1.1.31` |
| Windows: `.exe` завершается сразу без ошибки | Вероятно нет MSVC runtime — [Microsoft Visual C++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist) |

Источник: docs/astro/src/content/docs/guide/backends-and-renderers/backends_and_renderers.mdx — https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers.md

## Winit Backend

Библиотека [winit](https://docs.rs/winit/latest/winit/) для оконной системы. Поддержка практически всех актуальных ОС: macOS, Windows, Linux (Wayland и X11). Renderer'ы (выбор через `SLINT_BACKEND`):

| Renderer name  | Supported/Required Graphics APIs                  | `SLINT_BACKEND` value |
| -------------- | ------------------------------------------------- | ---------------------- |
| FemtoVG        | OpenGL                                            | `winit-femtovg`        |
| FemtoVG (WGPU) | Metal, Direct3D, Vulkan with (http://wgpu.rs)     | `winit-femtovg-wgpu`   |
| Skia           | OpenGL, Metal, Direct3D, Software-rendering       | `winit-skia`           |
| Skia Software  | Software-only rendering with Skia                 | `winit-skia-software`  |
| Skia OpenGL    | OpenGL rendering with Skia (not supported on iOS) | `winit-skia-opengl`    |
| software       | Software-rendering, no GPU required               | `winit-software`       |

Без явного выбора: Skia (если включена при компиляции) → FemtoVG → software.

| Name               | Accepted Values | Description                                        |
| ------------------ | --------------- | -------------------------------------------------- |
| `SLINT_FULLSCREEN` | any value       | Если задана, каждое окно открывается в fullscreen. |

### Linux Dependencies

Требуется X11 или Wayland; включение/отключение каждого — features `backend-winit-x11` / `backend-winit-wayland` (вместо `backend-winit`). Runtime-зависимости X11: libx11-xcb, xinput, libxcursor, libxkbcommon-x11, libx11:

```sh
sudo apt install libx11-xcb-dev xinput libxcursor-dev libxkbcommon-x11-dev libx11-dev
```

Источник: docs/astro/src/content/docs/guide/backends-and-renderers/backend_winit.md — https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit.md

## Qt Backend

[Qt](https://www.qt.io) для оконной системы, рендеринга и native widget styling. Поддержка практически всех актуальных ОС: macOS, Windows, Linux (Wayland и X11), прямой full-screen через KMS или проприетарные драйверы. Только software rendering — любой графический драйвер, без GPU-ускорения. Не включён по умолчанию: Rust feature `backend-qt`; CMake `SLINT_FEATURE_BACKEND_QT`. Наличие Qt на компиляции определяет crate qttypes (переменные окружения для установки Qt — в документации qttypes). Переменная `SLINT_FULLSCREEN` — как у Winit (любое значение → каждое окно fullscreen).

Источник: docs/astro/src/content/docs/guide/backends-and-renderers/backend_qt.mdx — https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_qt.md

## LinuxKMS Backend

Только Linux; без оконной системы (Wayland/X11). Рендеринг и ввод напрямую: OpenGL via KMS/DRI; Vulkan via wgpu и Vulkan KHR Display Extension или GBM buffers; DRM dumb buffers для software rendering + legacy LinuxFB; libinput/libudev для ввода (optional); libseat для GPU/input device без root (optional). **Статус: experimental** — мало тестирования на разных устройствах, есть known issues (label `a:backend-linuxkms`).

### Dependencies

pkg-config находит системные библиотеки выбранных фич (ни одна не нужна всем конфигурациям):

| pkg-config package name | Package name on Debian based distros | Needed for                                          |
|-------------------------|--------------------------------------|-----------------------------------------------------|
| `gbm`                   | `libgbm-dev`                         | FemtoVG и Skia renderers на OpenGL и Vulkan         |
| `libseat`               | `libseat-dev`                        | libseat support                                     |
| `libinput`              | `libinput-dev`                       | libinput support                                    |
| `libudev`               | `libudev-dev`                        | libinput support                                    |
| `xkbcommon`             | `libxkbcommon-dev`                   | libinput support                                    |
| `libdlmclient`          | часть [drm-lease-manager](https://github.com/AGLExport/drm-lease-manager) | drm-lease-manager support |

Software renderer не нуждается ни в одной (DRM dumb buffers, без C-библиотеки). Шрифты отдельно: fontconfig (`libfontconfig-dev`) — во всех конфигурациях.

### Selecting libseat and libinput

Rust: `default-features = false`, фича `compat-1-18`, затем `backend-linuxkms` + нужные возможности:

| Cargo features                                           | libseat | libinput |
|------------------------------------------------------------|---------|----------|
| `backend-linuxkms`                                         | no      | no       |
| `backend-linuxkms-libseat`                                 | yes     | no       |
| `backend-linuxkms-libinput`                                | no      | yes      |
| `backend-linuxkms-libseat` и `backend-linuxkms-libinput`   | yes     | yes      |

```toml
[dependencies]
slint = { version = "1.19.0", default-features = false, features = [
    "compat-1-18",
    "backend-linuxkms",
    "backend-linuxkms-libinput",
    "renderer-software",
] }
```

С default features включён `compat-1-2`, и `backend-linuxkms` тянет libseat и libinput (как до Slint 1.18). `backend-linuxkms-noseat` **deprecated** → `backend-linuxkms-libinput` (та же комбинация). C++: `SLINT_FEATURE_BACKEND_LINUXKMS` (обе библиотеки), `SLINT_FEATURE_BACKEND_LINUXKMS_LIBSEAT` / `SLINT_FEATURE_BACKEND_LINUXKMS_LIBINPUT` (включают backend сами и комбинируются); `SLINT_FEATURE_BACKEND_LINUXKMS_NOSEAT` **deprecated** → `..._LIBINPUT`. Пример: `cmake -DSLINT_FEATURE_BACKEND_LINUXKMS=ON ..`.

### Device Access With libseat

libseat управляет доступом к GPU/input devices через seat manager (logind, seatd) и виртуальной консолью. Без libseat — запуск от пользователя с доступом к input и DRM/KMS device files (обычно root). При работающем event loop с libinput Slint отключает клавиатуру активной консоли (нажатия не доходят до shell) и при рендеринге в legacy framebuffer (`/dev/fb0`) переводит консоль в graphics mode. При выходе event loop (включая unwind при panic) Slint восстанавливает консоль (сброс очереди ввода, режим клавиатуры, text mode); пойманные panics и panics в других потоках — нет; при неудаче — warning и продолжение. Также восстановление по `SIGINT`/`SIGTERM`/`SIGHUP` (свои обработчики — до старта event loop; отключить — `SLINT_KMS_NO_SIGNAL_HANDLER=1`). `SIGKILL` и aborting panics не восстанавливают: из SSH — `sudo chvt 2` или `sudo kbd_mode -f -u -C /dev/tty1`.

### Input Events With libinput

Без libinput приложение рендерит, но не получает события ввода; недоступен шорткат Ctrl+Alt+Backspace — завершать event loop из таймера или другого потока.

### Renderers (LinuxKMS)

| Renderer name  | Required Graphics APIs | `SLINT_BACKEND` value |
|----------------|------------------------|------------------------|
| FemtoVG        | OpenGL ES 2.0          | `linuxkms-femtovg`     |
| FemtoVG (wgpu) | Vulkan                 | `linuxkms-femtovg-wgpu`|
| Skia           | OpenGL ES 2.0, Vulkan  | `linuxkms-skia-opengl` или `linuxkms-skia-vulkan` |
| Skia software  | None                   | `linuxkms-skia-software` |
| Software       | None                   | `linuxkms-software`    |

Skia Vulkan и FemtoVG wgpu показывают кадры через Vulkan KHR Display Extension (при `VK_EXT_acquire_drm_display`), иначе GBM buffers + DRM page flip; `SLINT_KMS_WGPU_DMABUF` (любое значение) форсирует GBM даже при наличии extension. Rust feature `renderer-skia-software` + Linux KMS backend feature — CPU-путь Skia без GPU renderer.

### Display Selection

Все renderer'ы используют DRM для выходов. Дефолт — первый подключённый дисплей в preferred mode; без preferred — сохраняется текущий (консоль/boot splash), иначе наибольшее разрешение с наибольшим refresh rate. `SLINT_DRM_OUTPUT`: `list` печатает выходы (`eDP-1 (connected: true)` ...), затем имя (`DP-3`). `SLINT_DRM_MODE`: `list` — список режимов (`Index: 4 Width: 1920 Height: 1080 Refresh Rate: 60`), индекс (`4`), `WIDTHxHEIGHT` (`1920x1080`; должен совпадать с advertised mode, custom не создаётся; при совпадениях — preferred, затем наибольший refresh) или с частотой (`1920x1080@50`). Недоступное разрешение ломает DRM init; software renderers могут откатиться на legacy framebuffer, где настройка не действует.

### DRM Leasing

Вместо открытия карты из `/dev/dri` — pre-leased DRM device (lease даёт конкретные connector/CRTC/planes); так Slint работает под [AGL drm-lease-manager](https://github.com/AGLExport/drm-lease-manager). `SLINT_DRM_LEASE_FD` — номер открытого наследованного DRM lease descriptor (backend берёт во владение, пропускает `/dev/dri` scan и `SLINT_DRM_OUTPUT`). Либо lease по имени: Cargo feature `backend-linuxkms-libdlmclient` (CMake `SLINT_FEATURE_BACKEND_LINUXKMS_LIBDLMCLIENT`; линкует `libdlmclient` через pkg-config; без библиотеки — warning и фича бездействует) + `SLINT_DRM_LEASE_NAME` (напр. `card0-HDMI-A-1`); `SLINT_DRM_LEASE_FD` приоритетнее.

### Configuring the Keyboard

Дефолт — US модель и раскладка. Переменные: `XKB_DEFAULT_LAYOUT` (список раскладок), `XKB_DEFAULT_MODEL` (модель), `XKB_DEFAULT_VARIANT` (вариант на раскладку), `XKB_DEFAULT_OPTIONS` (layout-independent комбинации) — коды в [xkeyboard-config(7)](https://manpages.debian.org/testing/xkb-data/xkeyboard-config.7.en.html).

### Display Rotation

`SLINT_KMS_ROTATION` — поворот рендеринга: `0`, `90`, `180`, `270`. Touch events не вращаются: для тачскрина — libinput `LIBINPUT_CALIBRATION_MATRIX` через udev-правила, напр. 90° по часовой:

```bash
echo 'ENV{LIBINPUT_CALIBRATION_MATRIX}="0 -1 1 1 0 0"' > /etc/udev/rules.d/libinput.rules
udevadm control --reload-rules
udevadm trigger
```

### Legacy LinuxFB Interface

Для software rendering предпочтительны DRM dumb buffers; при их отсутствии fallback на legacy framebuffer (`/dev/fbX`). Только legacy framebuffer: `SLINT_BACKEND_LINUXFB=1`.

Источник: docs/astro/src/content/docs/guide/backends-and-renderers/backend_linuxkms.mdx — https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_linuxkms.md

## Embedded (компактно)

**Embedded Linux:** нужен современный Linux userspace с работающими OpenGL ES 2.0+ или Vulkan драйверами. Проверено: Yocto (C++ — рецепты [meta-slint](https://github.com/slint-ui/meta-slint); Rust — из коробки), BuildRoot, Torizon. Torizon OS 6.0+ (Toradex, приложения в docker): прекомпилированные демо-контейнеры на ghcr.io — `torizon-demos-arm64` (software rendering) и GPU-варианты `torizon-demos-arm64-imx8`, `-am62`, `-imx95`; демо идут прямо на linux/kms без Weston; запуск `docker run --privileged --user=torizon` с bind-mounts `/dev`, `/tmp`, `/run/udev` и device_cgroup_rules для tty/input/dri; демо аргументом: home-automation (default), energy-monitor, printerdemo, gallery, slide_puzzle, opengl_underlay, carousel, todo, weather-demo.

**Microcontrollers (MCU):** platform abstraction Slint встраивается в любое Rust/C++ MCU-окружение — разработчик подаёт input events и выводит пиксели во frame-/linebuffer. Rust: crate `mcu-board-support` (не на crates.io — git-версии `slint`, `slint-build`, `mcu-board-support`); `#![no_std]`-main с атрибут-макросом `#[mcu_board_support::entry]`, вызовом `mcu_board_support::init()` перед созданием UI, `MainWindow::new().run()` и завершением `panic!("The event loop should not return")`; в `build.rs` обязателен `slint_build::print_rustc_flags().unwrap()`.

Проверенные платы (демо `demos/printerdemo_mcu`, команды из корня чекаута Slint):

| Плата | Таргет / инструменты | Примечания |
|-------|----------------------|------------|
| Espressif ESP32-S3-Box-3 | ESP Rust Toolchain + `espflash`; `--target xtensa-esp32s3-none-elf`, фича `mcu-board-support/esp32-s3-box-3` | `CARGO_PROFILE_RELEASE_OPT_LEVEL=s` |
| ST STM32H735G-DK | probe-rs; `--target=thumbv7em-none-eabihf`, runner `probe-rs run --chip STM32H735IGKx` | |
| Raspberry Pi Pico | `thumbv6m-none-eabi`, фича `mcu-board-support/pico-st7789`; прошивка [elf2uf2-rs](https://github.com/jonil/elf2uf2-rs) (bootsel) или probe-rs + `flip-link` | Только Rust; debug не влезает во flash — профиль `release-with-debug` |
| Raspberry Pi Pico 2 | `thumbv8m.main-none-eabihf`, фича `mcu-board-support/pico2-st7789`; прошивка [picotool](https://github.com/raspberrypi/picotool) | Только Rust |

C++: шаблоны для плат вендоров (STM32H735G-DK, STM32H747I-DISCO — zip из релизов; ESP32 — компонент на Espressif Documentation site). Прочие платформы — по запросу.

Источник: docs/astro/src/content/docs/guide/platforms/embedded.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/embedded.md

## Mobile (компактно)

Rust и C++ для Android и iOS. UI как для desktop, но учитывать: маленький экран, отсутствие аппаратной клавиатуры, touch-ввод.

### General

- **Safe area:** зона, где пользователь гарантированно может взаимодействовать с UI (инсет от оверлеев: статус-бар, «notch», навигационные кнопки Android); меняется в рантайме. Свойство `safe-area-insets` элемента `Window` (`left`/`top`/`right`/`bottom`).
- **Виртуальная клавиатура:** Slint сам открывает/скрывает её при фокусе text input; показывает ОС. Свойства `virtual-keyboard-position` и `virtual-keyboard-size` на `Window`; видна, если `virtual-keyboard-size.width * virtual-keyboard-size.height > 0`. Android определяет клавиатуру как inset окна, iOS как rectangle — Slint унифицирует; возможны edge cases с кастомными клавиатурами.
- **Поле ввода поверх клавиатуры:** сфокусированный элемент ищет scrollable area (`Flickable`) по цепочке родителей до окна и скроллит с минимальным offset (overscroll чинится при скрытии). Практика: поле ввода в `ScrollView` (не обязательно прямой родитель `LineEdit`).
- **Layout:** touch-ввод не пиксельно-точный — крупные области и достаточные отступы; Slint не помогает, рекомендованы Apple HIG и Google Design for Android.

### Android

Rust: crate [android-activity](https://github.com/rust-mobile/android-activity), реэкспорт `slint::android::android_activity`. Проект — library crate (`[lib] crate_type = ["cdylib"]`) + feature `backend-android-activity-06` (включать безусловно безопасно):

```toml
[dependencies]
slint = { version = "1.20.0", features = ["backend-android-activity-06"] }
```

Точка входа (события — `slint::android::init_with_event_listener` вместо `init`, тип `android_activity::PollEvent`):

```rs
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).unwrap();
    let main_window = ...; // window generated by the Slint macros
    main_window.run().unwrap();
}
```

C++: CMake-проект + Gradle-обёртка в `android/`; на Android — shared library (`add_library(app SHARED main.cpp)`); при NDK-тулчейне CMakeLists автоматически мапит ABI на Rust-таргет и выбирает Android backend + renderer. Entry point C++ — `slint_main` (`extern "C"`, Slint сам даёт `android_main`); guard `#ifdef __ANDROID__` для общего `main.cpp`. В `AndroidManifest.xml` — `android.app.NativeActivity`, `android:hasCode="false"`, meta-data `android.app.lib_name` = имя CMake-библиотеки (несовпадение — краш `couldn't find "libapp.so"`). `minSdk = 26` (минимум backend), `compileSdk/targetSdk = 35`, NDK r30+ (прекомпилированный Skia требует C++ standard library r30+; старее — краш на старте; обход `FORCE_SKIA_BUILD=1`, `ndkVersion` в Gradle). Rust-таргеты: `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `i686-linux-android`; переменные `ANDROID_HOME`, `ANDROID_NDK_ROOT`; логи `adb logcat -s "slint"`.

Инструменты сборки Rust-приложения (NativeActivity обязательна; Android Studio не нужен):

| Инструмент | Роль | Команда |
|------------|------|---------|
| cargo-apk2 | build+sign+install APK из `Cargo.toml`, может компилировать Java/Kotlin; манифест в `[package.metadata.android...]` | `cargo apk2 run --target aarch64-linux-android --lib` |
| cargo-apk | генерирует манифест (включая NativeActivity) из `Cargo.toml` | `cargo apk run --target aarch64-linux-android --lib` |
| cargo-ndk + Gradle | только native library в `jniLibs`; Gradle/Studio пакует (для Java/Kotlin и AAB для Google Play) | `cargo ndk -t arm64-v8a -o app/src/main/jniLibs build --release --lib` |
| xbuild | Android и iOS; релиз на crates.io (0.2.0) устарел — из git (`cargo install --git https://github.com/rust-mobile/xbuild.git`, утилита `x`) | `x devices`, `x run --device <id>`, `x build --platform android --arch arm64 --format apk --release` |

C++ сборка: `./gradlew installDebug`; release `./gradlew assembleRelease` (APK в `app/build/outputs/apk/release/`); несколько ABI — `abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")` (+ Rust-таргеты, каждая ABI — отдельная компиляция). Краши на старте: `dlopen failed: cannot locate symbol __ndk1...` — NDK старше r30; не совпало имя библиотеки в манифесте и CMake; нет `slint_main` (`extern "C"`); API level < 26. Skia требует `clang` на хосте.

### iOS

Rust и C++ кросс-компилируются на iPhone/iPad/симуляторы; реализация — Winit backend + Skia Renderer. Пререквизиты: macOS, Xcode, Rust + таргеты `aarch64-apple-ios` и `aarch64-apple-ios-sim`; Rust: [Xcodegen](https://github.com/yonaskolb/XcodeGen); C++: CMake 3.21+ (опц. Ninja).

Rust: `cargo build --target=aarch64-apple-ios`; `project.yml` для Xcodegen (platform iOS, deploymentTarget "13.0") делегирует сборку cargo скрипту `build_for_ios_with_cargo.bash` из репозитория Slint (запускается с именем бинарника cargo). Ключевые записи `Info.plist`: `CADisableMinimumFrameDurationOnPhone: true` (иначе iPhone ограничен 60 fps даже на ProMotion 120; iPad не задет) и `UIApplicationSceneManifest` с `SlintWindowSceneDelegate` — scene lifecycle, **требуемый iOS 27** (без него приложение не запустится); delegate предоставляется winit backend Slint, запись не менять (фон — Apple TN3187). Затем `xcodegen` и открытие `.xcodeproj` в Xcode.

C++: при `CMAKE_SYSTEM_NAME=iOS` CMakeLists автоматически мапит SDK/архитектуру на Rust-таргет, собирает Slint статической библиотекой со Skia на Metal и встраивает изображения/шрифты. App bundle:

```cmake
if(IOS)
    add_executable(my_app MACOSX_BUNDLE main.cpp)
    set_target_properties(my_app PROPERTIES
        MACOSX_BUNDLE_INFO_PLIST ${CMAKE_CURRENT_SOURCE_DIR}/ios/Info.plist.in
        MACOSX_BUNDLE_GUI_IDENTIFIER com.company.myapp
        MACOSX_BUNDLE_BUNDLE_NAME "My App"
        MACOSX_BUNDLE_BUNDLE_VERSION 1
        MACOSX_BUNDLE_SHORT_VERSION_STRING 1.0)
else()
    add_executable(my_app main.cpp)
endif()
```

`ios/Info.plist.in` — с тем же `UIApplicationSceneManifest`/`SlintWindowSceneDelegate`. Симулятор: `cmake -S . -B build-ios-sim -GNinja -DCMAKE_SYSTEM_NAME=iOS -DCMAKE_OSX_SYSROOT=iphonesimulator -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=15.0`, затем `xcrun simctl install booted build-ios-sim/my_app.app` и `xcrun simctl launch booted com.company.myapp`. Устройство — `-GXcode`, `iphoneos`, `-DCMAKE_XCODE_ATTRIBUTE_DEVELOPMENT_TEAM=<team id>` (подпись командой).

Источник: docs/astro/src/content/docs/guide/platforms/mobile/general.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/general.md
Источник: docs/astro/src/content/docs/guide/platforms/mobile/android.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/android.md
Источник: docs/astro/src/content/docs/guide/platforms/mobile/ios.mdx — https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/ios.md

## Источники

Файлы из docs/astro/src/content/docs/guide/ репозитория slint-ui/slint (master, c841fb4, 2026-12-05, в разработке 1.20.0):

- platforms/desktop/general.mdx
- platforms/desktop/windows/general.mdx
- platforms/desktop/linux/general.mdx
- platforms/desktop/macos/general.mdx
- platforms/desktop/packaging/general.mdx
- platforms/desktop/packaging/windows.mdx
- platforms/desktop/packaging/linux.mdx
- platforms/desktop/packaging/macos.mdx
- platforms/web.mdx
- backends-and-renderers/backends_and_renderers.mdx
- backends-and-renderers/backend_winit.md
- backends-and-renderers/backend_qt.mdx
- backends-and-renderers/backend_linuxkms.mdx
- platforms/embedded.mdx
- platforms/mobile/general.mdx
- platforms/mobile/android.mdx
- platforms/mobile/ios.mdx

См. также: [slint-rust-setup](slint-rust-setup.md), [slint-rust-window-platform](slint-rust-window-platform.md), [slint-ecosystem](slint-ecosystem.md).
