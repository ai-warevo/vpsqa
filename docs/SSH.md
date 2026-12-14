# SSH-доступ к VPS

Один раз настраивается на машине, откуда ходим на сервер (WSL/ноутбук); дальше — только
`ssh vpsqa`. Пароль root из панели провайдера нужен ровно в шаге 3 и хранится в менеджере
паролей, в репозиторий и чат он не попадает.

## 1. Ключ и алиас на хостовой машине

```bash
VPS_IP="<реальный IPv4 сервера>"

mkdir -p ~/.ssh && chmod 700 ~/.ssh

# отдельный ключ именно для этого сервера, без парольной фразы
ssh-keygen -t ed25519 -f ~/.ssh/id_ed25519_vpsqa -C "vpsqa" -N ""

# один раз: подсунет ключ на сервер и спросит пароль root из панели
ssh-copy-id -i ~/.ssh/id_ed25519_vpsqa.pub "root@${VPS_IP}"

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
ssh vpsqa 'nproc; free -h | head -2; . /etc/os-release && echo "$PRETTY_NAME"'
```

Ожидаемо: 8 vCPU, ~15 GiB RAM, swap 4.5 GiB, `Ubuntu 26.04 LTS`.

## 2. Как этим пользуется Ansible

`~/.ssh/config` уже знает хост, поэтому вместо IP можно отдать алиас:

```bash
make deps                                  # один раз: community.general
make provision HOST=vpsqa                  # без -k: ключ найдётся по алиасу
```

Если алиаса нет:

```bash
make provision HOST=<IP> KEY=~/.ssh/id_ed25519_vpsqa
```

Повторный прогон обязан дать `changed=0` — это проверка, что хост не разъехался с кодом.

## 3. Доступ из агентской песочницы (опционально, отдельный ключ)

Агентская песочница DSH — отдельный контейнер со своим `~/.ssh`, ключ хостовой машины ей не
виден. Если нужно, чтобы плейбуки гонял агент, добавляется второй, отдельный ключ с
ограничениями (`restrict` — без pty, форвардинга и ssh-агента):

```bash
mkdir -p ~/.ssh && chmod 700 ~/.ssh
echo 'restrict ssh-ed25519 <публичный ключ песочницы> vpsqa-ansible' >> ~/.ssh/authorized_keys
chmod 600 ~/.ssh/authorized_keys
```

Отзыв — одна строка, действует сразу:

```bash
sed -i '/vpsqa-ansible/d' ~/.ssh/authorized_keys
```

Ограничения этого пути — в README/чате: root-ключ не даёт технических гарантий, но секреты и
так остаются в локальном ansible-vault-файле (вне git), а пароль vault есть только у владельца.

## 4. Ротация

```bash
ssh-keygen -t ed25519 -f ~/.ssh/id_ed25519_vpsqa_new -C "vpsqa" -N ""
ssh-copy-id -i ~/.ssh/id_ed25519_vpsqa_new.pub root@<IP>
# правим IdentityFile в ~/.ssh/config, проверяем ssh vpsqa, затем убираем старую строку:
ssh vpsqa "sed -i '\|$(ssh-keygen -yf ~/.ssh/id_ed25519_vpsqa) |d' ~/.ssh/authorized_keys"
```

## 5. Осознанно не сделано

- sshd hardening (`PasswordAuthentication no`, `PermitRootLogin prohibit-password`) — только
  после того, как ключевой доступ подтверждён на живой машине, иначе риск потерять доступ.
- fail2ban на 22/tcp — роль `ufw` закрывает всё, кроме 22; fail2ban добавляется в 1.4.
