## Summary / Кратко

- Describe the change / Опиши изменение.

## Related issue / Связанная задача

Refs #

## Validation / Проверки

- [ ] `cargo +1.96.0 fmt --all -- --check`
- [ ] `cargo +1.96.0 test --locked`
- [ ] `cargo +1.96.0 clippy --all-targets --all-features --locked -- -D warnings`
- [ ] `git diff --check`
- [ ] Windows UI/manual checks run, or not applicable / UI-проверки выполнены или неприменимы

## Security and compatibility / Безопасность и совместимость

- [ ] No private keys, account backups, private certificates, or provisioning files are included / Нет приватных ключей, резервных копий, приватных сертификатов или provisioning-файлов.
- [ ] Network, manifest, checkpoint, key storage, or account changes are documented / Изменения сети, манифеста, checkpoint, хранения ключа или счёта документированы.
- [ ] Tests cover new behavior and failure paths / Тесты покрывают новое поведение и ошибки.
- [ ] Third-party dependency and license impact was considered / Проверено влияние сторонних зависимостей и лицензий.

## User impact / Влияние на пользователя

- Describe migration, installation, backup, or behavior changes / Опиши изменения миграции, установки, резервного копирования или поведения.
