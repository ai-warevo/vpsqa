# RUNBOOK — воспроизводимый прогон

Одна последовательность от пустой рабочей машины до настроенного хоста. В каждом шаге:
команда → ожидаемый вывод → проверка. Ручных действий **на сервере** нет; единственный
человеческий ввод — пароль root из панели провайдера (шаг 1) и пароль ansible-vault (шаг 7).

Рабочая машина: WSL/ноутбук с доступом к GitHub и к VPS.
Сервер: [HOSTING.md](HOSTING.md) — провайдер, железо и альтернативы.

## Статус шагов

| Шаг | Что делает | Состояние |
| --- | --- | --- |
| 1 | SSH-доступ по ключу + алиас `vpsqa` | готово у владельца |
| 2 | Клон репозитория на рабочую машину | готово 2026-12-14 |
| 3 | `ansible-core` + коллекции на рабочей машине | готово 2026-12-14 (`core 2.21.7`) |
| 4 | Провижининг хоста (`site.yml`) | готово 2026-12-14 |
| 5 | Повторный прогон: `changed=0` | готово 2026-12-14 (`ok=25 changed=0 skipped=4 failed=0`) |
| 6 | Проверка хоста по контракту | готово 2026-12-14 (compose v5.8.1, cgroup=2, swap 4.5 GiB, ufw только 22/tcp) |
| 7 | Секреты в vault + материализация | готово 2026-12-14 (`deepseek_api_key` 0600 root; `vault.yml` только локально, вне git) |
| 8 | Phase 0 spike OpenCode (vlooper) | готово 2026-12-14 (V2 2.5.1 подтверждён; результат — vlooper `docs/OPENCODE-SPIKE.md`) |

## Шаг 1. SSH-доступ с рабочей машины (один раз)

```bash
VPS_IP="<IPv4 сервера>"
mkdir -p ~/.ssh && chmod 700 ~/.ssh
ssh-keygen -t ed25519 -f ~/.ssh/id_ed25519_vpsqa -C "vpsqa" -N ""
ssh-copy-id -i ~/.ssh/id_ed25519_vpsqa.pub "root@${VPS_IP}"   # один раз спросит пароль root из панели
cat <<EOF >> ~/.ssh/config

Host vpsqa
    HostName ${VPS_IP}
    User root
    IdentityFile ~/.ssh/id_ed25519_vpsqa
    IdentitiesOnly yes
EOF
chmod 600 ~/.ssh/config
```

Проверка:

```bash
ssh vpsqa 'uname -m; . /etc/os-release && echo "$PRETTY_NAME"'
```

Ожидаемо: `x86_64`, `Ubuntu 26.04 LTS`. Детали, второй (агентский) ключ, ротация — [SSH.md](SSH.md).

## Шаг 2. Клон репозитория

```bash
git clone git@github.com:ai-warevo/vpsqa.git ~/vpsqa
cd ~/vpsqa
```

Проверка: `git log --oneline -1` печатает коммит, `ls` — `Makefile`, `ansible/`, `docs/`.

## Шаг 3. Ansible на рабочей машине (один раз)

```bash
bash scripts/control-machine-setup.sh
```

Ставит `ansible-core` (через `uv`/`pipx`/`apt` — что найдётся), коллекцию `community.general`,
и прогоняет `--syntax-check`. Проверка: в конце печатается `playbook: site.yml` и
`playbook: secrets.yml` без ошибок.

Если `make` не установлен, скрипт об этом скажет: `sudo apt-get install -y make`.

## Шаг 4. Провижининг хоста

```bash
make provision HOST=vpsqa
```

Что ставит: базовые пакеты, `TZ=Asia/Krasnoyarsk`, swap 4 GiB + fstab + `vm.swappiness=10`,
Docker Engine из официального репозитория с `daemon.json` (логи `10m × 3`),
каталоги `/opt/vpsqa/*`, `ufw` (вход только 22/tcp).

