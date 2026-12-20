# CReamWallet 0.1.1 - MVP release candidate

## Русский

CReamWallet 0.1.1 - экспериментальный Windows MVP-кошелёк для CReamChain. Он использует отдельный локальный Ed25519-счёт, хранит закрытый ключ через DPAPI текущего профиля Windows и поддерживает зашифрованные резервные копии для переноса счёта.

Wallet получает состояние узла и историю через HTTPS. История проверяется по локально доверенному manifest, подписанному списку отзывов и genesis. Переводы подписываются локальным ключом и отправляются валидатору через HTTPS; неподтверждённые операции сохраняются для повторной отправки. Подтверждённые балансы и история обновляются после включения перевода в проверенный блок.

Для сети требуется CReamChainCLI 0.1.2 с manifest v2 и распределением средств в genesis. Для приёма переводов валидатор запускается с `--accept-transfers`; наблюдатели остаются read-only. Межузловой mTLS не меняется. Сборка распространяется по GNU GPL-3.0-only; уведомления и инвентарь зависимостей находятся в `NOTICE` и `THIRD-PARTY-LICENSES.txt`.

Это экспериментальный MVP, а не production-кошелёк. Нет консенсусной финализации, комиссий, наград за блоки, post-genesis эмиссии или автоматического доказательства свежести истории. См. [README](README.md) для требований, установки и проверки devnet.

## English

CReamWallet 0.1.1 is an experimental Windows MVP wallet for CReamChain. It uses a separate local Ed25519 account, protects its private key with the current Windows profile's DPAPI, and supports encrypted backups for account recovery and transfer.

Wallet retrieves node status and history over HTTPS. History is verified against a locally trusted manifest, signed revocation list, and genesis. Transfers are signed locally and submitted to a validator over HTTPS; unresolved operations are persisted for exact retries. Confirmed balances and history update after a transfer is included in a verified block.

The network requires CReamChainCLI 0.1.2 with manifest v2 and genesis allocations. A validator must run with `--accept-transfers` to accept submissions; observers remain read-only. Peer mTLS is unchanged. The Wallet is distributed under GNU GPL-3.0-only; dependency notices and the license inventory are in `NOTICE` and `THIRD-PARTY-LICENSES.txt`.

This is an experimental MVP, not a production wallet. It does not provide consensus finality, fees, block rewards, post-genesis issuance, or automatic proof of history freshness. See the [README](README.md) for requirements, installation, and devnet validation.
