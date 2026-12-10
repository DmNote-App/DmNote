# Windows 릴리스 절차

`.github/workflows/release-windows.yml`은 Windows x64 EXE를 한 번 빌드해 SignPath로 서명하고, 같은 서명 EXE를 자동 업데이트 자산과 포터블 ZIP에 함께 배치한다. 서명 범위와 역할은 [Code signing policy](../CODE_SIGNING_POLICY.md)에 공개한다.

워크플로는 세 가지로 실행된다.

- main이나 `release/X.Y.x`의 `npm version` 커밋: `release-signing` 정책으로 서명 요청 → 승인 → 검증 → draft 릴리즈 업로드
- `workflow_dispatch(release=true)`: 실행한 브랜치의 HEAD가 현재 버전 커밋일 때만 같은 운영 절차로 수동 실행. 버전 커밋 뒤에 다른 커밋이 있으면 실패한다
- `workflow_dispatch(release=false)`: `test-signing` 정책으로 서명하고 Actions artifact로만 업로드

SignPath 출처 정보는 workflow run의 커밋을 기준으로 기록된다. 그래서 운영 서명은 run 커밋과 빌드 커밋이 같을 때만 진행한다.

## 1. 배포 자산 계약

| 자산                      | 용도                                           |
| ------------------------- | ---------------------------------------------- |
| `DM.NOTE.exe`             | 앱 내 Windows 자동 업데이트가 다운로드하는 EXE |
| `DM.NOTE.v.<version>.zip` | 신규 설치용 포터블 패키지                      |

ZIP 내부의 `dm-note.exe`는 `DM.NOTE.exe`와 파일명만 다르고 바이트는 동일하다. 워크플로가 두 파일의 SHA-256 일치를 검사한다. 서명 후 ZIP을 만들기 때문에 서명 요청은 실행마다 한 번만 생긴다.

`distribution/windows/assets/`의 전체 내용은 ZIP의 `assets/`로 재귀 복사된다. 현재 구성은 다음과 같다.

- `assets/neonsign.css`
- `assets/rainbow.css`
- `assets/plugin/key-interval.js`
- `assets/plugin/kps.js`
- `assets/plugin/v-archive.js`
- `THIRD_PARTY_NOTICES.txt`

자산을 추가하거나 제거할 때는 이 폴더만 수정하면 ZIP 구성이 자동으로 따라간다. `THIRD_PARTY_NOTICES.txt`는 현재 바이너리 의존성과 맞아야 하므로 저장소 최신본을 별도로 포함한다. ZIP 안의 텍스트 자산은 서명 대상이 아니다.

2.1.0까지의 Windows 자산은 운영 인증서 발급 전에 배포되어 미서명이다. 이미 publish된 자산은 교체하지 않는다.

## 2. 버전 릴리즈

```bash
npm version patch
git push origin main
```

`package.json` 버전 변경과 커밋 제목 `X.Y.Z`가 일치하는 main push는 macOS와 Windows workflow를 함께 시작한다. 원격 태그와 draft 릴리즈는 Actions가 자동 생성한다. Windows 쪽은 다음 순서로 진행된다.

1. 배포 SHA 검증과 태그 생성 후 EXE를 빌드하고 SignPath에 `release-signing` 요청을 제출한다. 승인을 기다리는 동안 요청 URL은 `SignPath 서명` 스텝 로그나 SignPath의 Signing Requests 목록에서 찾는다. 대기가 끝나면 run summary의 "Windows 서명 요청"에도 남는다.
2. 승인자가 SignPath에서 요청을 승인한다. 승인 전에 요청의 버전, 커밋 SHA, GitHub Actions run이 방금 push한 버전 커밋과 같은지 대조한다. 워크플로는 **60분**까지 기다리고, 상태 조회 간격 때문에 실제 실패 시점은 조금 늦을 수 있다.
3. 서명 EXE를 검증한다. signtool `/pa /tw` 종료 코드 0(신뢰 체인과 타임스탬프), Authenticode 상태 `Valid`, 서명자 조직 `SignPath Foundation`, ProductName·버전 메타데이터를 모두 통과해야 한다.
4. 같은 서명 EXE로 단독 EXE와 ZIP을 만들고 draft 릴리즈에 업로드한 뒤, draft 자산의 digest가 이번 시도의 파일과 같은지 확인한다.

