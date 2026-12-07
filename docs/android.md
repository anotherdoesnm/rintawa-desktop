# Rintawa как Android-приложение: ядро в процессе

Цель: APK, внутри которого живёт ядро Rintawa, а WebView показывает интерфейс из
`web-runtime`. Никаких субпроцессов — Android не даёт исполнять бинарники из
приватной папки приложения.

## Архитектура

```
APK
├─ Rust (lib rintawa_host, lib rintawa_extension_engine)
│   └─ HostRuntime::start(home) + activate_world(...)        ← в фоновом потоке
├─ web-runtime (RTW-пакет, WASM)
│   └─ слушает 127.0.0.1:<port>, отдаёт /shell/<token>       ← в том же процессе
└─ WebView (Tauri Android)
    └─ открывает http://127.0.0.1:<port>/shell/... — URL берётся изнутри
```

Supervisor из `rintawa-desktop/crates/supervisor` на Android **не используется**:
там нет субпроцесса, URL известен сразу после старта композиции.

## Что нужно сделать

1. Экспортировать из `rintawa-host` функцию запуска, пригодную для встраивания:
   `open_home(path) -> HostHome`, `start_runtime(home) -> HostRuntime`,
   выбор/создание мира, цикл `poll_runtime` в отдельном потоке.
2. Кросс-сборка под `aarch64-linux-android`: NDK r27, `cargo ndk -t arm64-v8a`,
   `-C link-arg=-landroid -C link-arg=-llog`.
3. Tauri Android: `cargo tauri android init`, WebView грузит loopback-URL,
   `INTERNET` + `ACCESS_NETWORK_STATE` в манифесте; `usesCleartextTraffic` для
   `127.0.0.1`.
4. Данные приложения: `context.filesDir` как `RINTAWA_HOME`; `.rtw` кладём туда
   из assets при первом запуске.
5. Загрузка `.rtw` из файловой системы — через системный файловый диалог
   (SAF), в приложении это `ACTION_OPEN_DOCUMENT`, а не путь.

## Риски, которые надо проверить первыми

| Риск | Проверка |
| --- | --- |
| wasmtime JIT на Android (исполняемая память) | собрать `rintawa` под arm64, запустить `world-create` + активацию мира на устройстве |
| Компиляция гостей в кэш | второй запуск не должен тратить минуты |
| Секреты | файловый бэкенд проверяет владельцев родителей → на Android нельзя; нужен Keystore-бэкенд |
| Память | wasmtime + zenoh на телефоне: бюджет 4 ГБ, release-профиль |
| Размер APK | ядро + wasmtime ≈ 60–90 МБ на arm64 |

## Порядок работ

1. **Проба**: `cargo ndk -t arm64-v8a build --release -p rintawa`, запуск бинарника
   через `adb push` + `adb shell` (в `/data/local/tmp` исполнять можно), `world-create`,
   `run --once`. Это отвечает на главный вопрос — живёт ли wasmtime в app-песочнице.
2. **Библиотека**: обёртка `rintawa-android` с JNI-функциями `start`, `stop`, `status`
   и получением URL.
3. **Tauri Android**: пустое окно → WebView с loopback-URL → загрузка `.rtw` из assets.
4. **Заглушка-UI** (по идее Марта): экран логов и кнопка загрузки `.rtw`, если
   полноценный `web-ui` ещё не готов.
5. **Секреты**: Keystore-бэкенд, иначе AI-провайдер на телефоне не настроить.

## Что уже готово

- `.rtw` собирается и проверяется acceptance-тестами на desktop-ядре;
- ядро собирается под Termux/aarch64 (28 минут, wasmtime работает) — это
  подтверждает, что зависимости компилируются под bionic;
- supervisor и десктопный шелл готовы и протестированы (для desktop).
