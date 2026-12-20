# CReamWallet

[![CI - master](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml/badge.svg?branch=master&event=push)](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml?query=branch%3Amaster) [![CI - dev](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml/badge.svg?branch=dev&event=push)](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml?query=branch%3Adev) [![CI - release/0.1.1](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml/badge.svg?branch=release%2F0.1.1&event=push)](https://github.com/CReamChain/CReamWallet/actions/workflows/ci.yml?query=branch%3Arelease%2F0.1.1)

CReamWallet - UI-кошелёк CReamChain на Slint и Rust. Текущая версия MVP - 0.1.1.

[English](#english)

## Лицензия

Исходный код CReamWallet и встроенная графика, включая значок из `assets/CReamWallet.ico`, распространяются по GNU GPL-3.0-only. Значок создан владельцем проекта в Blender. См. [`LICENSE`](LICENSE), [`NOTICE`](NOTICE) и [`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt). Перед распространением обнови список уведомлений командой `./scripts/Update-ThirdPartyLicenses.ps1`; в установщик включи все три файла. Страница Licenses в приложении также показывает эти уведомления.

## License

CReamWallet source and bundled artwork, including the Blender-created icon in `assets/CReamWallet.ico`, are distributed under GNU GPL-3.0-only. See [`LICENSE`](LICENSE), [`NOTICE`](NOTICE), and [`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt). Before redistribution, refresh the dependency inventory with `./scripts/Update-ThirdPartyLicenses.ps1` and include all three files in the installer. The app's Licenses page also displays the bundled notices.

## Область

- пользовательский интерфейс и счёт CReamChain;
- подключение к узлам через HTTPS API;
- создание, хранение, резервное копирование и восстановление ключа счёта на Windows;
- просмотр проверенной истории и отправка подписанных переводов.

## Scope

- User interface and CReamChain account functionality.
- HTTPS API connections to nodes.
- Windows account key creation, storage, backup, and recovery.
- Verified history viewing and signed transfer submission.

## Текущий статус / Current status

Текущий Wallet MVP включает локальный Windows-счёт и экран переводов. Получение статуса наблюдателя и истории выполняется через HTTPS API. Подробности запуска и настройки devnet приведены ниже.

The current Wallet MVP includes a local Windows account and a transfer screen. Observer status and history are retrieved over HTTPS. Devnet setup instructions follow.

### Быстрый запуск

1. Запусти Docker-стенд CReamChainCLI с `serve-status` на наблюдателе.
2. Скопируй публичный сертификат транспортного CA этого devnet в `%LOCALAPPDATA%\CReamWallet\devnet-ca.pem`. Клиентский сертификат и приватный ключ Wallet не требуются.
3. Запусти `creamchain-wallet.exe` или `cargo run --locked` из checkout CReamWallet. При первой сборке Cargo загружает закреплённую Git-ревизию CReamChainCLI.

### Quick start

1. Start a CReamChainCLI Docker devnet with `serve-status` on an observer.
2. Copy the devnet's public transport CA certificate to `%LOCALAPPDATA%\CReamWallet\devnet-ca.pem`. The Wallet does not need a client certificate or private key for reading.
3. Run `creamchain-wallet.exe` or `cargo run --locked` from the CReamWallet checkout. On first build, Cargo fetches the pinned CReamChainCLI Git revision.

При запуске Wallet показывает адрес наблюдателя, его роль, высоту, хеш последнего блока, размер mempool и число пиров. Кнопка **Refresh** повторяет сетевой запрос.

For **View blocks**, install `%LOCALAPPDATA%\CReamWallet\devnet-manifest.json`. It contains the `manifest` object from `state.json` of a trusted local devnet node. Obtain it from the network operator or from a devnet you initialized. The manifest pins network and chain IDs, genesis hash, and validator CA public key. `devnet-ca.pem` separately authenticates the HTTPS server.

**View blocks** downloads history from genesis to the advertised tip and displays it only after checking the manifest, signed revocation list, block links and signatures, and transaction signatures. **Next page** navigates the verified snapshot; **Refresh** downloads and verifies it again. If the tip or revocation list changes during download, retry **Refresh**. Each update must preserve previously verified history and revocation records. Wallet stores the height, tip hash, and signed revocation list in `%LOCALAPPDATA%\CReamWallet\devnet-checkpoint.json` and checks the checkpoint after restart. On failure, Wallet displays the reason. A snapshot already loaded in the current session remains available for viewing.

The **Node status** screen shows the local observer report. By default, **View blocks** also uses that source.

Чтобы сверять историю, создай `%LOCALAPPDATA%\CReamWallet\devnet-observers.txt` в UTF-8. Укажи от двух до четырёх разных адресов. В каждой строке укажи IP-адрес с портом, ожидаемое имя в TLS-сертификате и путь к публичному PEM-сертификату транспортного CA. Относительные пути считаются от каталога профиля. Пустые строки и строки, начинающиеся с `#`, пропускаются.

To compare history across observers, create `%LOCALAPPDATA%\CReamWallet\devnet-observers.txt` as UTF-8 with two to four distinct endpoints. Each line contains `IP:port|TLS server name|path to public transport CA PEM`. Relative paths are resolved from the profile directory. Blank lines and lines starting with `#` are ignored.

```text
127.0.0.1:7443|node3|devnet-ca.pem
127.0.0.1:7444|node2|devnet-ca.pem
```

Оба адреса должны обслуживать `serve-status` для одной сети. Wallet параллельно получает проверенные снимки и выбирает тот, который сохраняет историю и список отзывов каждого успешно проверенного источника. Если пригодных ответов меньше двух или источники расходятся, Wallet показывает причину и сохраняет историю текущего сеанса и контрольную точку. Согласие нескольких источников само по себе не подтверждает глобальную свежесть истории.

Both endpoints must serve `serve-status` for the same network. Wallet fetches verified snapshots concurrently and selects one that preserves the history and revocation list of each successfully verified source. If fewer than two responses are usable or sources conflict, Wallet reports the reason and preserves the current session history and checkpoint. Agreement among observers alone does not prove global freshness.

## Локальный счёт на Windows

- **Account → Create account** создаёт один ключ Ed25519 в профиле Windows и показывает публичный адрес. Для создания и восстановления подключение к devnet не требуется.
- Приложение запускается с заблокированным счётом. **Unlock** открывает ключ через DPAPI текущего пользователя. **Lock**, блокировка сеанса Windows и закрытие Wallet очищают ключ из памяти приложения.
- **Export backup** сохраняет зашифрованный файл `.cwbackup`. Выбери новый путь и дважды введи пароль резервной копии в системном диалоге. Чтобы восстановить счёт в другом профиле Windows, выбери **Recover backup**, введи пароль, проверь показанный адрес и нажми **Save recovered account**.
- Wallet хранит локальный ключ в `%LOCALAPPDATA%\CReamWallet\account-key.v1`. Для переноса счёта используй резервную копию и её пароль. Существующий счёт при восстановлении сохраняется.

## Windows account

- **Account → Create account** creates one Ed25519 key in the Windows profile and displays its public address. Account creation and recovery do not require a devnet connection.
- Wallet starts locked. **Unlock** opens the key through the current user's DPAPI context. **Lock**, Windows session lock, and Wallet shutdown clear the key from application memory.
- **Export backup** saves an encrypted `.cwbackup` file. Choose a new path and enter the backup password twice in the system dialog. To restore in another Windows profile, choose **Recover backup**, enter the password, verify the displayed address, and select **Save recovered account**.
- The local key is stored in `%LOCALAPPDATA%\CReamWallet\account-key.v1`. Use the encrypted backup and its password to move an account. Recovery does not overwrite an existing account.

## Переводы в Wallet devnet

Для **Balance and transfers** нужен доверенный `devnet-manifest.json` сети с genesis-распределением и совместимые HTTPS-наблюдатели. Для отправки создай `%LOCALAPPDATA%\CReamWallet\devnet-validator.txt` с одной строкой в формате `IP:порт|имя в TLS-сертификате|путь к публичному CA`. Относительный путь считается от каталога профиля. На валидаторе должен работать `serve-status --accept-transfers`.

```text
127.0.0.1:7445|node1|devnet-ca.pem
```

После запуска разблокируй ранее созданный счёт, чтобы Wallet получил его адрес. Затем **Balance and transfers** показывает подтверждённые баланс, nonce и историю. Данные обновляются каждые пять секунд, пока Wallet открыт, и по кнопке **Refresh**. При ошибке обновления остаётся последний проверенный снимок. Для новой подписи дождись успешного обновления.

Проверь сеть, адрес и сумму в **Review transfer**, затем нажми **Sign and send**. Wallet сохраняет одну подписанную операцию для счёта и genesis в каталоге `transfers` профиля, прежде чем обратиться к валидатору. После таймаута или перезапуска **Retry saved transfer** повторяет ту же подпись, ID и nonce. Подтверждённый баланс меняется после включения операции в проверенный блок.

## Wallet devnet transfers

**Balance and transfers** requires a trusted `devnet-manifest.json` with genesis allocations and compatible HTTPS observers. To submit a transfer, create `%LOCALAPPDATA%\CReamWallet\devnet-validator.txt` with one line in the format `IP:port|TLS certificate name|path to public CA`. Relative paths are resolved from the profile directory. The validator must run `serve-status --accept-transfers`.

```text
127.0.0.1:7445|node1|devnet-ca.pem
```

Unlock the account after startup so Wallet can load its address. **Balance and transfers** displays confirmed balance, nonce, and history. Data refreshes every five seconds while Wallet is open and with **Refresh**. On error, the last verified snapshot is retained. Wait for a successful refresh before signing a new transfer.

Review the network, recipient, and amount in **Review transfer**, then select **Sign and send**. Before contacting the validator, Wallet saves one signed operation per account and genesis in the profile's `transfers` directory. **Retry saved transfer** resends the same signature, ID, and nonce after a timeout or restart. Confirmed balance changes only after the operation appears in a verified block.

### Manual transfer test between two Windows profiles

Нужны Windows PowerShell, OpenSSL из Git for Windows и сборки Wallet и CLI (`cargo build --locked` в обоих репозиториях). Команды ниже запускают отдельный devnet на loopback. Два HTTPS-адреса читают данные одного валидатора. Выполняй блоки по очереди в одном PowerShell.

Requires Windows PowerShell, OpenSSL from Git for Windows, and built Wallet and CLI binaries (`cargo build --locked` in both repositories). The commands below create an isolated loopback devnet. Two HTTPS endpoints read the same validator. Run the blocks in order in one PowerShell session.

#### 1. Open two test accounts

Укажи пути к собранным `.exe`. Порты `7445` и `7446` должны быть свободны.

```powershell
$wallet = 'G:\CryptoRust\CReamWallet\target\debug\creamchain-wallet.exe'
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

#### 2. Start the validator and HTTPS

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

#### 3. Send and confirm a transfer

1. In both Wallet windows, open **Balance and transfers → Refresh**. The sender should show `100` and the recipient `0`.
2. In the sender window, enter the recipient address and amount `25`, select **Review transfer**, verify network, address, and amount, then select **Sign and send**. Wait for the pending confirmation status. Balances should remain `100` and `0` for now.
3. To test retry, select **Retry saved transfer** before producing a block. The transfer should remain pending.
4. Produce a block while both HTTPS processes are running:

   ```powershell
   & $cli --data-dir (Join-Path $root 'validator') propose-block --timestamp ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())
   ```

5. Wait for background refresh or select **Refresh**. The sender should show `75`, nonce `1`; recipient `25`, nonce `0`. Each account history should show one transfer.

#### 4. Stop the test services

Close both Wallet windows, then run in the same PowerShell session:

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

The `$root` directory contains test profiles and keys, certificates, and chain state. After stopping the services, delete it in File Explorer if you no longer need those test accounts. The normal Wallet profile is separate under `%LOCALAPPDATA%\CReamWallet`.

## Repositories

- `CReamChainCLI` - ядро и CLI ноды;
- `CReamWallet` - пользовательская UI-оболочка;
- `CryptoBrief` - локальная архитектурная документация.

## Разработка

Wallet использует закреплённую Git-ревизию CReamChainCLI из `Cargo.toml`. Чтобы обновить её, выбери совместимую влитую ревизию CLI, замени `rev` и запусти `cargo update -p creamchain_cli`. Проверь `Cargo.lock`; сохраняй оба файла в одном коммите.

Release-ветка `release/0.1.1` создана от `dev` для подготовки этой версии. Последующие версии выпускаются так: создать `release/<version>` от `dev` и указать дату создания ветки в `CHANGELOG.md`; открыть PR в `master`; после слияния поставить тег на merge-коммит и опубликовать GitHub Release. Затем пользователь отдельно открывает PR из `master` в `dev`. Release-ветка сохраняется до решения пользователя об удалении.

Wallet 0.1.1 выпускается через ветку `release/0.1.1`, созданную от `dev`. В `CHANGELOG.md` фиксируется дата создания release-ветки. PR идёт из release-ветки в `master`; после слияния тег ставится на merge-коммит. Затем пользователь открывает отдельный PR из `master` в `dev`. Release-ветка сохраняется до отдельного решения об удалении.

Текущий MVP поддерживает Windows и собирается Rust 1.96.0. CI использует ту же версию на pull request, `dev` и `release/**`. Оптимизированную сборку с иконкой и статическим MSVC runtime можно получить так:

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo +1.96.0 build --release --locked
Remove-Item Env:RUSTFLAGS
```

Результат находится в `target/release/creamchain-wallet.exe`; статический runtime не требует отдельной установки Visual C++ Redistributable. Проверь иконку и чтение страницы лицензий в собранном приложении. Перед упаковкой запусти `./scripts/Update-ThirdPartyLicenses.ps1`; установщик должен показывать `LICENSE` и `NOTICE` и включать их вместе с `THIRD-PARTY-LICENSES.txt`. Локальные проверки из чистого checkout:

```powershell
cargo +1.96.0 fmt --all -- --check
cargo +1.96.0 test --locked
cargo +1.96.0 clippy --all-targets --all-features --locked -- -D warnings
git diff --check
```

## Development

Wallet uses a pinned Git revision of CReamChainCLI in `Cargo.toml`. Choose a compatible merged CLI revision to update it, change `rev`, and run `cargo update -p creamchain_cli`. Review `Cargo.lock` and commit both files together.

The release branch `release/0.1.1` was created from `dev` for this version. For future releases, create `release/<version>` from `dev` and record its creation date in `CHANGELOG.md`. Open a PR to `master`; after merge, tag that merge commit and publish the GitHub Release. The user then opens a separate PR from `master` to `dev`. Keep the release branch until the user decides to remove it.

Wallet 0.1.1 is released from `release/0.1.1`, created from `dev`. Record the branch creation date in `CHANGELOG.md`. Open a PR from the release branch to `master`; after merge, tag the merge commit. The user then opens a separate PR from `master` to `dev`. Keep the release branch until the user decides to delete it.

The MVP targets Windows and uses Rust 1.96.0. CI runs the same toolchain for pull requests, `dev`, and `release/**`. Build the optimized executable with the icon and static MSVC runtime:

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo +1.96.0 build --release --locked
Remove-Item Env:RUSTFLAGS
```

The result is `target/release/creamchain-wallet.exe`; the static runtime does not require a separate Visual C++ Redistributable installation. Verify the icon and the Licenses page in the built application. Before packaging, run `./scripts/Update-ThirdPartyLicenses.ps1`; the installer must show `LICENSE` and `NOTICE`, and include those files plus `THIRD-PARTY-LICENSES.txt`. Run the checks above from a clean checkout.

### Windows checkpoint UI test

В интерактивном сеансе Windows собери Wallet командой `cargo build --locked`, затем запусти `powershell -NoProfile -File .\tests\wallet-checkpoint.ps1`. Тест использует UI Automation и требует интерактивного desktop session. Нужен работающий HTTPS-наблюдатель devnet на `127.0.0.1:7443` и настроенные `devnet-ca.pem` и `devnet-manifest.json`. Не меняй вершину цепи или список отзывов во время прогона. Скрипт копирует публичные файлы во временный профиль, проверяет принятие истории после перезапуска и отказ при конфликте с контрольной точкой.
