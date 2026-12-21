**Horizon Bridge**

Мне хотелось попробовать Minecraft на Rust в одиночном мире,
поэтому я сделал свою сборку [Horizon][horizon]

Для игры с уже установленной Minecraft Java 26.3
входить в Microsoft через Bridge не нужно

**Windows x64** 
**Только одиночная игра**

**Как запустить**

[Скачайте .exe](https://github.com/LinkSyne/horizon-bridge/releases/latest/download/Horizon.Bridge.exe)

Если Bridge не нашёл игру, запусти Minecraft Java 26.3 через свой
лаунчер, дождись главного меню и закрой игру

Вернись в Bridge, нажми **Обновить**, затем **Играть**

При первом запуске понадобится интернет и несколько минут
на подготовку моделей, блоков и звуков

Java уже внутри EXE  
Сам Minecraft в сборку не входит

**Как сменить ник**

В главном меню открой настройки, зайди в Accounts, введи ник
и нажми «Сохранить»

Новый ник появится при следующем запуске игры

**Моды**

После установки Bridge готовит новые проверенные моды WASM в фоне
Если нажать «Играть» сразу, в окне будет видно, какой этап сейчас идёт
Кнопка «В меню» оставляет загрузку в фоне

**Где найти миры и журнал**

Открой в проводнике `%LOCALAPPDATA%\Horizon Bridge`

Миры стандартного профиля в `instance\saves`  
Журнал подготовки в `bridge.log`

**Если сломался instances.json**

При запуске Bridge сохраняет повреждённый файл в папке
`%LOCALAPPDATA%\Horizon Bridge\launcher-data`
под именем `instances.corrupt-*.json.bak`

Настройки профилей восстанавливаются из `instances.last-good.json`
Если рабочей копии ещё нет, Bridge использует стандартные настройки
Миры и моды остаются на месте

**Как собрать самому**

Понадобятся Rust для Windows x64 MSVC, JDK 25 и Visual Studio
Build Tools с компонентами C++ и Windows SDK

Открой PowerShell в папке с этим README

**Лаунчер**

```powershell
Push-Location Horizon\launcher
cargo build --release --locked --bin horizon-launcher
Pop-Location
```

Готовый файл `Horizon\launcher\target\release\horizon-launcher.exe`

**Игровой клиент**

```powershell
Push-Location Client
cargo build --release --locked -p horizon-official --bin horizon-official
Pop-Location
```

Готовый файл `Client\target\release\horizon-official.exe`

**Java-обёртка**

```powershell
New-Item -ItemType Directory -Force build\classes | Out-Null
javac -encoding UTF-8 -d build\classes Bridge.java
jar --create --file build\Bridge.jar --main-class Bridge -C build\classes .
```

Эти команды собирают компоненты по отдельности  
Для запуска нужны ещё среда Java, движок и инструменты подготовки
ресурсов, а упаковщик единого EXE в исходники не входит

**Об оригинале**

Спасибо команде [Horizon][horizon] за [лаунчер][launcher] и [клиент][client]

Лицензия исходного проекта LGPL 3.0 или более поздняя версия

Horizon Bridge не связан с Mojang или Microsoft

[horizon]: https://github.com/horizon-rust/horizon
[launcher]: https://github.com/horizon-rust/horizon/tree/7da7e25c748039625d5e870caa77112e8feba167
[client]: https://github.com/horizon-rust/horizon/tree/5e96a111aa47630f54d616c239e6fd3fd12cf7ca
