# 오픈소스에 감사드립니다

Lanti는 많은 오픈소스 프로젝트 덕분에 만들 수 있었습니다. 그 작성자들은 누구나 쓰고 발전시킬 수 있도록 결과물을 공개합니다. 이 페이지에서는 가장 큰 도움을 받은 프로젝트와 각각이 Lanti에서 하는 일을 소개합니다. 코드를 쓰고, 테스트하고, 번역하고, 고쳐 주신 모든 분께 감사드립니다.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline)은 Lanti의 바탕이 된 PDF 리더입니다. 페이지 표시, 하이라이트, 양식 작성, 서명, 스캔 문서의 텍스트 인식은 대부분 Darkline의 성과입니다. 저희는 그 둘레에 라이브러리를 더했고, 지금도 Darkline의 개선 사항을 계속 받아들이고 있습니다. 이렇게 좋은 리더를 만들어 모두에게 나눠 준 Anomaly와 Darkline의 모든 기여자께 감사드립니다.

## Zotero {#zotero}

[Zotero](https://www.zotero.org)는 참고문헌 관리 프로그램이 자유롭고 개방적이며 연구자를 위한 것일 수 있음을 오랫동안 보여 주었습니다. Zotero가 없었다면 Lanti도 없었을 것입니다.

- 서지 정보를 찾고 참고문헌 파일을 읽고 쓰는 코드는 Zotero의 코드를 옮긴 것입니다.
- 브라우저 확장 프로그램인 Lanti Connector는 [Zotero Connector](https://github.com/zotero/zotero-connectors)를 수정한 것입니다.
- 확장 프로그램이 수백 개의 사이트를 아는 것은 [Zotero의 translator](https://github.com/zotero/translators) 덕분입니다. 많은 작성자가 이를 쓰고, 사이트가 바뀔 때마다 고쳐 왔습니다.
- Lanti가 스스로 식별할 수 없는 PDF는 Zotero의 인식 서비스에 물어봅니다.

Zotero 팀과 모든 translator 작성자께 감사드립니다. Lanti는 독립된 프로젝트이며, Zotero 팀이 만들거나 보증하지 않습니다.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune)은 창, 목록, 텍스트, 버튼, 애니메이션 등 앱에서 보이는 모든 것을 그립니다. Rune 덕분에 하나의 코드로 macOS, Windows, Linux용 앱을 만들 수 있습니다. Rune도 Anomaly가 만들었으니 한 번 더 감사드립니다.

## Lanti 안의 다른 프로젝트 {#more}

| 프로젝트 | Lanti에서 하는 일 |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | PDF 파일을 읽고 각 페이지에 무엇이 있는지 알아냅니다 |
| [Vello](https://github.com/linebender/vello) | 그래픽 카드나 프로세서로 페이지를 그립니다 |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust), [ICU4X](https://github.com/unicode-org/icu4x) | 글꼴을 찾고 세계 여러 문자의 텍스트를 배치합니다 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [RTen](https://github.com/robertknight/rten) | 스캔 문서의 텍스트를 인식하는 모델과 이를 실행하는 프로그램 |
| [Oxc](https://github.com/oxc-project/oxc), [PsychoScript](https://github.com/anomalyco/psychoscript) | PDF 양식 안의 스크립트를 실행합니다 |
| [RustCrypto](https://github.com/RustCrypto), [rustls](https://github.com/rustls/rustls) | 디지털 서명과 보안 연결 |
| [Citation Style Language](https://citationstyles.org), [Zotero 중국어 커뮤니티](https://github.com/zotero-chinese/styles), [citeproc-js](https://github.com/Juris-M/citeproc-js) | 인용 스타일과 그 스타일대로 서식을 만드는 코드(citeproc-js의 코드를 옮긴 것) |
| [SQLite](https://sqlite.org) | 가져올 때 Zotero 라이브러리를 읽고, 어디까지 읽었는지 기억합니다 |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | 검색과 인용 키를 위해 중국어를 병음으로 바꿉니다 |
| [Fluent](https://projectfluent.org) | 15개 언어로 된 앱의 문구를 관리합니다 |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk), [Liberation](https://github.com/liberationfonts/liberation-fonts) | 이 웹사이트와 PDF에서 편집하는 텍스트의 글꼴 |

## 그리고 수백 개 더 {#everyone}

Lanti는 [Rust](https://github.com/rust-lang/rust)로 작성되었고 다른 오픈소스 라이브러리도 수백 개 사용합니다. 그중 많은 수를 한두 사람이 여가 시간에 관리합니다. 여기에 모두 적을 수는 없지만 앱에는 있습니다. ‘Lanti 정보’를 열고 ‘감사의 말’을 선택하세요. 다운로드한 파일에도 라이선스 전문이 들어 있습니다.

## 다시 나누기 {#licence}

Lanti도 [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE) 라이선스의 오픈소스입니다. 사용하고, 코드를 읽고, 고치고, 공유할 수 있습니다. 고친 버전을 공유할 때는 그 코드도 같은 조건으로 공개해 주세요.

Lanti가 도움이 되었다면 그 고마움의 일부는 이 페이지의 프로젝트들 몫입니다. 많은 프로젝트가 버그 신고, 번역, 코드, 후원을 환영합니다.
