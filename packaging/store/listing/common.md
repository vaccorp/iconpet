# 스토어 소개 — 두 말 공통 칸 (파트너 센터 › 스토어 등록정보)

글 칸은 `ko/`·`en/` 의 파일 하나가 칸 하나다. 문구는 사이트 iconpet.co.kr 의 말투·내용을 따랐다.
`{{게시자}}` 는 파트너 센터에 등록된 회사 이름(= identity.json 의 publisherDisplayName) 자리.

| 칸 | 값 |
|---|---|
| 제품 이름(예약) | 아이콘펫 / IconPet (두 말 모두 예약) |
| 게시자 표시 이름 | {{게시자}} |
| 개인정보 처리방침 주소 | https://iconpet.co.kr/privacy |
| 웹사이트 | https://iconpet.co.kr/ |
| 지원 주소(문의) | https://iconpet.co.kr/help#contact |
| 저작권·상표 정보 | © 2026 {{게시자}}. 코드는 Sustainable Use License 1.0, 캐릭터 그림과 움직임은 CC BY-NC 4.0 |
| 추가 라이선스 약관 | https://iconpet.co.kr/terms (사이트 이용약관) · 오픈소스 고지 https://iconpet.co.kr/license |
| 가격 | 무료 · 앱 안 결제 없음 · 광고 없음 |
| 카테고리 | 개인 설정(Personalization) — 안 되면 유틸리티 및 도구 |
| 지원 말 | ko-KR · en-US (앱 화면이 두 말) |
| 지원 기기 | 윈도우 10 1809(17763) 이상 · 윈도우 11, x64 |
| 로고 | `listing/logo/store-logo-1080.jpg`(1:1 1080×1080) · `store-logo-300.jpg` |
| 스크린샷 | `listing/screenshots/` 1920×1080 JPG (아래 표) |

## 인증 메모(Notes for certification — 두 말 같은 글, 영어)

```
IconPet is a desktop pet. It runs as a full-trust desktop app (runFullTrust) because the pet is a transparent, always-on-top window drawn over the user's desktop, and it opens programs, folders, files and websites that the user attaches to a pet.
The "AI pets" feature starts Claude Code or Codex that the USER has installed and signed in to separately. IconPet never reads or stores their credentials and sells no AI access. Without them the app still works (icon pets).
To test: launch the app, the pet appears at the bottom of the screen. Open the app window from the tray icon > "Open chat window" (or click the pet) to see settings; "Start at sign-in" uses the manifest startup task.
Updates come from the Microsoft Store (in-app updating is turned off in this build). No account or sign-in is needed.
Network use: the app downloads its optional local voice models from Hugging Face the first time the user turns voice on. No other servers are contacted by default.
```

## restricted capability(runFullTrust) 사유 칸

```
Desktop Bridge app. The pet window is a transparent always-on-top window over the desktop, positioned relative to desktop icons and other windows; it launches user-chosen programs/folders/files and the user's own Claude Code / Codex command line tools. These cannot be done from the app container.
```

## 스크린샷 (1920×1080, 실제 아이콘펫 — 스토어 판)

| 파일 | 보이는 것 |
|---|---|
| `screenshots/01-chat.jpg` | 바탕화면의 펫(루키)과 대화창 |
| `screenshots/02-settings.jpg` | 설정 — 업데이트 칸에 "스토어에서 업데이트돼요", 로그인할 때 켜기, 지우기는 윈도우 설정으로 |
| `screenshots/03-new-ai-pet.jpg` | 새 펫 › AI 펫(공식 펫 넷과 성격) |
| `screenshots/04-new-icon-pet.jpg` | 새 펫 › 아이콘 펫(누르면 열 프로그램·폴더·웹사이트) |

영어 목록용으로 화면을 영어로 바꾼 사본이 필요하면 앱 설정 › 언어를 English 로 두고 다시 찍는다.
