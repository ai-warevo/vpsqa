# Секреты

Правило одно: plaintext-значений нет ни в git, ни в чате, ни в логах, ни в PR.
В репозитории — только шаблон с плейсхолдерами; реальные значения — в локальном
зашифрованном файле на control-машине. `vpsqa` становится публичным, поэтому
`vault.yml` в git не попадает **даже шифртекстом**.

## Где что живёт

| Что | Где |
| --- | --- |
| Значения секретов | локальный `ansible/group_vars/all/vault.yml`, зашифрован ansible-vault, в `.gitignore` |
| Схема ключей | `ansible/group_vars/all/vault.example.yml` с `CHANGE_ME`, коммитится |
| Пароль vault | менеджер паролей владельца, вводится руками при `make vault-*` и `--ask-vault-pass` |
| Материализованные файлы на хосте | `/opt/vpsqa/secrets/*`, `root:root 0600` |
| Конфиги сервисов с секретами | `/opt/vpsqa/configs/*`, права по SPEC §6 |

`vault.example.yml` лежит в `group_vars/all`, поэтому Ansible загружает его как
переменные с плейсхолдерами. Реальный `vault.yml` сортируется после него и перекрывает
значения; без `vault.yml` плейбук `ansible/secrets.yml` падает на `CHANGE_ME`.

## Создать / поправить

```bash
make vault-new     # первый раз: шифрует шаблон в локальный vault.yml (спросит новый пароль vault)
make vault-edit    # вписать значения вместо CHANGE_ME (спросит пароль vault)
make vault-view    # посмотреть (спросит пароль vault)
```

`make vault-new` не перезаписывает существующий `vault.yml`. Пароль vault безвозвратно
восстановить нельзя — он хранится в менеджере паролей владельца.

Внутри — плоский YAML:

```yaml
deepseek_api_key: "sk-..."
```

## Материализовать на хост

```bash
make secrets HOST=vpsqa ARGS=--ask-vault-pass
```

Кладёт `/opt/vpsqa/secrets/deepseek_api_key` (0600) и ничего не печатает в вывод
(`no_log`). Проверка без раскрытия значения:

```bash
ssh vpsqa 'ls -l /opt/vpsqa/secrets/'
```

## Что ещё сюда попадёт (SPEC §8)

`TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS`, `GH_TOKEN_ENGINEER`, `GH_TOKEN_REVIEWER`,
пароли БД (`SMLQ_DB_PASSWORD`, `VLOOPER_DB_PASSWORD`, …), секрет `tg-ws-proxy`.
Добавляются в `vault.example.yml` (имя ключа) и в `vault.yml` (значение), материализуются
расширением `ansible/secrets.yml`.

## Чего не делаем

- Не коммитим `vault.yml` — ни plaintext, ни шифртекст: он в `.gitignore`. В git меняется
  только `vault.example.yml` с плейсхолдерами.
- Не передаём значения в чат, PR, коммиты и issue — ни полностью, ни частями.
- Не генерируем секреты на хосте «на месте»: источник один — vault.
- Не храним пароль vault в репо, на VPS, в CI и в переменных окружения сервисов.
