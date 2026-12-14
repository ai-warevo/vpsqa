# Хост готовится только плейбуком. Ручных команд на сервере нет.
ANSIBLE ?= $(shell command -v ansible-playbook 2>/dev/null || echo $(CURDIR)/../.venv-ansible/bin/ansible-playbook)
GALAXY ?= $(dir $(ANSIBLE))ansible-galaxy
HOST ?=
KEY ?=
ASK ?= $(if $(KEY),,-k)
ARGS ?=

# HOME может быть не-writable (контейнер); ansible-core 2.19+ пишет в ANSIBLE_HOME
export ANSIBLE_HOME ?= $(CURDIR)/.ansible
export ANSIBLE_LOCAL_TEMP ?= /tmp/ansible-tmp

.PHONY: help deps inventory syntax provision

help:
	@echo "make provision HOST=<ip>     привести хост к состоянию из ansible/site.yml (спросит пароль ssh)"
	@echo "make provision HOST=<ip> KEY=<privkey>  по ssh-ключу, без пароля"
	@echo "make syntax                  проверка синтаксиса плейбука"

deps:
	cd ansible && $(GALAXY) collection install -r requirements.yml

inventory:
	@test -n "$(HOST)" || { echo "usage: make provision HOST=<vps-ip>"; exit 1; }
	@printf '[vpsqa]\nvpsqa ansible_host=%s ansible_user=root %s\n' "$(HOST)" "$(if $(KEY),ansible_ssh_private_key_file=$(KEY),)" > ansible/inventory.ini
	@echo "ansible/inventory.ini -> vpsqa $(HOST)"

syntax:
	cd ansible && $(ANSIBLE) --syntax-check site.yml

provision: inventory
	cd ansible && $(ANSIBLE) site.yml $(ASK) $(ARGS)
