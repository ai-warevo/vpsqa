# Хост готовится только плейбуками. Ручных команд на сервере нет.
ANSIBLE ?= $(shell command -v ansible-playbook 2>/dev/null || echo $(CURDIR)/../.venv-ansible/bin/ansible-playbook)
GALAXY ?= $(dir $(ANSIBLE))ansible-galaxy
VAULT ?= $(dir $(ANSIBLE))ansible-vault
HOST ?=
KEY ?=
ASK ?=
ARGS ?=

# HOME может быть не-writable (контейнер); ansible-core 2.19+ пишет в ANSIBLE_HOME
export ANSIBLE_HOME ?= $(CURDIR)/.ansible
export ANSIBLE_LOCAL_TEMP ?= /tmp/ansible-tmp

.PHONY: help setup deps inventory syntax provision secrets vault-new vault-edit vault-view

help:
	@echo "make setup                     один раз: поставить ansible-core и коллекции"
	@echo "make provision HOST=vpsqa      привести хост к состоянию из ansible/site.yml"
	@echo "make secrets HOST=vpsqa ARGS=--ask-vault-pass   материализовать секреты из vault"
	@echo "make vault-new | vault-edit | vault-view        локальный vault.yml (вне git): создать/править/посмотреть"
	@echo "make syntax                    проверка синтаксиса плейбуков"
	@echo "ASK=-k                         если ssh просит пароль вместо ключа"

setup:
	./scripts/control-machine-setup.sh

deps:
	cd ansible && $(GALAXY) collection install -r requirements.yml

inventory:
	@test -n "$(HOST)" || { echo "usage: make provision HOST=<vpsqa|ip>"; exit 1; }
	@printf '[vpsqa]\nvpsqa ansible_host=%s ansible_user=root %s\n' "$(HOST)" "$(if $(KEY),ansible_ssh_private_key_file=$(KEY),)" > ansible/inventory.ini
	@echo "ansible/inventory.ini -> vpsqa $(HOST)"

syntax:
	cd ansible && $(ANSIBLE) --syntax-check site.yml secrets.yml

provision: inventory
	cd ansible && $(ANSIBLE) site.yml $(ASK) $(ARGS)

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
