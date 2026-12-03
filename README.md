# MacPack

SSH 키, `.zshrc`, `.vimrc`, git·VS Code·Claude Code 등의 설정 파일을 골라 한 파일로 백업하고, 복원하는 앱

## 스택

- Rust
- gpui

## 기능
- **백업**: 이 Mac에 실제로 있는 항목만 체크리스트로 표시 → 선택 → `macpack-<시각>.tar.zst.age` 로 저장 (기본 위치 `~/Documents/MacPack`, 권한 0600).
- **앱 암호**: 앱을 열 때 입력하는 암호 하나로 백업 파일(age)과 시리얼 키를 잠급니다. **암호를 잊으면 복구할 수 없습니다**
- **시리얼 키 보관함**: 앱 이름과 시리얼 키를 암호화해 한곳에 보관, 백업에도 포함
- **복원**: 백업 파일 열기 → 항목(SSH 키·폰트는 파일별) 선택 → 기존 파일은 `<이름>.macpack-bak-<시각>` 으로 보관한 뒤 복원. 파일 권한 보존.
- 사용자 지정 파일·폴더 추가, Homebrew 목록(Brewfile) 백업·재설치
- 10개 언어, 라이트/다크 테마.

## 빌드
필요: macOS, Xcode, Rust, Metal Toolchain (`xcodebuild -downloadComponent MetalToolchain`).

```bash
make app                 # target/release/MacPack.app 생성 (릴리스 빌드 + 서명)
cp -R target/release/MacPack.app /Applications/
```

```bash
cargo run -p macpack     # 개발 실행 (make run 과 같음)
cargo test               # core 테스트 (Linux 에서도 동작)
```

`make app` 은 키체인에 Developer ID 인증서가 있으면 그걸로, 없으면 ad-hoc 으로 서명합니다 (공증은 안 함). 공증 없는 앱은 다른 Mac 에서 Gatekeeper 가 막으니 배포에는 `make dist` 를 쓰세요.

## 구조
- `crates/core`: 백업 항목 카탈로그, 백업(tar → zstd → age), 복원(충돌 정책, 경로 검증), 다국어 문자열.
- `crates/app`: gpui UI, 앱 아이콘(`assets/icon.svg`), 번들·배포 스크립트(`bundle.sh`, `dist.sh`), 오픈소스 목록 생성(`gen-licenses.py`).

## 라이선스

[MIT](LICENSE)
