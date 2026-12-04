.PHONY: help fmt check test wasm wasm-loaders storybook storybook-deps storybook-wasm storybook-assets storybook-static probe desktop clean

# The publishable package. Separate from `storybook/public/pkg` on purpose: the
# demo builds with the model loaders on, and a shipped app usually should not.
WASM_PKG := dist/pkg
STORYBOOK_DIR := storybook
STORYBOOK_PORT ?= 6006

help:
	@echo "mini_gpu — web-first WebGPU rendering engine"
	@echo ""
	@echo "  make storybook        build the wasm package and serve Storybook  <- the demo"
	@echo "  make storybook-static build a static Storybook into $(STORYBOOK_DIR)/storybook-static"
	@echo "  make probe            verify every story in headless Chrome"
	@echo ""
	@echo "  make wasm             build the minimal wasm/JS package into $(WASM_PKG)"
	@echo "  make wasm-loaders     build it with .obj/.glb support (larger)"
	@echo ""
	@echo "  make check            type-check the library, examples and wasm crate"
	@echo "  make test             run the test suite"
	@echo "  make fmt              format the workspace"
	@echo ""
	@echo "  The Rust examples are the headless/batch reference — every capability"
	@echo "  they show is also a Storybook story:"
	@echo "  make triangle | window | image | camera | sprite | blinn"
	@echo "  make geometry | instance | graph | objloader | gltf"
	@echo "                orthographic_camera | compute"
	@echo ""

# ---- wasm packages -----------------------------------------------------------

# wasm-pack 0.15 forwards anything it does not recognise to `cargo build`, and
# `--features` is one of those. Because that passthrough list is variadic and
# comes last, every wasm-pack flag written *after* `--features` gets swallowed by
# cargo too — `cargo build --out-dir` then fails with "unexpected argument".
# So: wasm-pack's own flags first, `--features` last. Keep it that way.
wasm:
	wasm-pack build crates/mini_gpu_web --target web --release --out-dir ../../$(WASM_PKG)

# The full package, with the `.obj` / `.glb` / image parsers compiled in.
wasm-loaders:
	wasm-pack build crates/mini_gpu_web --target web --release --out-dir ../../$(WASM_PKG) --features loaders

# ---- storybook ---------------------------------------------------------------

# Storybook is the demo: every engine capability as an isolated canvas.
# `public/` is a plain static directory, so the stories load the *shipped* wasm
# artifact rather than a bundled copy of it.
STORYBOOK_PUBLIC := $(STORYBOOK_DIR)/public

# Overridable so CI can use `npm ci` (which fails loudly if the lockfile has
# drifted) while a local `make storybook` stays fast and incremental.
STORYBOOK_INSTALL ?= npm install --no-audit --no-fund

storybook-deps:
	@cd $(STORYBOOK_DIR) && $(STORYBOOK_INSTALL)

# The Storybook build carries the model loaders so that the `Loading/` stories
# actually load something. That is not free: `loaders` takes the gzipped wasm
# from ~406 KiB to ~644 KiB, which is why this is a separate target from
# `make wasm` and not the default.
storybook-wasm: storybook-deps
	wasm-pack build crates/mini_gpu_web --target web --release \
		--out-dir ../../$(STORYBOOK_PUBLIC)/pkg --features loaders

# The example assets, served at `/examples/…` for the Loading stories.
# Not `assets/`: that is Vite's own output directory in a static build, and two
# unrelated things sharing a directory name is a trap.
STORYBOOK_ASSETS := $(STORYBOOK_PUBLIC)/examples

# Deletes the two paths it manages rather than the whole directory: scoped, so a
# stray file someone dropped in by hand is not silently removed.
storybook-assets:
	@mkdir -p $(STORYBOOK_ASSETS)
	@rm -rf $(STORYBOOK_ASSETS)/models
	@rm -f $(STORYBOOK_ASSETS)/case.jpg
	@cp -R examples/models $(STORYBOOK_ASSETS)/models
	@cp examples/case.jpg $(STORYBOOK_ASSETS)/case.jpg
	@echo "assets: $$(find $(STORYBOOK_ASSETS) -type f | wc -l | tr -d ' ') files"

