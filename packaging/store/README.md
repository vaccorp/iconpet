# 아이콘펫 마이크로소프트 스토어 길 (MSIX)

사이트 판(`scripts/build-win.sh`)과 별개의 배포 길이다. 사이트 판은 그대로.

## 파트너 센터 값 세 개 → `identity.json`
파트너 센터 › 제품 관리 › 제품 ID 에서 복사해 넣는다. 지금은 `PLACEHOLDER` 자리값(시험용 — 제출 못 함).

| 이름 | 파트너 센터에서 | identity.json 칸 | 매니페스트 |
|---|---|---|---|
| 패키지/ID/이름 | Package/Identity/Name | `identityName` | `<Identity Name>` |
| 패키지/ID/게시자 | Package/Identity/Publisher(`CN=…`) | `publisher` | `<Identity Publisher>` |
| 패키지/속성/게시자 표시 이름 | Package/Properties/PublisherDisplayName | `publisherDisplayName` | `<PublisherDisplayName>` |

## 묶기
1. 스토어 판 exe 를 만든다: `scripts/build-win.sh --store` → `dist/iconpet-win-x64-store.exe`
2. 새 폴더에 exe 를 `IconPet.exe` 로, `assets/*.png` 를 `Assets/` 로 넣는다.
3. `AppxManifest.xml.in` 의 자리값(`@IDENTITY_NAME@` · `@PUBLISHER@` · `@PUBLISHER_DISPLAY_NAME@` · `@VERSION@` — 네 자리, 마지막은 0)을 채워 `AppxManifest.xml` 로 넣는다.
4. 윈도우에서 Windows SDK 의 makeappx 로 묶는다: `makeappx pack /d <폴더> /p IconPet.msix`

서명은 스토어가 한다. 서명 없는 `.msix` 는 그대로는 깔리지 않으니, 깔아 보려면 자기 시험 인증서로 서명한다. 시험 인증서·pfx 는 저장소에 두지 않는다.

## 파일
- `AppxManifest.xml.in` — 데스크톱 브리지(runFullTrust) · 시작 프로그램 `IconPetStartup`(앱 설정의 "로그인할 때 켜기"가 켜고 끔)
- `assets/` — 앱 아이콘(`assets/app-icon/mac-1024.png`)에서 크기만 맞춘 것(`make-assets.swift`)
- `listing/` — ko·en 소개 글, 공통 칸·인증 메모(common.md), 나이 등급 답 초안(age-rating.md), 스크린샷
- 코드: 빌드 기능 `store`(`src/store.rs`) — 스스로 업데이트·스스로 깔기를 끔
