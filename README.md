# 아이콘펫

**상업용으로 쓸 수 없습니다. 앱, 코드, 펫 그림을 팔거나 돈 받는 상품과 서비스에 넣을 수 없습니다.**

되는 것: 개인이 쓰기 · 회사에서 자기 PC에 깔아 쓰기 · 돈을 받지 않고, 돈을 벌 목적 없이 나누기. 자세한 것은 [라이선스](#라이선스)에 있어요.

[English](README.en.md)

바탕화면에 사는 무료 데스크톱 펫이에요. 펫이 아이콘 위를 뛰어다니고, 누르거나 이름을 부르면 달아 둔 프로그램·폴더·사이트를 열어요. 원하면 내가 구독하는 AI(Claude Code, ChatGPT/Codex, Gemini, OpenCode)를 붙여 대화하고 일도 시켜요.

코드를 공개한 앱이에요.

![바탕화면의 펫과 대화창](packaging/store/listing/screenshots/01-chat.jpg)

## 받기

https://iconpet.co.kr 에서 윈도우 · 맥 · 안드로이드 판을 받아요.

- **윈도우** 10(1809 이상) · 11, 64비트. 처음 켤 때 보안 경고가 뜨면 [추가 정보] → [실행].
- **맥** 11 이상, 애플 칩. 받은 앱을 '응용 프로그램' 폴더로 옮긴 뒤 열어 주세요. 다운로드 폴더에서 바로 열면 로그인할 때 켜기와 스스로 업데이트가 안 돼요. 처음 열 때 막히면 [맥 설치 도움말](https://iconpet.co.kr/help#mac).
- **안드로이드** 13 이상.

지울 때는 윈도우는 설정 › 앱에서 [제거], 맥은 아이콘펫 설정의 [아이콘펫 지우기]를 눌러요. 펫까지 지울지, 앱만 지울지 그때 골라요. 자료가 있는 폴더는 [가이드](https://iconpet.co.kr/guide/files-and-updates)에 있어요.

> AI 펫은 사람에게 하나하나 묻지 않고 일해요. Claude Code·Codex 등을 "모두 허락" 상태로 실행하므로, 그 AI 가 이 컴퓨터의 파일을 읽고 고치고 명령을 실행할 수 있어요. AI 를 붙이지 않은 펫은 AI 를 쓰지 않아요.

## 내 펫 만들기

### 앱에서

새 펫의 캐릭터 칸에서 [사진으로 만들기]를 누르면 펫 만들기 창이 열려요.

1. **캐릭터** — 사진 한 장, 글, 스케치 중 하나로 시작해요. 내 AI 가 앞·옆·뒤 그림을 그려요(ChatGPT, Gemini, 또는 Claude 에 붙인 Higgsfield).
2. **모션** — 동작 영상은 내 Claude 에 붙인 Higgsfield 로 만들어요. 영상 AI 가 없으면 가진 그림(칸 그림, 움직이는 PNG·GIF·WebP)을 넣거나 3D 캐릭터(glb)를 써요.
3. **완성** — [아이콘펫에 넣기]를 누르면 바로 바탕화면에 나와요. [펫 묶음 내려받기]는 zip 하나로 받아요.

### 직접

[펫 묶음 규격](펫묶음_규격.md)대로 그림과 `pet.json` 을 zip 으로 묶고, 새 펫의 캐릭터 칸에서 [묶음 넣기]로 넣어요. 꼭 있어야 하는 동작은 쉬기(`idle`) 하나예요.

## 내 펫 올리기

1. 펫 묶음(zip)을 준비해요.
2. https://iconpet.co.kr/upload 에 올려요. 규격과 그림을 검사하고, 통과하면 바로 [펫 갤러리](https://iconpet.co.kr/gallery)에 공개돼요. AI 검사가 확신하지 못하면 운영자가 한 번 더 본 뒤 공개해요.
3. 올릴 때 정한 비번으로 언제든 내릴 수 있어요.

내가 만들었거나 올릴 권리가 있는 펫만 올려 주세요.

## 소스에서 만들기

### 맥

필요한 것: Rust, Node.js, CMake, Xcode 명령줄 도구

```bash
scripts/build-mac.sh            # dist/mypet.app · dist/iconpet-mac-arm64.dmg · .zip
```

### 윈도우 (맥에서 교차 빌드)

필요한 것: 위에 더해 rustup, `brew install zstd llvm`

```bash
scripts/build-win.sh            # dist/iconpet-win-x64.exe
```

윈도우용 링크 라이브러리(MSYS2)는 스크립트가 판과 sha256 을 확인해 받아요.

### 윈도우 (윈도우에서 바로)

필요한 것: Rust(MSVC), Visual Studio 2022 빌드 도구(C++ 데스크톱), PATH 에 있는 CMake

```powershell
$env:CL = "/utf-8"              # 한글 윈도우에서 C++ 부품을 UTF-8 로 읽게
cargo build --release --locked  # target\release\mypet.exe
```

직접 써 보기용이에요. 이렇게 만든 파일에는 앱 아이콘이 들어가지 않아요.

### 안드로이드

필요한 것: JDK 17, Android SDK 35, Gradle 8.14

```bash
gradle -p android :app:assembleSideRelease
```

### 시험

```bash
cargo test
```

직접 만든 판은 스스로 업데이트하지 않아요. `--official` 은 배포하는 쪽이 자기 서명 키로 새 판을 올릴 때만 써요(`src/sign.rs`, `tools/sign`).

## 폴더

| 자리 | 무엇 |
|---|---|
| `src/` | 앱(Rust, tao + wry) |
| `ui/` | 펫 화면 · 앱 창 |
| `site/` | 펫 만들기 창 |
| `android/` | 안드로이드 앱(Kotlin) |
| `tools/bake/` | 3D 캐릭터를 펫 묶음으로 굽는 도구 |
| `tools/sign/` | 새 판에 서명하고 확인하는 도구 |
| `assets/` | 캐릭터 · 아이콘 |

실행 파일과 번들 이름의 `mypet` 은 이 앱의 속 이름이에요.

## 라이선스

- **코드**: [Sustainable Use License 1.0](LICENSE) — 앱이나 고친 판을 팔거나, 돈 받는 상품과 서비스에 넣을 수 없어요. 자기 일에 쓰고 고치는 것은 개인도 회사도 돼요. 남에게 나눌 때는 무료로, 돈을 벌 목적이 아니어야 해요. 고친 판에는 고쳤다고 적고, 이름과 앱 아이콘은 다른 것을 써 주세요([NOTICE.md](NOTICE.md))
- **캐릭터 그림·움직임**: [CC BY-NC 4.0](LICENSE-CHARACTERS.md) — 팔거나 상품과 광고에 쓰는 것처럼 돈을 벌 목적으로는 쓸 수 없어요. 그 밖에는 출처를 적고 쓰고, 고치고, 나눌 수 있어요. 앱 안에서 펫을 띄워 쓰는 것은 회사의 자기 일이어도 돼요
- **함께 쓴 오픈소스**: [assets/THIRD-PARTY-NOTICES.txt](assets/THIRD-PARTY-NOTICES.txt)

이 글과 라이선스 전문이 다르면 전문을 따라요.

아이콘펫은 Anthropic, OpenAI, Google 과 제휴하거나 후원받지 않는 별도의 앱이에요.
