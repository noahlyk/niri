# noahlyk's niri. Everyday use: `make update` pulls and reinstalls.
PREFIX ?= /usr/local
VERSION = $(shell git describe --tags --long --match 'v[0-9]*' | sed 's/^v//; s/-\([0-9]*\)-g/+\1.g/')
MAKEPKG_ATOMIC ?= $(HOME)/Scripts/system/makepkg-atomic.sh

.PHONY: build check pkg update install uninstall version clean

build:
	NIRI_BUILD_VERSION_STRING="$(VERSION) (noahlyk)" cargo build --release --locked

check:
	cargo fmt --all -- --check
	cargo clippy --all --all-targets --locked
	cargo test --all --exclude niri-visual-tests --locked

# makepkg-atomic when present, plain makepkg otherwise. Builds on disk, not in a tmpfs /tmp.
pkg:
	mkdir -p $(HOME)/.cache/tmp
	TMPDIR=$(HOME)/.cache/tmp $(if $(wildcard $(MAKEPKG_ATOMIC)),$(MAKEPKG_ATOMIC),makepkg) -si

update:
	git pull --ff-only
	$(MAKE) pkg

install: build
	install -Dm755 target/release/niri $(DESTDIR)$(PREFIX)/bin/niri
	install -Dm644 LICENSE NOTICE -t $(DESTDIR)$(PREFIX)/share/licenses/niri-noahlyk/

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/niri
	rm -rf $(DESTDIR)$(PREFIX)/share/licenses/niri-noahlyk

version:
	@echo $(VERSION)

clean:
	cargo clean
