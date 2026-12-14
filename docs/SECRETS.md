# Секреты

Правило одно: plaintext-значений нет ни в git, ни в чате, ни в логах, ни в PR. В репозитории
лежит только шифртекст, пароль vault — в менеджере паролей владельца.

## Где что живёт

| Что | Где |
| --- | --- |
| Значения секретов | `ansible/group_vars/all/vault.yml`, зашифрован ansible-vault |
| Пароль vault | менеджер паролей владельца, вводится руками при `--ask-vault-pass` |
| Материализованные файлы на хосте | `/opt/vpsqa/secrets/*`, `root:root 0600` |
| Конфиги сервисов с секретами | `/opt/vpsqa/configs/*`, права по SPEC §6 |

Схема ключей — `ansible/vault.example.yml` (только имена, без значений). Ансибл загружает
`group_vars/all/*.yml`, поэтому пример вынесен из `group_vars`, чтобы placeholder не подменил
настоящее значение.

## Создать / поправить

```bash
make vault-new     # первый раз: создаёт зашифрованный файл и открывает редактор
make vault-edit    # править существующий
make vault-view    # посмотреть (спросит пароль vault)
```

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
Добавляются в vault тем же способом, материализуются расширением `ansible/secrets.yml`.

## Чего не делаем

- Не коммитим `vault.yml` в plaintext: только `ansible-vault create/edit`.
- Не передаём значения в чат, PR, коммиты и issue — ни полностью, ни частями.
- Не генерируем секреты на хосте «на месте»: источник один — vault.
