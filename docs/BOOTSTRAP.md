# BOOTSTRAP.md — как хост приводится к нужному состоянию

Пошаговая последовательность — [RUNBOOK.md](RUNBOOK.md). Ручной настройки сервера нет. Состояние хоста описано кодом: `ansible/site.yml` и роли
`ansible/roles/{base,docker,ufw,files,cron,compose,aw_devops_bot}`. Один прогон — и хост соответствует контракту;
повторный прогон — `changed=0`. Любое изменение хоста начинается с правки роли, а не с
команды по ssh.

Всё, что требует локального vault (секреты, конфиги, compose), запускается только с
`--ask-vault-pass`. Сначала заполняется `ansible/group_vars/all/vault.yml` (см.
[SECRETS.md](SECRETS.md)), затем собирается бинарь бота (`make bot-build`) и один раз
выполняется `make deploy HOST=vpsqa`.

## Прогон

```bash
make setup                              # один раз: ansible-core + community.general
make vault-new                          # один раз: локальный зашифрованный vault.yml (вне git)
make vault-edit                         # общие ключи, ключи активных приложений и aw_devops_bot
make bot-build                          # собрать Rust-бинарь бота локально
make deploy HOST=vpsqa                  # хост + код + секреты + compose + host-бот (спросит пароль vault)
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только перематериализовать секреты/конфиги
```

`make deploy` (и его алиас `make provision`) — полный прогон, приводящий хост к
состоянию из репозитория. `make secrets` применяет только роль `files`: удобно после
правки vault, без переклонирования и без перезапуска compose; новые файлы вступят в силу
после следующего `make deploy`/пересоздания сервисов. `/etc/aw-devops-bot/config.json`
эта цель не обновляет — это делает роль `aw_devops_bot` в `make deploy`.

Повторный прогон проверяет идемпотентность:

```bash
make deploy HOST=vpsqa
```

## Что делает плейбук

| Роль | Действия |
| --- | --- |
| `base` | `apt update`, базовые пакеты, `fail2ban` + `python3-systemd`, `TZ=Asia/Krasnoyarsk`, swap 4G (`/swapfile-extra` + fstab), `vm.swappiness=10`; sshd jail fail2ban |
| `docker` | официальный apt-репозиторий Docker, `docker-ce`, compose/buildx-плагины, `/etc/docker/daemon.json` (логи `10m × 3`), проверка `hello-world` и `docker compose version`; изменения применяются до старта compose |
| `ufw` | вход только 22/tcp, `tg_proxy_port` (9999) и `xray_port` (443), остальное deny |
| `files` | каталоги `/opt/vpsqa/{configs/smlq,configs/vlooper,configs/xray,secrets,vault,backups}` с правами SPEC §6; проверка vault и DSN для активных приложений (`vpsqa_enabled_apps`); материализация `.env`, `configs/vlooper/env`, `squid.conf`. Конфиги/ключи smlq, notekeeper и xray (`configs/xray/config.json`) — только при включении этих приложений |
| `cron` | пакет `cron`, сервис, `/etc/cron.d/vpsqa-backup` на 04:00 (до фазы 4.1 с guard на отсутствующий скрипт) |
| `compose` | клон/обновление публичного `ai-warevo/vpsqa` в `/opt/vpsqa` по HTTPS (git module), затем `docker compose up -d --remove-orphans` |
| `aw_devops_bot` | проверяет наличие prebuilt бинаря и заполненность секретов, копирует его в `/usr/local/bin/aw-devops-bot`, пишет `/etc/aw-devops-bot/config.json` (0600) и systemd unit, включает и перезапускает `aw_devops_bot`; rustc/cargo на VPS не ставит |

## Хост

Провайдер, площадка, железо, порты и альтернативы — [HOSTING.md](HOSTING.md).

## Ещё не сделано (следующие шаги PLAN.md)

- Включение `tg_ws_proxy` (шаг 2.4) и Xray/OneXray (шаг 2.7): сервисы в compose.yml,
  `tg_ws_proxy`/`xray` в `vpsqa_enabled_apps`, секреты прокси, `vps_public_ip` и
  `xray_reality_sni` в vault — [PROXY_TGWS.md](PROXY_TGWS.md),
  [PROXY_FOREST.md](PROXY_FOREST.md). Клиентскую ссылку OneXray владелец получает
  локально командой `make xray-link`.
- `backup/backup.sh` и `/etc/cron.d` без guard-а — шаг 4.1.
- Остальные сервисы и мониторинг — Фаза 2; live smoke `aw_devops_bot` — шаг 3.1.
