PORT ?= 3030
URL := http://localhost:$(PORT)

.PHONY: up down restart logs open build dev ensure-docker help

help:
	@echo "Bitwarden Maid targets:"
	@echo "  make up       Start Docker if needed, build & run container, and open in browser"
	@echo "  make down     Stop and remove Docker container"
	@echo "  make restart  Restart Docker container"
	@echo "  make logs     Tail Docker container logs"
	@echo "  make open     Open $(URL) in your browser"
	@echo "  make build    Rebuild Docker image"
	@echo "  make dev      Build frontend and run Rust backend locally (no Docker)"

ensure-docker:
	@if ! docker info >/dev/null 2>&1; then \
		echo "Docker daemon is not running — starting Docker..."; \
		if [ -d "/Applications/Docker.app" ]; then \
			open -a Docker; \
		elif command -v colima >/dev/null 2>&1; then \
			colima start; \
		else \
			echo "Error: Docker is not running and could not be started automatically."; \
			exit 1; \
		fi; \
		for i in $$(seq 1 60); do \
			if docker info >/dev/null 2>&1; then \
				echo "Docker daemon is ready."; \
				break; \
			fi; \
			sleep 1; \
		done; \
		if ! docker info >/dev/null 2>&1; then \
			echo "Error: Timed out waiting for Docker daemon."; \
			exit 1; \
		fi; \
	fi

up: ensure-docker
	docker compose up -d --build
	@echo "Waiting for Bitwarden Maid at $(URL)..."
	@ready=0; \
	for i in $$(seq 1 30); do \
		if curl -sf $(URL)/api/status >/dev/null 2>&1; then \
			ready=1; \
			echo "Ready! Opening $(URL)"; \
			break; \
		fi; \
		sleep 1; \
	done; \
	if [ "$$ready" -ne 1 ]; then \
		echo "Error: Bitwarden Maid did not respond at $(URL). Recent logs:"; \
		docker compose logs --tail=30; \
		exit 1; \
	fi
	@$(MAKE) open

down:
	docker compose down

restart:
	docker compose restart

logs:
	docker compose logs -f

build: ensure-docker
	docker compose build

open:
	@if command -v open >/dev/null 2>&1; then \
		open "$(URL)"; \
	elif command -v xdg-open >/dev/null 2>&1; then \
		xdg-open "$(URL)"; \
	else \
		echo "Open $(URL) in your browser."; \
	fi

dev:
	cd frontend && npm run build
	cd backend && cargo run --release
