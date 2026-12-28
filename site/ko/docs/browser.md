# 브라우저에서 저장하기

Chrome, Edge, Safari, Firefox에서 논문 페이지를 열고 확장 프로그램을 클릭한 다음 저장할 곳을 확인하세요. 논문이 라이브러리에 들어가고 PDF도 뒤따라 저장됩니다.

## 확장 프로그램 설치하기 {#install}

- **Chrome:** [Chrome 웹 스토어](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip)에서 설치하세요.
- **Edge:** [Microsoft Edge 추가 기능](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok)에서 설치하세요.
- **Safari:** macOS용 Lanti에 들어 있습니다. Lanti를 한 번 연 다음 Safari 설정의 “확장 프로그램”에서 선택하세요. Safari 18.4 이상이 필요합니다.

Chrome과 Edge는 새 확장 프로그램을 도구 모음의 퍼즐 조각 아이콘 안에 넣어 둡니다. 거기에서 고정해 두면 버튼이 늘 보입니다.

**Firefox:** 아직 스토어에 올라와 있지 않습니다. 지금은 [소스 코드](https://github.com/ifsheldon/lanti/tree/lanti/extension)로 직접 빌드해야 합니다. Node.js, `jq`, `rsync`, `rsvg-convert`가 필요합니다.

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

결과물은 `target/extension/firefox`에 있습니다. `about:debugging`을 열고 “이 Firefox”를 선택한 다음 “임시 부가 기능 로드”를 클릭하고 그 폴더의 `manifest.json`을 선택하세요. Firefox를 다시 시작하면 다시 로드해야 합니다.

## 논문 저장하기 {#save}

1. 논문 페이지에서 확장 프로그램 버튼을 클릭하세요.
2. 논문과 저장할 컬렉션을 확인하세요. 원하면 다른 컬렉션을 고르거나 태그를 추가하세요.
3. “저장”을 클릭하거나 Return 키를 누르세요.

저장하기 전에는 아무것도 쓰지 않습니다. Esc 키를 누르면 취소됩니다.

Chrome과 Edge에서는 버튼을 처음 클릭할 때 방문하는 페이지를 읽도록 허용할지 묻습니다. 동의하기 전에는 아무것도 읽지 않습니다.

논문은 Lanti에서 마지막으로 사용한 프로젝트와 컬렉션에 들어갑니다. Lanti가 열려 있지 않으면 확장 프로그램이 열지 묻습니다.

Firefox에서 PDF만 따로 열려 있을 때는 작은 별도 창에서 이 내용을 묻습니다.

## 한 번에 여러 편 저장하기 {#several}

검색 결과나 학술지 목차 페이지에서 버튼을 클릭하면 그 페이지에 있는 논문이 나열됩니다. 원하는 논문을 선택하세요. 이미 라이브러리에 있는 논문은 따로 표시됩니다.

## 이미 있는 논문 {#duplicates}

확장 프로그램이 알려 주고 어떻게 할지 고르게 합니다. PDF를 추가하거나 바꾸기, 새 버전으로 바꾸기, 둘 다 두기, 별도 항목으로 저장하기, 그대로 두기 중에서 선택하세요.

## 일반 웹 페이지 {#pages}

페이지에서 확장 프로그램이 읽을 수 있는 논문을 찾지 못하면 “웹 페이지로 저장”을 선택해 제목, 주소, 날짜를 남길 수 있습니다. Lanti는 웹 페이지의 스냅샷을 저장하지 않습니다.

## 창을 열지 않고 저장하기 {#background}

“설정 › 일반”에서 “백그라운드에 상주”를 켜세요. 그러면 Lanti 창을 닫은 뒤에도 브라우저에서 저장할 수 있습니다. 로그인할 때 시작되며, 메뉴 막대나 시스템 트레이에 있는 아이콘에서 종료할 수 있습니다. 트레이 아이콘을 표시하지 않는 Linux 데스크톱(확장 프로그램이 없는 GNOME 등)에서는 마지막 창을 닫으면 Lanti도 종료됩니다.

## Zotero 확장 프로그램과 함께 쓰기 {#with-zotero}

Lanti의 확장 프로그램은 Zotero의 확장 프로그램을 바탕으로 만들어 같은 사이트를 지원합니다. 서로 다른 포트를 쓰므로 둘 다 설치해 두어도 됩니다.
