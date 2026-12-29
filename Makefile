CARGO_BIN := $(HOME)/.cargo/bin
export PATH := $(CARGO_BIN):$(PATH)

OUTPUT_DIR := $(CURDIR)/output
BUNDLE_DIR := $(CURDIR)/src-tauri/target/release/bundle
APP_NAME   := Pocket Presenter.app

.PHONY: all build app dmg dev test install clean

all: build

build app:
	cd src-tauri && cargo tauri build --bundles app
	mkdir -p "$(OUTPUT_DIR)"
	rm -rf "$(OUTPUT_DIR)/$(APP_NAME)"
	cp -R "$(BUNDLE_DIR)/macos/$(APP_NAME)" "$(OUTPUT_DIR)/$(APP_NAME)"
	codesign --force --deep --sign - "$(OUTPUT_DIR)/$(APP_NAME)"
	@echo "✅ Đã xuất ứng dụng tại: $(OUTPUT_DIR)/$(APP_NAME)"

dmg:
	cd src-tauri && cargo tauri build --bundles app,dmg
	mkdir -p "$(OUTPUT_DIR)"
	rm -rf "$(OUTPUT_DIR)/$(APP_NAME)" "$(OUTPUT_DIR)"/*.dmg
	cp -R "$(BUNDLE_DIR)/macos/$(APP_NAME)" "$(OUTPUT_DIR)/$(APP_NAME)"
	codesign --force --deep --sign - "$(OUTPUT_DIR)/$(APP_NAME)"
	cp -f "$(BUNDLE_DIR)/dmg/"*.dmg "$(OUTPUT_DIR)/"
	@echo "✅ Đã xuất ứng dụng & bộ cài .dmg tại: $(OUTPUT_DIR)/"

dev:
	cd src-tauri && cargo tauri dev

test:
	cd src-tauri && cargo test

install: build
	rm -rf "/Applications/$(APP_NAME)"
	cp -R "$(OUTPUT_DIR)/$(APP_NAME)" "/Applications/$(APP_NAME)"
	touch "/Applications/$(APP_NAME)"
	/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/$(APP_NAME)"
	@echo "✅ Đã cài đặt và làm mới icon tại /Applications/$(APP_NAME)"

clean:
	rm -rf "$(OUTPUT_DIR)"
	cd src-tauri && cargo clean
