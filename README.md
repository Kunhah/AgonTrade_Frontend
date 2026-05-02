## EpochalQuant frontend

### Mobile build

The frontend crate already supports a mobile feature flag and Android target builds. Run the check from the `EpochalQuant_Frontend` workspace root so Cargo picks up the Android toolchain config in `.cargo/config.toml`:

```bash
cd EpochalQuant_Frontend
cargo check -p epochalquant_frontend --target aarch64-linux-android --no-default-features --features mobile
```

Requirements:

- Install the Rust Android target:

```bash
rustup target add aarch64-linux-android
```

- Install the Android NDK and expose one of:
  - `ANDROID_NDK_HOME`
  - `ANDROID_NDK_ROOT`
  - `ANDROID_HOME` or `ANDROID_SDK_ROOT` with an `ndk/` directory

Repo wiring:

- `.cargo/config.toml` points Android builds at wrapper scripts in `scripts/`
- `scripts/android-aarch64-clang.sh` resolves the Android clang tool automatically
- `scripts/android-aarch64-clang++.sh` resolves the Android clang++ tool automatically
- `scripts/android-llvm-ar.sh` resolves `llvm-ar` automatically

Optional:

- Set `ANDROID_API_LEVEL` if you need something other than the default API level `24`
