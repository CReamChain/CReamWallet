# CReamWallet

CReamWallet - будущая UI-оболочка для CReamChain.

## Scope

- пользовательский интерфейс поверх CReamChainCLI;
- подключение к локальной или удалённой ноде через согласованный API;
- отображение состояния сети, ноды и кошелька;
- локальное создание счёта и восстановление ключа на Windows.

## Current status

Версия 0.1.0 на **Slint + Rust** получает статус наблюдателя через `GET /v1/status` по HTTPS. Локальный профиль Windows подключается к `127.0.0.1:7443` и проверяет имя `node3` в сертификате сервера.

1. Запусти Docker-стенд CReamChainCLI с `serve-status` на наблюдателе.
2. Скопируй публичный сертификат транспортного CA этого devnet в `%LOCALAPPDATA%\CReamWallet\devnet-ca.pem`. Клиентский сертификат и приватный ключ Wallet не требуются.
3. Запусти `creamchain-wallet.exe` или `cargo run --locked` из checkout CReamWallet. При первой сборке Cargo загружает закреплённую Git-ревизию CReamChainCLI.

При запуске Wallet показывает адрес наблюдателя, его роль, высоту, хеш последнего блока, размер mempool и число пиров. Кнопка **Refresh** повторяет сетевой запрос.

Для **View blocks** установи `%LOCALAPPDATA%\CReamWallet\devnet-manifest.json`. Файл содержит объект `manifest` из `state.json` доверенной локальной ноды devnet. Получи его у оператора сети или из локального стенда, который ты сам инициализировал. Он закрепляет идентификаторы сети и цепи, хеш genesis и публичный ключ CA валидаторов. `devnet-ca.pem` отдельно подтверждает HTTPS-сервер.

**View blocks** скачивает историю от genesis до объявленной вершины и показывает её после проверки манифеста, подписанного списка отзывов, связей и подписей блоков и подписей транзакций. **Next page** листает проверенный снимок, **Refresh** загружает и проверяет его заново. Если вершина или список отзывов меняются во время загрузки, повтори **Refresh**. Каждое обновление должно сохранять ранее проверенную историю и записи об отзывах. Wallet автоматически сохраняет высоту, хеш вершины и подписанный список отзывов в `%LOCALAPPDATA%\CReamWallet\devnet-checkpoint.json` и проверяет эту контрольную точку после перезапуска. При отказе Wallet показывает причину. Если снимок уже загружен в текущем сеансе, он остаётся доступным для просмотра.

Экран **Node status** показывает отчёт локального наблюдателя. Без дополнительной настройки **View blocks** также использует этот источник.

Чтобы сверять историю, создай `%LOCALAPPDATA%\CReamWallet\devnet-observers.txt` в UTF-8. Укажи от двух до четырёх разных адресов. В каждой строке укажи IP-адрес с портом, ожидаемое имя в TLS-сертификате и путь к публичному PEM-сертификату транспортного CA. Относительные пути считаются от каталога профиля. Пустые строки и строки, начинающиеся с `#`, пропускаются.

```text
127.0.0.1:7443|node3|devnet-ca.pem
127.0.0.1:7444|node2|devnet-ca.pem
```

Оба адреса должны обслуживать `serve-status` для одной сети. Wallet параллельно получает проверенные снимки и выбирает тот, который сохраняет историю и список отзывов каждого успешно проверенного источника. Если пригодных ответов меньше двух или источники расходятся, Wallet показывает причину и сохраняет историю текущего сеанса и контрольную точку. Согласие нескольких источников само по себе не подтверждает глобальную свежесть истории.

## Локальный счёт на Windows

- **Account → Create account** создаёт один ключ Ed25519 в профиле Windows и показывает публичный адрес. Для создания и восстановления подключение к devnet не требуется.
- Приложение запускается с заблокированным счётом. **Unlock** открывает ключ через DPAPI текущего пользователя. **Lock**, блокировка сеанса Windows и закрытие Wallet очищают ключ из памяти приложения.
- **Export backup** сохраняет зашифрованный файл `.cwbackup`. Выбери новый путь и дважды введи пароль резервной копии в системном диалоге. Чтобы восстановить счёт в другом профиле Windows, выбери **Recover backup**, введи пароль, проверь показанный адрес и нажми **Save recovered account**.
- Wallet хранит локальный ключ в `%LOCALAPPDATA%\CReamWallet\account-key.v1`. Для переноса счёта используй резервную копию и её пароль. Существующий счёт при восстановлении сохраняется.

## Переводы в Wallet devnet