storybook: storybook-wasm storybook-assets
	@echo "storybook on http://127.0.0.1:$(STORYBOOK_PORT)/"
	@cd $(STORYBOOK_DIR) && npm run storybook

storybook-static: storybook-wasm storybook-assets
	@cd $(STORYBOOK_DIR) && npm run build
	@du -sh $(STORYBOOK_DIR)/storybook-static

# End-to-end verification: serve the built Storybook, then walk every story in
# headless Chrome, screenshotting each one and failing on any console error or
# uncaught exception. Self-contained on purpose — a separately started server
# gets reaped when its launching shell exits.
#
# On success one screenshot is copied to docs/storybook.png, which is what the
# README shows. That is the only binary the probe writes into the repo; the rest
# of the run lands in /tmp.
#
# Needs a Chrome that can do WebGPU; override with `make probe CHROME=...`.
CHROME ?= "$(HOME)/Library/Caches/ms-playwright/chromium-1228/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
PROBE_PORT ?= 6007
PROBE_OUT ?= /tmp/mini_gpu-stories
HERO_STORY ?= materials--blinn-phong

probe: storybook-static
	@echo "serving $(STORYBOOK_DIR)/storybook-static on $(PROBE_PORT)"
	@(cd $(STORYBOOK_DIR)/storybook-static && python3 -m http.server $(PROBE_PORT) --bind 127.0.0.1) >/dev/null 2>&1 & \
	SERVE_PID=$$!; \
	$(CHROME) --headless=new --no-sandbox --disable-gpu-sandbox \
		--enable-unsafe-webgpu --use-angle=metal --window-size=1024,640 \
		--user-data-dir=/tmp/mini_gpu-probe --remote-debugging-port=9222 \
		about:blank >/tmp/mini_gpu-chrome.log 2>&1 & \
	CHROME_PID=$$!; \
	sleep 4; \
	node scripts/probe.mjs --base http://127.0.0.1:$(PROBE_PORT) --out $(PROBE_OUT); \
	RC=$$?; \
	kill $$CHROME_PID $$SERVE_PID 2>/dev/null || true; \
	if [ $$RC -eq 0 ] && [ -f "$(PROBE_OUT)/$(HERO_STORY).png" ]; then \
		mkdir -p docs; \
		cp "$(PROBE_OUT)/$(HERO_STORY).png" docs/storybook.png; \
		echo "hero screenshot -> docs/storybook.png (from $(HERO_STORY))"; \
	fi; \
	exit $$RC

# ---- checks ------------------------------------------------------------------


fmt:
	cargo fmt --all

check:
	# `.cargo/config.toml` scopes `--cfg=web_sys_unstable_apis` to wasm32,
	# so native builds stay untouched.
	cargo check --all-targets
	cargo check -p mini_gpu_web --target wasm32-unknown-unknown

test:
	cargo test

clean:
	cargo clean
	rm -rf $(WASM_PKG) $(STORYBOOK_DIR)/storybook-static
	rm -rf $(STORYBOOK_PUBLIC)/pkg $(STORYBOOK_PUBLIC)/examples

# ---- desktop examples --------------------------------------------------------

triangle:
	cargo run --example triangle

window:
	cargo run --example window

image:
	cargo run --example image

camera:
	cargo run --example camera

sprite:
	cargo run --example sprite

blinn:
	cargo run --example blinn

geometry:
	cargo run --example geometry

instance:
	cargo run --example instance

graph:
	cargo run --example graph

objloader:
	cargo run --example objloader

gltf:
	cargo run --example gltf

orthographic_camera:
	cargo run --example orthographic_camera

compute:
	cargo run --example compute
