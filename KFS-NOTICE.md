# KFS Desk

KFS Desk — клиент удалённого доступа KafeSoft KZ для поддержки клиентов.

Основан на [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.5 и распространяется
под той же лицензией AGPL-3.0 (см. `LICENCE`). RustDesk — товарный знак его правообладателя;
KFS Desk не является продуктом RustDesk и не связан с ним.

## Изменения относительно RustDesk 1.5.5
- Имя приложения `KFSDesk`, иконки и сведения о продукте KafeSoft.
- Встроенный сервер `desk.kafe-soft.kz` и его публичный ключ.
- По умолчанию `api-server` = `https://desk.kafe-soft.kz` (журнал сеансов).
- Отключена проверка и загрузка обновлений RustDesk.
- Сборка только под Windows (x64 и x86 для Windows 7): `.github/workflows/kfs-*.yml`.
- Подмодуль `libs/hbb_common` включён в репозиторий.
