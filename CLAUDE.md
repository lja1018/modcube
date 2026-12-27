# 모드큐브 (ModCube)

D2R(디아블로 2 레저렉션) 스킨 여러 개를 합쳐 모드 하나로 만드는 데스크톱 앱. 사용자는 개발자 본인 1명.

## 구조

- `crates/skins` — Rust. 스킨 보관함: 추가, 순서, 켜기, 이름·설명, 일부 제외, 삭제. 화면 없이 시험한다
- `crates/build` — Rust. 켠 스킨으로 `<게임>/mods/<이름>` 에 모드를 만든다. 작업은 `mods/.modcube` 안에서 하고 다 되면 이름만 바꿔 넣는다. 다른 곳에서 만든 모드는 지우지 않는다. 직접 지정한 룬 드랍 소리와 글꼴도 여기서 보관하고 넣는다. 스킨 내용을 종류별로 나누고, 제외한 문구와 룬 소리는 스킨 파일 대신 쓸 파일을 만들어 뺀다
- `crates/game` — Rust. 설치된 게임: 폴더 찾기, 게임 파일(CASC) 읽기, 비교용 원본을 게임 버전마다 보관. 게임 폴더에는 아무것도 쓰지 않는다
- `crates/merge` — Rust. 여러 스킨이 고친 같은 파일을 게임 원본과 비교해 합친다. 내용만 받고 파일은 건드리지 않는다. 지금은 문자열(`local/lng/strings`, `strings-legacy`)과 화면 배치·`hd` 의 JSON(`global/ui/layouts`, `hd`)
- `crates/update` — Rust. 실행 중인 앱 파일을 새 버전으로 바꾼다. 받은 파일을 시험 실행해 보고, 실패하면 되돌린다. 검사·내려받기·서명 확인은 셸이 Tauri 업데이트 플러그인으로 한다
- `apps/desktop` — 화면(Vite + React)과 Tauri 셸(`src-tauri`). 셸은 화면과 Rust 크레이트를 이어 주기만 한다
  - 파일 처리는 `Backend` (`src/backend.ts`) 로 주입한다. 앱 = `tauri.ts`, 브라우저 개발 = 가짜 자료 `demo.ts`
- 파일 처리와 병합처럼 무거운 일은 Rust 로 만든다. 속도가 가장 중요하다
- 앱 버전은 루트 `package.json` 의 `version` 한 곳

## 지킬 것

- 게임 원본 파일과 남의 스킨 파일은 커밋하지 않는다. 시험은 직접 만든 작은 파일로 한다
- 설계 문서와 할 일은 저장소 밖 `modcube-local/` 에만 둔다. 커밋하거나 PR 본문에 붙이지 않는다
- 상세 설계는 그 항목을 개발할 때 하고, 확인받은 뒤 만든다. 다음 항목을 미리 설계하거나 만들지 않는다
- 화면 문구는 짧고 평범한 단어로 쓴다. 긴 설명과 "~하는 것" 같은 표현은 쓰지 않는다

## 브랜치·커밋

- 주요 브랜치는 `main`(배포용), `develop`(개발용) 두 개. GitHub: `lja1018/modcube`
- 작업 흐름:
  1. `develop` 에서 브랜치를 따서(`feat/…`, `fix/…`, `docs/…`, `chore/…`) 작업한다
  2. 작업이 끝나면 **PR 로** `develop` 에 머지한다
  3. `develop` 에 작업이 쌓이면(1개만 있어도 됨) `develop` → `main` 도 **PR 로** 머지한다
  4. 그 뒤에 버전만 올리는 커밋을 따로 만들어, 이것도 **PR 로** `main` 에 머지한다
  5. `main` 에 버전 태그(`v<버전>`)를 푸시해 릴리스한다 (태그는 이름을 적어 푸시, `--tags` 금지)
  6. `main` 을 `develop` 에 반영한다 (PR)
- 머지 방식: 작업 브랜치의 PR(버전 커밋 포함)은 **squash**, `develop` 과 `main` 사이의 PR 은 양쪽 방향 모두 **merge commit**
- `main`·`develop` 에 직접 커밋하지 않는다. 버전 커밋도 예외가 아니다
- 커밋은 작업 단위로 끊는다. 코드와 문서도 섞지 않는다
- 작업 브랜치에서는 루트 `package.json` 의 `version` 을 건드리지 않는다
- 릴리스: `v<버전>` 태그를 푸시하면 `release.yml` 이 빌드하고 서명해 `modcube.exe` 와 `latest.json` 을 올린다. 앱은 `latest.json` 을 보고 업데이트한다. 서명 비밀 키는 저장소 Secret `TAURI_SIGNING_PRIVATE_KEY`, 공개 키는 `tauri.conf.json`. 키를 바꾸면 이미 쓰는 앱은 업데이트하지 못한다
- PR 검사: `ci.yml` = 테스트·타입 검사·화면 빌드, `rust.yml` = Rust 가 바뀐 PR 만 Windows 에서 cargo test, `windows-build.yml` = PR 에 `windows-build` 이름표를 붙이면 시험용 실행 파일(artifact). 설치 없이 `modcube.exe` 하나로 쓴다. 두 Windows 작업은 `rust-cache.yml` 이 `develop` 과 `main` 머지 때 만들어 둔 라이브러리 캐시를 읽는다

## 명령

```
pnpm dev         # 화면만 브라우저로 (localhost:5183, 가짜 자료)
pnpm dev:tauri   # 데스크톱 창. MODCUBE_LIBRARY=<폴더> 로 시험용 보관함을 쓸 수 있다
pnpm build:tauri # 배포용 앱
pnpm test        # vitest
pnpm test:rust   # cargo test
pnpm typecheck
```
