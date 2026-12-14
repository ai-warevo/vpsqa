# AGENTS.md — Engineering Rules for vpsqa

These rules are non-negotiable for any coding agent working on this repository.
The contracts are [SPEC.md](SPEC.md), [PLAN.md](PLAN.md) and the operator runbook in
[docs/RUNBOOK.md](docs/RUNBOOK.md); where this file and those disagree, this file's security
and execution boundaries win.

## 1. Public repository, zero secrets

This repository is public. Agents must never create, read, print, commit, or request real
passwords, API keys, tokens, SSH private keys, or vault passphrases.

* Only placeholder templates are allowed in git: `*.example.*` files and values literally
  written as `CHANGE_ME`.
* Real values must never appear in repository files, commits, branch names, issues, pull
  requests, logs, terminal output, screenshots, or chat messages.
* Do not write real secret values to new files, and do not copy them from the environment,
  the vault, or an operator's message into anything you produce.
* Before handing work back, check that the diff contains no real credentials; if any value
  looks like a real secret, stop and report it to the operator without repeating the value.

## 2. Vault isolation

Real secrets live exclusively in the local `ansible/group_vars/all/vault.yml` (gitignored),
managed manually by the human operator with `ansible-vault`.

* Agents must never inspect, decrypt, edit, move, copy, or delete `vault.yml`, any file
  derived from it, or any vault password file.
* Never run `ansible-vault`, `make vault-new`, `make vault-edit`, `make vault-view`,
  `make secrets`, or any command that prompts for or consumes a vault passphrase.
* Never add real values to the committed template `ansible/group_vars/all/vault.example.yml`;
  it contains placeholders only.
* Do not request the vault password, a token, or a key from the operator: the answer is to
  point them at the manual step instead.

## 3. No direct VPS execution

Agents work strictly on local repository files (`ansible/*`, `Makefile`,
`scripts/`, `docs/`, and local deployment manifests) and local dry-run checks. Allowed local checks include
`ansible-lint`, `ansible-playbook --syntax-check`, `make syntax`, and
`docker compose config -q`.

* Never run `ssh`, `scp`, `rsync` to the server, `make provision`, `make secrets`,
  `make deploy`, `make inventory` against a live host, or any other command that reaches
  the VPS or changes it.
* Never ask for the server IP or SSH key, and never store them.
* All remote provisioning and deployment commands are executed manually by the human
  operator from their control machine. The agent's job ends with the local change and the
  exact next command.

## 4. Ask the human before any remote or secret step

Whenever a step requires live VPS access, vault decryption, or secret entry, stop and hand
the step to the operator:

1. Give the exact command to run, with placeholders where a secret is involved.
2. Ask the operator to paste back the sanitized output.
3. Do not fabricate, guess, or paraphrase command output.

Only continue from what the operator actually reports. Never ask the operator to paste a
secret value itself; if output contains one, ask them to redact it before pasting.
