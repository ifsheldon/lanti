# 시작하기

Lanti는 논문을 모으고, 읽고, 인용하는 일을 돕습니다. 이 페이지에서는 Lanti를 설치하고, 첫 논문을 추가하고, 문장에 하이라이트를 표시하고, 내 글에서 그 논문을 인용하는 과정을 차례로 안내합니다.

## 설치 {#install}

[다운로드 페이지](/ko/download/)에서 받으세요.

- **macOS:** `.dmg`를 열고 Lanti를 응용 프로그램 폴더로 드래그하세요. Apple Silicon이 탑재된 Mac과 macOS 13 이상이 필요합니다.
- **Windows:** 설치 프로그램을 실행하세요. 아직 서명이 없어 Windows에서 경고가 표시됩니다. “추가 정보”를 클릭한 다음 “실행”을 클릭하세요. 설치하고 나면 파일 탐색기에서 PDF의 첫 페이지와 미리 보기를 볼 수 있습니다.
- **Linux:** 아래 명령을 실행하세요. 패키지를 다운로드해 `sudo apt install ./파일.deb` 또는 `sudo dnf install ./파일.rpm`으로 설치해도 됩니다. Ubuntu 22.04, Debian 12, Fedora 35 이상이 필요합니다.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

macOS와 Windows에서, 그리고 Linux에서 이 명령으로 설치했다면 Lanti가 자동으로 업데이트됩니다. Linux 패키지로 설치했다면 새 버전이 나왔을 때 알려 주며, 다운로드는 직접 해야 합니다.

Windows에서는 PowerShell에서 다음 명령을 실행해 설치할 수도 있습니다.

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

먼저 둘러보고 싶다면 설치 없이 [브라우저에서 체험](/try/)할 수 있습니다. 체험판에는 짧은 소설과 논문이 한 편씩 들어 있고, 내 논문은 추가할 수 없습니다. 브라우저가 WebGPU를 지원해야 합니다.

## 명령줄만 설치하기 {#cli-only}

앱에는 `lanti` 명령이 함께 들어 있습니다. 서버처럼 앱이 필요 없는 곳에서는 명령만 따로 설치할 수 있습니다.

macOS와 Linux에서는 터미널에서 실행하세요.

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Windows에서는 PowerShell에서 실행하세요.

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

관리자 권한은 필요 없습니다. Mac은 Apple Silicon이 탑재된 기종이어야 하고, Linux는 어떤 배포판이든 됩니다. 나중에 업데이트하려면 `lanti update`를 실행하세요.

macOS와 Linux에서는 명령이 `~/.local/bin`에 설치됩니다. 터미널에서 `lanti`를 찾지 못하면 이 폴더를 `PATH`에 추가하세요.

## 직접 빌드하기 {#build}

[rustup](https://rustup.rs)으로 Rust를 설치하세요. Linux에서는 `libxkbcommon-dev`도 필요합니다. 그런 다음 실행하세요.

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

마지막 줄이 앱을 엽니다. 명령은 같은 폴더에 있는 `lanti`입니다.

## 처음 열 때 {#first-launch}

Lanti가 몇 가지를 묻습니다. Return 키만 계속 눌러 넘어가도 되고, 모두 나중에 설정에서 바꿀 수 있습니다.

1. **이름.** 직접 추가한 주석에 기록되어 에이전트가 추가한 주석과 구별됩니다. 비워 두어도 됩니다.
2. **모양.** 언어, 라이트 또는 다크, 색상을 고릅니다.
3. **라이브러리 위치.** 다른 곳을 고르지 않으면 문서 폴더 안의 `Lanti` 폴더입니다. 선택한 폴더에 이미 라이브러리가 있으면 그것을 사용합니다. PDF를 자동으로 인식할지도 묻습니다. 인식할 때는 [앞쪽 몇 페이지가 Zotero의 서비스로 전송됩니다](/ko/docs/privacy/).
4. **Zotero 라이브러리.** 이 컴퓨터에 있으면 바로 [Lanti로 복사](/ko/docs/zotero/)할 수 있습니다. 건너뛰고 나중에 파일 메뉴에서 해도 됩니다.
5. **시스템 연결.** PDF와 `.bib`, `.ris` 파일을 Lanti로 열지, `lanti` 명령과 에이전트용 안내를 설치할지, macOS에서는 백그라운드에 상주할지도 정합니다.

## 첫 논문 추가하기 {#first-paper}

다음 중 아무 방법이나 쓰면 됩니다.

- PDF를 창으로 끌어다 놓습니다.
- DOI, arXiv ID 또는 논문 주소를 복사해 라이브러리에 붙여넣습니다.
- 도구 막대에서 “추가…”를 클릭하고 직접 입력합니다.

제목, 저자, 연도 등은 자동으로 조회됩니다. arXiv에서 추가한 논문은 PDF도 함께 받습니다.

당장 추가할 논문이 없다면 빈 라이브러리에 있는 “예시 논문으로 시작해 보기”를 클릭하세요.

![라이브러리: 왼쪽에 컬렉션과 태그, 가운데에 논문 목록, 오른쪽에 선택한 논문의 세부 정보](/pics/en-lib-light.webp)

## 읽고 하이라이트하기 {#read}

논문을 두 번 클릭하면 열립니다. 문장을 선택하고 도구 막대에서 “하이라이트”를 클릭하세요. 바로 저장되며 PDF 자체는 바뀌지 않습니다.

논문을 다시 열면 지난번에 읽던 곳이 나옵니다. 읽고 있는 논문은 [읽기 책장](/ko/docs/read/#shelf)에 모여 있습니다.

## 인용하기 {#cite}

라이브러리로 돌아와 논문을 선택하고, 오른쪽 세부 정보에서 “BibTeX 복사”나 “인용 키 복사”를 클릭한 다음 쓰고 있는 글에 붙여넣으세요. Word에서 쓰고 있다면 논문을 오른쪽 클릭하고 “다음으로 복사 › 참고문헌”을 선택하세요. 붙여넣으면 서식까지 갖춘 참고문헌이 들어갑니다. 프로젝트 전체를 한 번에 내보내려면 “파일 › BibTeX 내보내기…”를 선택하세요. 자세한 내용은 [인용하기](/ko/docs/cite/)와 [인용 스타일](/ko/docs/styles/)에 있습니다.

## 다음에 읽을 내용 {#next}

- Zotero를 쓰고 있었다면: [Zotero에서 옮겨 오기](/ko/docs/zotero/)
- 클릭 한 번으로 논문을 저장하려면: [브라우저에서 저장하기](/ko/docs/browser/)
- Codex나 Claude의 도움을 받으려면: [에이전트와 함께 쓰기](/ko/docs/agents/)
- 여러 컴퓨터에서 쓰려면: [동기화와 백업](/ko/docs/sync/)