Для **Balance and transfers** нужен доверенный `devnet-manifest.json` сети с genesis-распределением и совместимые HTTPS-наблюдатели. Для отправки создай `%LOCALAPPDATA%\CReamWallet\devnet-validator.txt` с одной строкой в формате `IP:порт|имя в TLS-сертификате|путь к публичному CA`. Относительный путь считается от каталога профиля. На валидаторе должен работать `serve-status --accept-transfers`.

```text
127.0.0.1:7445|node1|devnet-ca.pem
```

После запуска разблокируй ранее созданный счёт, чтобы Wallet получил его адрес. Затем **Balance and transfers** показывает подтверждённые баланс, nonce и историю. Данные обновляются каждые пять секунд, пока Wallet открыт, и по кнопке **Refresh**. При ошибке обновления остаётся последний проверенный снимок. Для новой подписи дождись успешного обновления.

Проверь сеть, адрес и сумму в **Review transfer**, затем нажми **Sign and send**. Wallet сохраняет одну подписанную операцию для счёта и genesis в каталоге `transfers` профиля, прежде чем обратиться к валидатору. После таймаута или перезапуска **Retry saved transfer** повторяет ту же подпись, ID и nonce. Подтверждённый баланс меняется после включения операции в проверенный блок.

### Ручной тест перевода между двумя окнами Windows

Понадобятся Windows PowerShell, OpenSSL из Git for Windows и сборки Wallet #11 и CLI #27 (`cargo build --locked` в обоих репозиториях). Команды ниже запускают отдельный devnet на loopback. Два HTTPS-адреса читают данные одного валидатора. Выполняй блоки по очереди в одном PowerShell.

#### 1. Открыть два тестовых счёта

Укажи пути к собранным `.exe`. Порты `7445` и `7446` должны быть свободны.

```powershell
$wallet = 'G:\CryptoRust\CReamWallet-issue-11\target\debug\creamchain-wallet.exe'
$cli = 'G:\CryptoRust\CReamChainCLI\target\debug\creamchain_cli.exe'
$openssl = Join-Path (Split-Path (Split-Path (Get-Command git.exe).Source)) 'usr\bin\openssl.exe'
foreach ($file in $wallet, $cli, $openssl) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Файл не найден: $file" }
}
if (Get-NetTCPConnection -LocalPort 7445,7446 -State Listen -ErrorAction SilentlyContinue) {
    throw 'Для теста нужны свободные порты 7445 и 7446.'
}

$root = Join-Path $env:LOCALAPPDATA ('Temp\opencode\wallet-manual-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $root -Force | Out-Null
function Open-TestWallet($profile) {
    $originalProfile = $env:LOCALAPPDATA
    try {
        $env:LOCALAPPDATA = Join-Path $root $profile
        Start-Process -FilePath $wallet
    } finally {
        $env:LOCALAPPDATA = $originalProfile
    }
}
Open-TestWallet sender
```

В первом окне открой **Account → Create account** и скопируй публичный адрес отправителя. Затем открой второе окно:

```powershell
Open-TestWallet recipient
```

Создай счёт получателя и скопируй его публичный адрес. При повторном открытии существующего тестового профиля используй **Unlock**.

#### 2. Запустить валидатор и HTTPS

Замени значение `$sender` на публичный адрес из первого окна. Вставляй следующий блок после замены. Тестовые сертификаты действуют один день.