서명이나 검증이 실패하면 Windows 자산은 업로드되지 않는다. 미서명 EXE나 테스트 인증서로 서명한 EXE를 릴리즈에 올리지 않는다.

## 3. 게시 전 확인

macOS workflow는 Windows 승인을 기다리지 않고 draft를 먼저 만들 수 있다. 릴리즈 본문은 처음 만든 쪽이 예상 자산 목록으로 기록하므로, 본문에 Windows 파일이 보여도 실제로 올라왔다는 뜻은 아니다. **Publish** 전에 다음을 확인한다.

1. 같은 버전 커밋의 Release macOS와 Release Windows run이 모두 성공했고, 같은 태그로 진행 중인 run이 없음
2. 마지막으로 성공한 Windows 시도의 summary에서 Policy가 `release-signing`이고, 그 서명 요청이 SignPath에서 `Completed`
3. draft 자산 세 개(`DM.NOTE.exe`, `DM.NOTE.v.X.Y.Z.zip`, `DM.NOTE_X.Y.Z_universal.dmg`)가 모두 있음
4. draft의 `DM.NOTE.exe`와 ZIP digest가 그 summary에 기록된 두 `sha256:` 값과 각각 같음

```bash
gh release view X.Y.Z --json assets --jq '.assets[] | "\(.name) \(.digest)"'
```

5. 본문 다운로드 안내에 Code signing policy 링크가 있음

## 4. 승인을 놓쳤거나 서명이 실패했을 때

대기 시간이 지나 워크플로가 실패해도 SignPath 요청은 취소되지 않는다.

1. run summary(없으면 `SignPath 서명` 스텝 로그)의 Signing Request URL에서 상태를 확인한다. 아직 승인 대기라면 SignPath에서 그 요청을 거부한다. 이미 `Completed`라면 run 로그에서 다운로드, 검증, 업로드 중 어디서 실패했는지 확인한다.
2. 원래 버전 커밋 run에서 실패한 job을 **Re-run**한다. 재실행은 새 서명 요청을 만들므로 다시 승인한다. 시도마다 run summary에 run attempt와 요청 URL이 따로 남는다.
3. GitHub 재실행은 원래 run 생성 후 30일 안에만 가능하다. SignPath 파이프라인 정책을 쓰면 재실행은 3회까지만 평가되고 `disallow_reruns`를 켜면 거절되는데, 현재 저장소에는 파이프라인 정책 파일(`.signpath/policies`)이 없다. 재실행할 수 없으면 버전 커밋을 만든 브랜치(main 또는 `release/X.Y.x`)의 HEAD가 아직 그 커밋일 때 그 브랜치에서 `workflow_dispatch(release=true)`를 쓰고, 그렇지 않으면 새 패치 버전으로 릴리즈한다.
4. 운영 서명 전환 전에 만들어진 run(2.1.0 이하)은 재실행하지 않는다. 옛 미서명 워크플로가 그대로 실행된다.

이미 publish된 릴리즈는 자동으로 덮어쓰지 않는다. 다만 업로드 직전 확인과 업로드 사이에 publish하면 공개 자산이 바뀔 수 있으므로, 같은 태그의 run이 진행 중일 때는 publish하지 않는다. 이 경우 워크플로는 업로드 뒤 draft 상태를 다시 확인해 실패로 알린다.

## 5. SignPath 설정

### Artifact Configuration

GitHub Actions의 `upload-artifact`가 전송 파일을 ZIP으로 감싸므로 최상위 요소는 `<zip-file>`이어야 한다. 저장소의 `.signpath/artifact-configurations/windows-exe.xml` 내용이 SignPath 설정(slug `windows-exe`)과 같아야 한다. 이 구성은 `DM.NOTE.exe` 하나만 서명하며 Product Name, Company Name, 버전을 제한한다.

Open Source Code Signing 구독은 Authenticode 설명에 자동 워터마크를 적용하므로 `<authenticode-sign>`에 `description`이나 `description-url` 속성을 지정하지 않는다.

