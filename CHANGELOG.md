# Changelog

## 0.1.1 - 2026-12-20

### Русский

- Выпустить Windows MVP-кошелёк CReamChain с локальным счётом и управлением ключом через DPAPI.
- Проверять историю и подтверждённый account state по закреплённому локальному manifest, подписанному CRL и genesis.
- Отправлять подписанные переводы на HTTPS API валидатора; хранить точную операцию для безопасного повтора.
- Добавить встроенный значок приложения и экран лицензий с GPL-3.0-only и уведомлениями сторонних компонентов.
- Подготовить Windows CI, воспроизводимый release build со статическим MSVC runtime, инструкции установки, шаблоны Issues/PR и инвентарь лицензий.

### English

- Release the CReamChain Windows MVP wallet with a local account and DPAPI-protected key management.
- Verify chain history and confirmed account state against the pinned local manifest, signed CRL, and genesis.
- Submit signed transfers to a validator HTTPS API and persist the exact operation for safe retries.
- Embed the application icon and provide a Licenses screen with GPL-3.0-only and third-party notices.
- Add Windows CI, a reproducible release build with the static MSVC runtime, installation guidance, issue/PR templates, and a third-party license inventory.

### Ограничения / Limits

- The MVP is experimental and targets Windows. Review the README for supported setup and network requirements.
- No consensus finality, fees, block rewards, or post-genesis issuance are provided.
- The installer is assembled and validated separately from this source release branch.
