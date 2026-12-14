# BOOTSTRAP.md — как хост приводится к нужному состоянию

Пошаговая последовательность — [RUNBOOK.md](RUNBOOK.md). Ручной настройки сервера нет. Состояние хоста описано кодом: `ansible/site.yml` и роли
`ansible/roles/{base,docker,ufw,files,cron,compose}`. Один прогон — и хост соответствует контракту;
повторный прогон — `changed=0`. Любое изменение хоста начинается с правки роли, а не с
команды по ssh.

Всё, что требует локального vault (секреты, конфиги, compose), запускается только с
`--ask-vault-pass`. Сначала заполняется `ansible/group_vars/all/vault.yml` (см.
[SECRETS.md](SECRETS.md)), затем один раз `make deploy HOST=vpsqa`.

## Прогон

```bash
make setup                              # один раз: ansible-core + community.general
make vault-new                          # один раз: локальный зашифрованный vault.yml (вне git)
make vault-edit                         # общие ключи и ключи активных приложений (сейчас vlooper)
make deploy HOST=vpsqa                  # хост + код + секреты + compose (спросит пароль vault)
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только перематериализовать секреты/конфиги
```

`make deploy` (и его алиас `make provision`) — полный прогон, приводящий хост к
состоянию из репозитория. `make secrets` применяет только роль `files`: удобно после
правки vault, без переклонирования и без перезапуска compose; новые файлы вступят в силу
после следующего `make deploy`/пересоздания сервисов.

Повторный прогон проверяет идемпотентность:

```bash
make deploy HOST=vpsqa
```

## Что делает плейбук

| Роль | Действия |
| --- | --- |
| `base` | `apt update`, базовые пакеты, `fail2ban` + `python3-systemd`, `TZ=Asia/Krasnoyarsk`, swap 4G (`/swapfile-extra` + fstab), `vm.swappiness=10`; sshd jail fail2ban |
| `docker` | официальный apt-репозиторий Docker, `docker-ce`, compose/buildx-плагины, `/etc/docker/daemon.json` (логи `10m × 3`), проверка `hello-world` и `docker compose version`; изменения применяются до старта compose |
| `ufw` | вход только 22/tcp и `tg_proxy_port` (9999), остальное deny |
| `files` | каталоги `/opt/vpsqa/{configs/smlq,configs/vlooper,secrets,vault,backups}` с правами SPEC §6; проверка vault и DSN для активных приложений (`vpsqa_enabled_apps`); материализация `.env`, `configs/vlooper/env`, `squid.conf`, deploy-ключа vpsqa. Конфиги/ключи smlq и notekeeper — только при включении этих приложений |
| `cron` | пакет `cron`, сервис, `/etc/cron.d/vpsqa-backup` на 04:00 (до фазы 4.1 с guard на отсутствующий скрипт) |
| `compose` | клон/обновление `ai-warevo/vpsqa` в `/opt/vpsqa` read-only deploy-ключом (git module), затем `docker compose up -d` (сейчас поднимает инфраструктуру, `vlooper` и `vlooper-egress`) |

## Хост

Провайдер, площадка, железо, порты и альтернативы — [HOSTING.md](HOSTING.md).

## Ещё не сделано (следующие шаги PLAN.md)

- `DOCKER-USER` для публикуемого порта 9999 — шаг 2.4, вместе с `tg-ws-proxy`.
- `backup/backup.sh` и `/etc/cron.d` без guard-а — шаг 4.1.
- Остальные сервисы, бот и мониторинг — Фазы 2–3.