### 서명 정책

| 정책              | 인증서                               | 승인                 | 용도               |
| ----------------- | ------------------------------------ | -------------------- | ------------------ |
| `release-signing` | SignPath Foundation 운영 인증서(HSM) | 승인자 1명 수동 승인 | 버전 릴리즈        |
| `test-signing`    | 자체 서명 테스트 인증서              | 없음                 | 워크플로 변경 검증 |

`release-signing`은 신뢰 빌드 시스템 `GitHub.com`과 저장소 `DmNote-App/DmNote` 출처 검증을 요구한다. CI 사용자는 두 정책의 Submitter다. 워크플로는 preflight가 고른 정책 slug만 사용한다. 허용 브랜치를 좁힐 때는 `main`과 `release/*`를 모두 남긴다.

### GitHub 설정

저장소의 **Settings -> Secrets and variables -> Actions**에 다음 값이 있어야 한다. 하나라도 없으면 preflight가 빌드 전에 실패한다.

| 종류     | 이름                                   | 값                                        |
| -------- | -------------------------------------- | ----------------------------------------- |
| Secret   | `SIGNPATH_API_TOKEN`                   | SignPath CI 사용자 API Token              |
| Variable | `SIGNPATH_ORGANIZATION_ID`             | SignPath Organization UUID                |
| Variable | `SIGNPATH_PROJECT_SLUG`                | DM NOTE 프로젝트 slug                     |
| Variable | `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG` | 위에서 등록한 Artifact Configuration slug |

## 6. 테스트 서명 실행

워크플로나 Artifact Configuration을 바꾼 뒤에는 기본 브랜치에서 Actions -> **Release Windows** -> **Run workflow**를 `release=false`로 실행한다.

- 테스트 서명 결과는 자체 서명 루트 미신뢰 오류 하나만 허용한다
- 같은 실행에서 운영 판정이 테스트 서명 EXE와 미서명 EXE를 모두 거절하는지 확인한다
- 산출물 `dmnote-windows-test-signed-<version>-<attempt>`는 로컬 검증에만 쓰고 배포하지 않는다. 테스트 인증서는 공개 신뢰 체인에 포함되지 않는다

## 7. 이전 버전 기준 패치 (릴리스 브랜치)

main에 다음 버전 기능이 쌓인 상태에서 이전 버전에 수정만 더해 내려면 `release/X.Y.x` 브랜치를 쓴다. 두 릴리스 워크플로는 기본 브랜치와 `release/X.Y.x`에서만 실행되고, 릴리스 브랜치에서는 X.Y.\* 버전만 받는다(`release/2.1.x`에서 2.2.0은 실패).

```bash
git switch -c release/2.1.x 2.1.0
git cherry-pick <가져올 커밋>
git push origin release/2.1.x
npm version patch
git push origin release/2.1.x
```

- 릴리스 워크플로 파일과 서명 설정도 릴리스 브랜치의 것이 실행된다. 운영 서명 이전 태그에서 갈라졌다면 서명 커밋과 macOS 릴리스 수정을 먼저 가져온다
- 테스트 서명과 macOS 드라이런은 Run workflow에서 해당 릴리스 브랜치를 골라 실행한다. 버전 커밋은 드라이런이 끝난 뒤 따로 푸시한다(브랜치 첫 푸시에 버전 커밋을 섞으면 릴리스가 생략된다)
- SignPath 승인 전에 버전 커밋의 부모가 드라이런한 커밋인지, 버전 커밋이 버전 파일만 바꿨는지 확인한다
- 체인지로그 섹션은 릴리스 브랜치와 main 양쪽에 넣는다. 릴리스 본문은 main의 `CHANGELOG.md`를 링크하고, 기여자와 영문 링크는 릴리스 브랜치의 체인지로그에서 읽는다
- 릴리스 뒤 main의 다음 버전은 minor로 올린다(`npm version minor`). main에서 같은 번호를 만들면 태그 검사에서 실패한다
- publish 직후 main의 README 세 개(한·영·중) 다운로드 링크를 새 버전으로 맞춘다
