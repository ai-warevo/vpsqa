# Хост готовится только плейбуками. Ручных команд на сервере нет.
ANSIBLE ?= $(shell command -v ansible-playbook 2>/dev/null || echo $(CURDIR)/../.venv-ansible/bin/ansible-playbook)
GALAXY ?= $(dir $(ANSIBLE))ansible-galaxy
VAULT ?= $(dir $(ANSIBLE))ansible-vault
HOST ?=
KEY ?=
ASK ?=
ARGS ?=
COMPOSE ?= docker compose
CARGO ?= cargo
ENV_FILE ?= .env
MODEL_PROFILES := tokenplan deepseek zai
MODEL_PROFILE := $(word 2,$(MAKECMDGOALS))
PROVIDERS_FILE ?= configs/vlooper/providers.yaml

# HOME может быть не-writable (контейнер); ansible-core 2.19+ пишет в ANSIBLE_HOME
export ANSIBLE_HOME ?= $(CURDIR)/.ansible
export ANSIBLE_LOCAL_TEMP ?= /tmp/ansible-tmp

ifeq ($(filter set-models,$(MAKECMDGOALS)),set-models)
ifeq ($(MODEL_PROFILE),)
$(error set-models: укажи профиль: $(MODEL_PROFILES))
else ifeq ($(MODEL_PROFILE),tokenplan)
MODEL_DEFAULT := tokenplan/deepseek-v4-pro
MODEL_ESCALATED := tokenplan/deepseek-v4-pro
else ifeq ($(MODEL_PROFILE),deepseek)
MODEL_DEFAULT := deepseek/deepseek-flash\#high
MODEL_ESCALATED := deepseek/deepseek-v4-pro\#high
else ifeq ($(MODEL_PROFILE),zai)
MODEL_DEFAULT := zai/glm-5.4
MODEL_ESCALATED := zai/glm-5.4
else
$(error set-models: неизвестный профиль '$(MODEL_PROFILE)'; доступно: $(MODEL_PROFILES))
endif
endif

.PHONY: help setup deps inventory syntax provision secrets vault-new vault-edit vault-view \
	xray-link deploy up down ps logs pull backup restore check bot-build bot-check \
	set-models $(MODEL_PROFILES)

help:
	@echo "make setup                     один раз: поставить ansible-core и коллекции"
	@echo "make deploy HOST=vpsqa         хост + код + секреты + compose (спросит пароль vault)"
	@echo "make provision HOST=vpsqa      алиас deploy"
	@echo "make secrets HOST=vpsqa ARGS=--ask-vault-pass   перематериализовать секреты/конфиги"
	@echo "make vault-new | vault-edit | vault-view        локальный vault.yml (вне git): создать/править/посмотреть"
	@echo "make xray-link                 напечатать vless:// для OneXray из локального vault (спросит пароль vault)"
	@echo "make up | down | ps | logs     локальный docker compose (ENV_FILE, ARGS для logs)"
	@echo "make pull                      обновить образы compose"
	@echo "make set-models <profile>      модели ($(MODEL_PROFILES)) + restart vlooper"
	@echo "make backup | restore          бэкап/восстановление (появятся в Фазе 4)"
	@echo "make bot-build                 собрать aw-devops-bot локально (release, --locked)"
	@echo "make bot-check                 fmt + clippy + tests aw-devops-bot"
	@echo "make check                     compose config + контракт .env.example + syntax"
	@echo "make syntax                    проверка синтаксиса плейбуков"
	@echo "ASK=-k                         если ssh просит пароль вместо ключа"

setup:
	./scripts/control-machine-setup.sh

deps:
	cd ansible && $(GALAXY) collection install -r requirements.yml

inventory:
	@test -n "$(HOST)" || { echo "usage: make deploy HOST=<vpsqa|ip>"; exit 1; }
	@printf '[vpsqa]\nvpsqa ansible_host=%s ansible_user=root %s\n' "$(HOST)" "$(if $(KEY),ansible_ssh_private_key_file=$(KEY),)" > ansible/inventory.ini
	@echo "ansible/inventory.ini -> vpsqa $(HOST)"

syntax:
	cd ansible && $(ANSIBLE) --syntax-check site.yml secrets.yml xray-link.yml

deploy: inventory
	cd ansible && $(ANSIBLE) -i inventory.ini site.yml --ask-vault-pass $(ASK) $(ARGS)

provision: deploy

up:
	$(COMPOSE) --env-file $(ENV_FILE) up -d

down:
	$(COMPOSE) --env-file $(ENV_FILE) down

ps:
	$(COMPOSE) --env-file $(ENV_FILE) ps

logs:
	$(COMPOSE) --env-file $(ENV_FILE) logs $(ARGS)

pull:
	$(COMPOSE) --env-file $(ENV_FILE) pull

backup:
	@test -x backup/backup.sh || { echo "backup/backup.sh ещё не добавлен (PLAN 4.1)"; exit 1; }
	./backup/backup.sh

restore:
	@test -x backup/restore.sh || { echo "backup/restore.sh ещё не добавлен (PLAN 4.2)"; exit 1; }
	./backup/restore.sh

set-models:
	@test -f $(PROVIDERS_FILE) || { echo "$(PROVIDERS_FILE) не найден — сначала make deploy"; exit 1; }
	@sed -i \
		-e 's|^default_model:.*|default_model: $(MODEL_DEFAULT)|' \
		-e 's|^escalated_model:.*|escalated_model: $(MODEL_ESCALATED)|' \
		$(PROVIDERS_FILE)
	@grep -E '^(default_model|escalated_model):' $(PROVIDERS_FILE)
	$(COMPOSE) restart vlooper

$(MODEL_PROFILES):
	@:

check:
	$(COMPOSE) --env-file .env.example config -q
	./scripts/check-env-example.sh
	$(MAKE) --no-print-directory syntax

bot-build:
	cd bot && $(CARGO) build --release --locked

bot-check:
	cd bot && $(CARGO) fmt --check
	cd bot && $(CARGO) clippy --all-targets -- -D warnings
	cd bot && $(CARGO) test

secrets: inventory
	cd ansible && $(ANSIBLE) secrets.yml $(ASK) $(ARGS)

vault-new:
	@test ! -f ansible/group_vars/all/vault.yml || { echo "vault.yml уже есть — правь через make vault-edit"; exit 1; }
	cd ansible && $(VAULT) encrypt --output group_vars/all/vault.yml group_vars/all/vault.example.yml
	@echo "vault.yml создан из шаблона (CHANGE_ME); впиши значения: make vault-edit"

vault-edit:
	cd ansible && $(VAULT) edit group_vars/all/vault.yml

vault-view:
	cd ansible && $(VAULT) view group_vars/all/vault.yml

xray-link:
	@echo "vless:// — секрет: не публикуй вывод в чатах и логах." >&2
	cd ansible && $(ANSIBLE) -i localhost, --ask-vault-pass xray-link.yml
