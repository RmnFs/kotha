# Building Kotha

Kotha is a Tauri 2 desktop application with a React/TypeScript frontend and Rust backend.

## Common prerequisites

- Current stable [Rust](https://rustup.rs/)
- [Bun](https://bun.sh/)
- [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/)
- CMake and a C/C++ toolchain for the native transcription libraries

Clone and install:

```bash
git clone https://github.com/RmnFs/kotha.git
cd kotha
bun install
```

Run the application:

```bash
bun run tauri dev
```

Build the frontend or a native bundle:

```bash
bun run build
bun run tauri build
```

## macOS

Install Xcode or the Xcode Command Line Tools:

```bash
xcode-select --install
```

Apple Silicon uses Metal acceleration. Intel macOS builds need a dynamically linked ONNX Runtime:

```bash
brew install onnxruntime
ORT_LIB_LOCATION="$(brew --prefix onnxruntime)/lib" ORT_PREFER_DYNAMIC_LINK=1 bun run tauri dev
```

Use the same environment variables with `bun run tauri build` for an Intel production bundle.

The Apple Intelligence bridge requires a compatible full Xcode installation. To compile with the stub when that SDK is unavailable:

```bash
KOTHA_FORCE_AI_STUB=1 bun run tauri dev
```

### Install on your own Mac

```bash
bun run tauri build --bundles app
open -R src-tauri/target/release/bundle/macos/Kotha.app
```

Quit any running Kotha with Cmd+Q, then drag `Kotha.app` into Applications and choose **Replace** if asked. Drag the `.app`, not the plain `kotha` file in `target/release`. Settings, keys, history, and models are stored outside the app and are kept.

- A build you made yourself also offers new versions from GitHub in **About**. Installing one replaces your build.
- The installed app and `bun run tauri dev` share the same data, and only one can run at a time.
- To test with separate settings, keys, history and models, give the test version its own identifier. Quit the installed app first, or both react to the same shortcuts:

  ```bash
  bun run tauri dev --config '{"identifier":"rmn.kotha.test"}'
  ```

- Without a certificate, every build looks like a new app to macOS, which may ask for microphone and accessibility access again. If a permission is on but does not work, remove Kotha from that list and add it again. A certificate of your own prevents this; see below.
- Use `--bundles app,dmg` to also create a DMG.

## Windows

Install:

- Visual Studio 2022 Build Tools with **Desktop development with C++**
- CMake
- LunarG Vulkan SDK

```powershell
winget install Kitware.CMake
winget install KhronosGroup.VulkanSDK
```

Open a new terminal after installing the Vulkan SDK. `transcribe-cpp` mitigates the traditional 260-character build-path limit automatically; if corporate policy prevents its short-path junction, use a short Cargo target directory:

```powershell
$env:CARGO_TARGET_DIR = "C:\kotha-target"
bun run tauri build
```

Kotha does not currently configure Windows code signing. Locally built installers and public release artifacts may trigger SmartScreen warnings.

## Linux

Ubuntu/Debian dependencies:

```bash
sudo apt update
sudo apt install build-essential clang libclang-dev libevdev-dev libasound2-dev \
  pkg-config libssl-dev libvulkan-dev vulkan-tools glslc spirv-headers \
  glslang-tools libgtk-3-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libgtk-layer-shell0 \
  libgtk-layer-shell-dev libopenblas-dev patchelf cmake
```

Fedora/RHEL dependencies:

```bash
sudo dnf groupinstall "Development Tools"
sudo dnf install alsa-lib-devel pkgconf openssl-devel vulkan-devel glslc \
  clang clang-devel libevdev-devel spirv-headers-devel spirv-tools-devel \
  glslang gtk3-devel webkit2gtk4.1-devel libappindicator-gtk3-devel \
  librsvg2-devel gtk-layer-shell gtk-layer-shell-devel openblas-devel cmake
```

Arch dependencies:

```bash
sudo pacman -S base-devel clang libevdev shaderc spirv-headers glslang \
  alsa-lib pkgconf openssl vulkan-devel gtk3 webkit2gtk-4.1 \
  libappindicator-gtk3 librsvg gtk-layer-shell openblas cmake
```

The `.deb` and `.rpm` bundles install native runtime libraries under `/usr/lib/Kotha/`; the executable's rpath resolves that private directory. AppImage keeps its libraries inside the image.

To diagnose GTK Layer Shell compatibility:

```bash
KOTHA_NO_GTK_LAYER_SHELL=1 bun run tauri dev
```

## Tests and formatting

```bash
bun run build
bun run lint
bun run format:check
cargo test --manifest-path src-tauri/Cargo.toml
```

## Upgrading Tauri

A new Tauri can compile on a Mac and still break Windows or Linux. Check these every time:

- **JavaScript and Rust versions:** `@tauri-apps/api` and `tauri` must have the same major and minor version, and so must each plugin and its crate. The build stops otherwise.
- **`windows` in `Cargo.toml`** must be the version Tauri uses, because `overlay.rs` passes window handles between them. Only a Windows build shows the mistake.
- **`nsis/installer.nsi`** is our copy of Tauri's Windows installer script. Compare it with the one in the new `tauri-bundler` and take over the changes; its first lines name the version it is based on.
- **`gtk` and `gtk-layer-shell`** (Linux) must match Tauri's `gtk`. Tauri 2.13 needs `gtk` 0.19, and `gtk-layer-shell` 0.8 only fits 0.18, so Kotha stays on 2.12 for now.
- **Recording bar on Windows:** `set_windows_overlay_visible` in `overlay.rs` can go once a Tauri release contains [tao #1358](https://github.com/tauri-apps/tao/pull/1358).

Afterwards, run **Build Windows** (below) and try the installer on a real PC.

## GitHub builds

- `checks.yml` validates frontend build/lint/formatting and Rust tests. It runs only when started by hand.
- `build.yml` is the reusable macOS, Windows, and Linux packaging workflow.
- `build-windows.yml` makes only the Windows installer, to try it out. Start it by hand; the installer is at the bottom of the finished run, under **Artifacts**. Nothing is released.
- `release.yml` is manually triggered and creates a draft GitHub Release with platform bundles.

`build.yml` has three separate switches, all off unless a workflow turns them on: `sign-macos` (the self-made Mac certificate), `make-updates` (signed files for the Update button) and `sign-windows` (Azure, which Kotha does not have). Builds without them need no secrets.

## Keep the macOS permissions

macOS remembers a permission together with the app's signature. A certificate you make yourself is free and stays the same for every build, so the permissions stay too. It is not from Apple, so a downloaded Kotha still shows a warning the first time.

1. Open **Keychain Access**, then the menu **Keychain Access → Certificate Assistant → Create a Certificate…**
2. Name: `Kotha Signing`. Identity Type: **Self-Signed Root**. Certificate Type: **Code Signing**. Tick **Let me override defaults**.
3. Set **Validity Period (days)** to `3650`. The default is one year.
4. Leave the email address and the other personal fields empty, and untick **Include Subject Alternate Name Extension**: the certificate goes into every copy of Kotha, where anyone can read it. Leave the other screens as they are, and choose the **login** keychain.

Build with it:

```bash
APPLE_SIGNING_IDENTITY="Kotha Signing" bun run tauri build --bundles app
```

macOS asks once whether `codesign` may use the key: choose **Always Allow**. The certificate does not have to be marked as trusted; `security find-identity -v` hides it for that reason, and that is fine. Check the result:

```bash
codesign -d -r- src-tauri/target/release/bundle/macos/Kotha.app
```

It must say `identifier "rmn.kotha" and certificate …`. If it says `cdhash`, the build was not signed with the certificate. Keep `"signingIdentity": "-"` in `tauri.conf.json`, so others can build without a certificate.

## The update key

Kotha only installs an update that was signed with its own key. The public half is `plugins.updater.pubkey` in `tauri.conf.json`. The secret half and its password are never in this repository.

```bash
bun run tauri signer generate -w ~/.tauri/kotha.key
```

**Keep a backup of the secret key and its password.** Without them, nobody who has Kotha can update from inside the app any more, and everyone has to download a new copy by hand. Losing the Mac certificate is less bad: people have to allow the permissions once more.

Never use Handy's key or address: they would install Handy over Kotha.

## Release a new version

These GitHub secrets are needed once:

| Secret                               | What it is                                                  |
| ------------------------------------ | ----------------------------------------------------------- |
| `APPLE_CERTIFICATE`                  | The certificate with its key, exported as `.p12`, as base64 |
| `APPLE_CERTIFICATE_PASSWORD`         | The password of that `.p12`                                 |
| `KEYCHAIN_PASSWORD`                  | Any random password; it is only used during the build       |
| `TAURI_SIGNING_PRIVATE_KEY`          | The content of `~/.tauri/kotha.key`                         |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password of that key                                    |

1. Set the same version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, and add `src/content/release-notes/<version>.md`.
2. Push, then start **Release Kotha** under GitHub → Actions. It builds for Apple Silicon Macs and Windows x64 into a draft release.
3. The last job, `latest-json`, checks every file against the public key and writes `latest.json`. If it fails, do not publish.
4. Try the installers from the draft, then press **Publish release**. From that moment, installed copies find the new version.
5. Check that the links work. Every line must say `200`:

   ```bash
   curl -sL https://github.com/RmnFs/kotha/releases/latest/download/latest.json | jq -r '.platforms[].url' | xargs -n1 curl -sIL -o /dev/null -w '%{http_code} %{url}\n'
   ```

Do not mark a release as a pre-release: Kotha would not find it.

**Other computers.** `build.yml` can also build these, but each needs something first, then a line in `release.yml` and in `scripts/ci/make_latest_json.py`:

- **Intel Mac:** it brings its own ONNX Runtime library, which macOS will probably refuse to load without an Apple certificate, unless the entitlement `com.apple.security.cs.disable-library-validation` is added. Not tried yet. The library also comes from Handy's server without a check.
- **Linux:** updating an AppImage, `.deb` or `.rpm` from inside Kotha has not been tried.
- **Windows on ARM:** nobody has tried Kotha on one.

**Counting copies.** Each copy downloads `latest.json` at most once a day by itself, so the extra downloads in one day are close to the number of copies in use. Pressing the button counts too, and the count starts again with every release:

```bash
gh api repos/RmnFs/kotha/releases/latest --jq '.assets[] | "\(.download_count) \(.name)"'
```

## Try an update on your own Mac

Use a test copy with its own data and a throwaway key. Build the new version first, then the old one that looks for it on this Mac:

```bash
bun run tauri signer generate --ci -p test -w /tmp/test-update.key
```

```bash
TAURI_SIGNING_PRIVATE_KEY=/tmp/test-update.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=test APPLE_SIGNING_IDENTITY="Kotha Signing" \
  bun run tauri build --bundles app --config src-tauri/tauri.release.conf.json \
  --config "{\"version\":\"9.9.9\",\"identifier\":\"rmn.kotha.test\",\"plugins\":{\"updater\":{\"pubkey\":\"$(cat /tmp/test-update.key.pub)\"}}}"
```

Copy `Kotha.app.tar.gz` and its `.sig` from `src-tauri/target/release/bundle/macos/` to an empty folder. Add a `latest.json` there, with the text of the `.sig` file as the signature:

```json
{
  "version": "9.9.9",
  "platforms": {
    "darwin-aarch64": {
      "signature": "…",
      "url": "http://localhost:8000/Kotha.app.tar.gz"
    }
  }
}
```

Run `python3 -m http.server 8000` in that folder. Then build the old version and open it from any folder except the build folder:

```bash
APPLE_SIGNING_IDENTITY="Kotha Signing" bun run tauri build --bundles app \
  --config "{\"identifier\":\"rmn.kotha.test\",\"plugins\":{\"updater\":{\"pubkey\":\"$(cat /tmp/test-update.key.pub)\",\"endpoints\":[\"http://localhost:8000/latest.json\"],\"dangerousInsecureTransportProtocol\":true}}}"
```
