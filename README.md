# blackmagic-raw-decode

This repository contains a Rust workspace that decodes Blackmagic RAW (`.braw`) using the **Blackmagic RAW SDK 5.1**.

## Status

This project is currently focused on macOS (because the SDK setup workflow in this repo targets the macOS SDK installer), but it is intended to become cross-platform over time.

## macOS prerequisites

- macOS (arm64 or x86_64)
- Xcode Command Line Tools
- Rust toolchain

## SDK setup (required)

1. Download the **Blackmagic RAW 5.1** disk image for macOS from Blackmagic Design.
2. Place the DMG at the **root of this repository** and name it:

```
Blackmagic_RAW_5.1.dmg
```

3. Run the unpack script:

```bash
bash scripts/unpack_blackmagic_raw_sdk_macos.sh
```

This installs only the SDK pieces needed by this repo into:

```
sdk/blackmagic_raw_5_1/macos/Include/
  BlackmagicRawAPI.h
  BlackmagicRawAPIDispatch.cpp

sdk/blackmagic_raw_5_1/macos/Libraries/
  BlackmagicRawAPI.framework/
```

## Build

```bash
cargo build
```

## Run

Show clip info:

```bash
cargo run -p braw-decode -- --info /path/to/file.braw
```

Print FFmpeg input args for piping raw frames:

```bash
cargo run -p braw-decode -- --ff-format /path/to/file.braw
```

Decode frames to stdout (pipe to FFmpeg yourself):

```bash
cargo run -p braw-decode -- /path/to/file.braw | ffmpeg $(cargo run -p braw-decode -- --ff-format /path/to/file.braw) -y out.mov

cargo install --path crates/braw-decode

FILE="/path/to/file.braw"

braw-decode -c bgra -s 1 "$FILE" \
| ffmpeg -y \
  $(braw-decode --ff-format -c bgra -s 1 "$FILE") \
  -i <(braw-decode --audio-wav "$FILE") \
  $(braw-decode --ff-quicktime "$FILE") \
  -c:a aac -b:a 160k \
  out.mov

# Enable Metal pipeline (macOS only):
# cargo install --path crates/braw-decode -F braw-decode/metal
# braw-decode --pipeline metal -c bgra -s 1 "$FILE" | ...
```

## Notes

- The SDK is not redistributed here. You must download it yourself.
- This repo currently includes macOS-specific SDK unpacking.