```powershell
$sender = 'ВСТАВЬ_АДРЕС_ПЕРВОГО_СЧЁТА'
if ($sender -cnotmatch '^[0-9a-f]{64}$') { throw 'Нужен публичный адрес из 64 строчных шестнадцатеричных символов.' }
foreach ($profile in 'sender', 'recipient') {
    if (-not (Test-Path (Join-Path $root "$profile\CReamWallet\account-key.v1"))) {
        throw "Сначала создай счёт в окне $profile."
    }
}

Push-Location -LiteralPath $root
try {
    ConvertTo-Json -InputObject @(@{account=$sender; amount=100}) -Compress | Set-Content -Encoding Ascii allocations.json
    & $cli --data-dir validator init --provision-local-ca --network-id wallet-manual --chain-id transfers --allocations-file allocations.json
    if ($LASTEXITCODE -ne 0) { throw 'Не удалось инициализировать валидатор.' }

    & $openssl req -x509 -newkey ec -pkeyopt 'ec_paramgen_curve:P-256' -noenc -subj '/CN=Wallet Test CA' -days 1 -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout ca.key -out ca.pem
    if ($LASTEXITCODE -ne 0) { throw 'Не удалось создать тестовый CA.' }
    & $openssl req -new -newkey ec -pkeyopt 'ec_paramgen_curve:P-256' -noenc -subj '/CN=127.0.0.1' -keyout server.key -out server.csr
    if ($LASTEXITCODE -ne 0) { throw 'Не удалось создать запрос на сертификат.' }
    @('basicConstraints=critical,CA:FALSE', 'keyUsage=critical,digitalSignature', 'extendedKeyUsage=serverAuth', 'subjectAltName=IP:127.0.0.1') | Set-Content -Encoding Ascii server.ext
    & $openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 1 -extfile server.ext -out server.pem
    if ($LASTEXITCODE -ne 0) { throw 'Не удалось подписать TLS-сертификат.' }

    $manifest = (Get-Content -Raw validator\state.json | ConvertFrom-Json).manifest
    foreach ($profile in 'sender', 'recipient') {
        $dir = Join-Path $root "$profile\CReamWallet"
        Copy-Item ca.pem "$dir\devnet-ca.pem"
        $manifest | ConvertTo-Json -Depth 10 | Set-Content -Encoding UTF8 "$dir\devnet-manifest.json"
        '127.0.0.1:7445|127.0.0.1|devnet-ca.pem' | Set-Content -Encoding Ascii "$dir\devnet-validator.txt"
        @('127.0.0.1:7445|127.0.0.1|devnet-ca.pem', '127.0.0.1:7446|127.0.0.1|devnet-ca.pem') | Set-Content -Encoding Ascii "$dir\devnet-observers.txt"
    }
} finally {
    Pop-Location
}

$submitServer = Start-Process -FilePath $cli -WorkingDirectory $root -PassThru -ArgumentList '--data-dir validator serve-status --listen 127.0.0.1:7445 --tls-cert server.pem --tls-key server.key --accept-transfers'
$readServer = Start-Process -FilePath $cli -WorkingDirectory $root -PassThru -ArgumentList '--data-dir validator serve-status --listen 127.0.0.1:7446 --tls-cert server.pem --tls-key server.key'
```

#### 3. Отправить перевод и подтвердить его блоком

1. В обоих окнах открой **Balance and transfers → Refresh**. У отправителя должно быть `100`, у получателя - `0`.
2. В окне отправителя введи адрес получателя и сумму `25`, нажми **Review transfer**, проверь сеть, адрес и сумму, затем нажми **Sign and send**. Дождись статуса ожидания проверенного блока. Балансы пока остаются `100` и `0`.
3. Для проверки повтора нажми **Retry saved transfer** до выпуска блока. Операция должна остаться в ожидании.
4. Выпусти блок, пока оба HTTPS-процесса работают.

   ```powershell
   & $cli --data-dir (Join-Path $root 'validator') propose-block --timestamp ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())
   ```

5. Дождись фонового обновления или нажми **Refresh**. У отправителя должно быть `75` и nonce `1`, у получателя - `25` и nonce `0`. В истории каждого счёта должна появиться одна операция.

#### 4. Остановить стенд

Закрой оба окна Wallet и выполни в том же PowerShell:

```powershell
foreach ($server in $submitServer, $readServer) {
    if ($server -and -not $server.HasExited) {
        Stop-Process -InputObject $server
        $server.WaitForExit()
    }
}
Write-Host "Тестовые данные: $root"
```

Каталог `$root` содержит тестовые профили с ключами, сертификаты и цепочку. После остановки его можно удалить через Проводник, если повторный запуск с этими счетами не нужен. Обычный профиль Wallet хранится отдельно в `%LOCALAPPDATA%\CReamWallet`.

## Repositories

- `CReamChainCLI` - ядро и CLI ноды;
- `CReamWallet` - пользовательская UI-оболочка;
- `CryptoBrief` - локальная архитектурная документация.

## Development

Для локальной разработки переводов используется соседний checkout `../CReamChainCLI` с CLI #27. Перед публикацией ветки Wallet закрепи Git-ревизию с влитой CLI #27 и обнови `Cargo.lock`.

Для обновления выбери совместимую ревизию CReamChainCLI, замени `rev` в `Cargo.toml` и обнови запись командой `cargo update -p creamchain_cli`. Проверь `Cargo.lock` и выполни `cargo build --locked`, `cargo test --locked` и `cargo clippy --locked --all-targets --all-features -- -D warnings` на Windows. Сохраняй изменения `Cargo.toml` и `Cargo.lock` в одном коммите.

### Проверка контрольной точки на Windows

В интерактивном сеансе Windows собери Wallet командой `cargo build --locked`, затем запусти `powershell -NoProfile -File .\tests\wallet-checkpoint.ps1`. Нужен работающий HTTPS-наблюдатель devnet на `127.0.0.1:7443` и настроенные `devnet-ca.pem` и `devnet-manifest.json`. Не меняй вершину цепи или список отзывов во время прогона. Скрипт копирует публичные файлы во временный профиль, проверяет принятие истории после перезапуска и отказ при конфликте с контрольной точкой.
