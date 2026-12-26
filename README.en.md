# IconPet

**Not for commercial use. You may not sell the app, the code or the pet art, or put them in any product or service you charge for.**

Allowed: personal use · installing and using it on your company's own PCs · sharing it free of charge and for non-commercial purposes. See [License](#license) for details.

[한국어](README.md)

A free desktop pet. It runs and climbs over your desktop icons, and when you click it or call its name it opens the programs, folders and sites you attached to it. If you like, connect an AI you already subscribe to (Claude Code, ChatGPT/Codex, Gemini, OpenCode) and chat with your pet or give it work.

The source code is public.

![A pet and its chat window on the desktop](packaging/store/listing/screenshots/01-chat.jpg)

## Download

Get the Windows, macOS and Android builds at https://iconpet.co.kr.

- **Windows** 10 (1809 or later) or 11, 64-bit. If a security warning appears the first time, choose **More info** → **Run anyway**.
- **macOS** 11 or later, Apple silicon. Move the app to your Applications folder before opening it. If you open it straight from Downloads, starting at login and automatic updates do not work. If it is blocked the first time, see [Mac help](https://iconpet.co.kr/help#mac).
- **Android** 13 or later.

To remove it, use **Uninstall** in Settings › Apps on Windows, or **Remove IconPet** in IconPet's settings on a Mac. You can choose whether to delete your pets too. The [guide](https://iconpet.co.kr/guide/files-and-updates) shows where your files are kept.

> AI pets work without asking you to confirm each step. They run Claude Code, Codex and the others with all permissions allowed, so the AI can read and change files and run commands on your computer. Pets without an AI attached do not use AI.

The app is available in Korean and English. Source comments and documents are mostly in Korean.

## Make your own pet

### In the app

In the character section of a new pet, choose **Make from photo** to open the pet maker window.

1. **Character** — Start from one photo, a description or a sketch. Your own AI draws the front, side and back views (ChatGPT, Gemini, or Higgsfield connected to your Claude).
2. **Motions** — Motion videos are made with Higgsfield connected to your Claude. Without a video AI, import images you already have (sprite sheets, animated PNG, GIF or WebP) or use a 3D character (glb).
3. **Finish** — **Add to IconPet** puts it on your desktop right away. **Download pet pack** saves it as a single zip.

### By hand

Put images and a `pet.json` in a zip following the [pet pack format](펫묶음_규격.md) (in Korean), then use **Add pack** in the character section of a new pet. The only required motion is `idle`.

## Share your pet

1. Prepare the pet pack (zip).
2. Upload it at https://iconpet.co.kr/upload. The format and images are checked, and if it passes it is published in the [pet gallery](https://iconpet.co.kr/gallery) right away. If the AI check is unsure, the operator reviews it first.
3. You can take it down at any time with the password you set when uploading.

Please upload only pets you made or have the right to share.

## Build from source

### macOS

Requires Rust, Node.js, CMake and the Xcode command line tools.

```bash
scripts/build-mac.sh            # dist/mypet.app, dist/iconpet-mac-arm64.dmg and .zip
```

### Windows (cross-compiled on macOS)

Also requires rustup and `brew install zstd llvm`.

```bash
scripts/build-win.sh            # dist/iconpet-win-x64.exe
```

The script downloads the Windows link libraries (MSYS2) at pinned versions and checks their sha256.

### Windows (on Windows)

Requires Rust (MSVC), Visual Studio 2022 Build Tools (Desktop development with C++) and CMake on your PATH.

```powershell
$env:CL = "/utf-8"              # lets the C++ parts build on non-English Windows
cargo build --release --locked  # target\release\mypet.exe
```

This is for trying it out. The file has no app icon.

### Android

Requires JDK 17, Android SDK 35 and Gradle 8.14.

```bash
gradle -p android :app:assembleSideRelease
```

### Tests

```bash
cargo test
```

Builds you make yourself do not update themselves. `--official` is only for a publisher who releases updates signed with their own key (`src/sign.rs`, `tools/sign`).

## Layout

| Path | What |
|---|---|
| `src/` | App (Rust, tao + wry) |
| `ui/` | Pet view and app window |
| `site/` | Pet maker window |
| `android/` | Android app (Kotlin) |
| `tools/bake/` | Tool that bakes a 3D character into a pet pack |
| `tools/sign/` | Tool that signs and checks releases |
| `assets/` | Characters and icons |

`mypet` in the executable and bundle names is the app's internal name.

## License

- **Code**: [Sustainable Use License 1.0](LICENSE). You may not sell the app or a modified version, or put it in a paid product or service. Individuals and companies may use and modify it for their own internal purposes. You may share it only free of charge and for non-commercial purposes. If you share a modified version, say that you changed it and use a different name and app icon ([NOTICE.md](NOTICE.md)).
- **Character art and animation**: [CC BY-NC 4.0](LICENSE-CHARACTERS.md). It may not be used commercially, such as selling it or using it in products or advertising. Otherwise you may use, modify and share it with credit. Using it inside the app is also allowed for a company's own internal work.
- **Third-party software**: [assets/THIRD-PARTY-NOTICES.txt](assets/THIRD-PARTY-NOTICES.txt)

If this summary and the full license texts differ, the full texts apply.

IconPet is an independent app. It is not affiliated with, endorsed by, or sponsored by Anthropic, OpenAI or Google.