Ожидаемо в конце: recap `vpsqa : ok=28 changed=... failed=0` и задача `docker versions` с
`Docker Compose version v2.x` и `Ubuntu 26.04`.

Если ssh просит пароль вместо ключа — `make provision HOST=vpsqa ASK=-k`.

Осторожно: если на хосте уже есть postgres/другие сервисы — сначала снапшот в панели.
Первый прогон на существующем сервере — всегда после снапшота.

## Шаг 5. Идемпотентность (обязательный чек)

```bash
make provision HOST=vpsqa
```

Ожидаемо: `changed=0`. Любой `changed` — повод разобраться, что расходится с кодом.

## Шаг 6. Проверка хоста по контракту

```bash
ssh vpsqa 'set -e
docker run --rm hello-world | head -3
docker compose version
docker info -f "cgroup={{.CgroupVersion}} driver={{.Driver}}"
free -h | sed -n 2,3p; swapon --show
ufw status | head -6
ls -ld /opt/vpsqa /opt/vpsqa/secrets /opt/vpsqa/configs/vlooper'
```

Ожидаемо: `Hello from Docker!`, `Docker Compose version v5.x`, `cgroup=2 driver=overlayfs`
(новый Engine использует containerd-snapshotter — это норма, а не сбой), swap 4.5 GiB,
`Status: active` и правило только на 22/tcp, каталоги с правами `755/700/750`.

## Шаг 7. Секреты

`vault.yml` живёт только локально на control-машине (в `.gitignore`); в git — лишь
шаблон `vault.example.yml` с `CHANGE_ME`.

```bash
make vault-new     # шифрует шаблон в локальный vault.yml, спросит новый пароль vault
make vault-edit    # впиши deepseek_api_key вместо CHANGE_ME
make secrets HOST=vpsqa ARGS=--ask-vault-pass
```

Пароль vault сохрани в менеджере паролей: без него `vault.yml` не расшифровать.
Проверка без раскрытия значения:

```bash
ssh vpsqa 'ls -l /opt/vpsqa/secrets/'
```

Ожидаемо: `deepseek_api_key`, `-rw------- root root`. Правила — [SECRETS.md](SECRETS.md).

## Шаг 8. Phase 0: контракт OpenCode на целевом хосте

```bash
ssh vpsqa 'curl -fsSL https://raw.githubusercontent.com/ai-vibeqodez/vlooper/spike/opencode-contract/scripts/spike-opencode.sh -o /tmp/spike.sh && bash /tmp/spike.sh'
```

Скрипт берёт ключ из `/opt/vpsqa/secrets/deepseek_api_key` (шаг 7), пинит `@opencode/cli@2.5.1`
и печатает: видимые deepseek-модели, типы событий NDJSON, `cost`/`tokens`, продолжение сессии,
поведение `SIGTERM`, работу `external_directory deny`, модель эскалации. Артефакты —
`/tmp/oc-spike/*.log`. Ввод ключа не требуется, если шаг 7 выполнен.

## Шаг 9. Дальше по PLAN.md

- 1.1–1.3 закрыты (2026-12-14): `.env.example`, `compose.yml` (`postgres` +
  `docker-socket-proxy`), Makefile-цели, `db/init/` (4 роли и 4 базы);
  локально `make check` зелёный.
- 1.4 остаток — следующий шаг: роли `files`/`cron`/`compose`, клон репо на хост
  через deploy key, материализация конфигов, fail2ban, бэкапы.
- Phase 0 vlooper закрыт (2026-12-14): результат в vlooper `docs/OPENCODE-SPIKE.md`, SPEC §6 поправлен (PR #33). Дальше — Фазы 1+ vlooper.

## Если что-то упало

1. Не править руками на сервере — это ломает воспроизводимость.
2. Прислать `recap`/фрагмент с `fatal:` — правка идёт в роль, затем шаг 4 повторяется.
3. Проверка после правки: шаги 4 и 5 (второй обязан дать `changed=0`).
