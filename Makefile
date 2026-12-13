# Build and install OneCoat yourself on Debian-based systems (Debian 12+, Ubuntu/Pop!_OS 24.04+)
# and on Arch-based systems (Arch, Manjaro, EndeavourOS; fixed on demand, INTENTIONS 151).
# NixOS uses the flake instead (nix run .).
#
#   make deps       install the build tools and libraries (asks for sudo; apt or pacman)
#   make            build the release binary (target/release/onecoat-viewer)
#   make install    install for your user into ~/.local (no sudo); PREFIX=/usr/local for all users
#   make uninstall  remove what install put there
#   make test       run the test suite
#   make deb        build the .deb in Debian 12 (needs Docker), see tools/deb/

PREFIX  ?= $(HOME)/.local
ifeq ($(strip $(PREFIX)),)
$(error PREFIX is empty)
endif
BIN      = $(DESTDIR)$(PREFIX)/bin
SHARE    = $(DESTDIR)$(PREFIX)/share
CARGO   ?= cargo
SUDO    ?= sudo

DEBIAN_PKGS = build-essential pkg-config curl ca-certificates libgl1 libegl1 libxkbcommon0 \
              libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libwayland-egl1 libx11-6 \
              libx11-xcb1 libxcursor1 libxrandr2 libxi6 xdg-desktop-portal xdg-utils
ARCH_PKGS   = base-devel rust libglvnd mesa libxkbcommon libxkbcommon-x11 wayland libx11 \
              libxcursor libxrandr libxi xdg-desktop-portal xdg-utils

.PHONY: all build deps deps-debian deps-arch rustup install uninstall test deb clean

all: build

build:
	$(CARGO) build --release --locked

target/release/onecoat-viewer:
	$(CARGO) build --release --locked

test:
	$(CARGO) test --locked

# Pick the package manager that is there.
deps:
	@if command -v apt-get >/dev/null; then $(MAKE) deps-debian; \
	elif command -v pacman >/dev/null; then $(MAKE) deps-arch; \
	else echo "Neither apt nor pacman found: install Rust 1.95+ and the libraries in this Makefile yourself."; exit 1; fi

deps-debian:
	$(SUDO) apt-get install -y $(DEBIAN_PKGS)
	@$(MAKE) rustup

# Arch's own rust package is new enough.
deps-arch:
	$(SUDO) pacman -S --needed $(ARCH_PKGS)

# Debian's and Ubuntu's rustc is older than the 1.95 that eframe needs, so use rustup.
rustup:
	@if command -v rustup >/dev/null; then rustup update stable; \
	else curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y; \
	echo "Rust installed. Open a new terminal (or: . ~/.cargo/env), then run make."; fi

# Depends on the file, not on build, so `sudo make install` after `make` doesn't run cargo as root.
install: target/release/onecoat-viewer
	install -Dm755 target/release/onecoat-viewer $(BIN)/onecoat-viewer
	mkdir -p $(SHARE)/onecoat-viewer
	rm -rf $(SHARE)/onecoat-viewer/fonts $(SHARE)/onecoat-viewer/icons
	cp -r fonts icons $(SHARE)/onecoat-viewer/
	install -Dm644 assets/onecoat-viewer.desktop $(SHARE)/applications/onecoat-viewer.desktop
	install -Dm644 assets/onecoat-viewer.svg $(SHARE)/icons/hicolor/scalable/apps/onecoat-viewer.svg
	install -Dm644 assets/onecoat-viewer.png $(SHARE)/icons/hicolor/256x256/apps/onecoat-viewer.png
	install -Dm644 THIRD-PARTY-NOTICES.txt $(SHARE)/doc/onecoat-viewer/THIRD-PARTY-NOTICES.txt
	@echo "Installed into $(PREFIX). Start it with: onecoat-viewer"

uninstall:
	rm -f $(BIN)/onecoat-viewer $(SHARE)/applications/onecoat-viewer.desktop
	rm -f $(SHARE)/icons/hicolor/scalable/apps/onecoat-viewer.svg $(SHARE)/icons/hicolor/256x256/apps/onecoat-viewer.png
	rm -rf $(SHARE)/onecoat-viewer $(SHARE)/doc/onecoat-viewer

deb:
	tools/deb/build.sh

clean:
	$(CARGO) clean
