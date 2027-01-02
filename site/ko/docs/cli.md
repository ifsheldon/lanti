# 명령줄

앱이 라이브러리로 하는 일은 거의 모두 창을 열지 않고 `lanti` 명령으로 할 수 있습니다. 설치 방법은 [에이전트와 함께 쓰기](/ko/docs/agents/#setup)에, 앱 없이 명령만 설치하는 방법은 [시작하기](/ko/docs/#cli-only)에 있습니다.

`lanti lib add --help`처럼 모든 명령에 도움말이 있습니다. `lanti --help`는 전체 명령을 나열합니다.

## 프로젝트 만들기 {#init}

```sh
cd my-research
lanti lib init --gitignore
```

이제 이 폴더나 그 아래 어디에서든 실행한 명령은 이 프로젝트를 사용합니다. Git과 비슷합니다. 다른 곳에서는 `--project 폴더`로 지정하세요. `--global`은 기본 라이브러리를 뜻합니다.

## 라이브러리 {#library}

| 명령 | 하는 일 |
|---|---|
| `lanti lib add 대상…` | 논문 추가: PDF, EPUB, DOI, arXiv ID, ISBN, 주소, 참고문헌 파일 |
| `lanti lib list` | 논문 나열. 컬렉션, 태그, 저자, 게재지, 날짜, 읽기 상태 등으로 좁힐 수 있음 |
| `lanti lib search 단어…` | 제목, 저자, 편집자, 연도, 게재지, 출판사, 태그, 인용 키에서 검색 |
| `lanti lib show KEY` | 논문 한 편의 모든 정보 |
| `lanti lib shelf` | 읽기 책장: 읽고 있는 논문과 새 논문 |
| `lanti lib bib` | 프로젝트 전체 또는 지정한 논문의 BibTeX. 다른 형식은 `--to ris`, `csl-json`, `endnote-xml`. `--without abstract`는 필드를 뺍니다 |
| `lanti lib fetch` | 이 컴퓨터에 없는 PDF를 다운로드하고 확인 |
| `lanti lib complete KEY` | 보완이 필요한 항목을 다시 조회 |
| `lanti lib rename 이전키 새키` | 인용 키 변경 |
| `lanti lib move KEY… --collection 경로` | 다른 컬렉션이나 프로젝트로 이동 |
| `lanti lib copy KEY… --collection 경로` | 별개의 사본 만들기 |
| `lanti lib link KEY… --collection 경로` | 다른 컬렉션에 링크 추가 |
| `lanti lib unlink KEY… --collection 경로` | 삭제하지 않고 컬렉션에서 빼기 |
| `lanti lib delete KEY…` | 논문이나 컬렉션을 휴지통으로 이동 |
| `lanti lib tag add TAG KEY…` | 여러 논문에 태그 붙이기. `tag rename`과 `tag remove`로 태그 변경 |
| `lanti lib relate KEY KEY…` | 논문을 서로 관련 항목으로 지정. `unrelate`로 해제 |
| `lanti lib merge KEY KEY…` | 같은 논문의 중복 항목 병합 |
| `lanti lib collection rename 경로 이름` | 컬렉션 이름 변경. 그 안을 가리키는 링크도 함께 바뀜 |
| `lanti lib relocate KEY` | PDF가 바뀐 뒤 주석의 위치 다시 찾기 |
| `lanti lib export KEY --pdf -o 파일` | 주석이 포함된 PDF 내보내기 |
| `lanti lib import zotero` | Zotero에서 가져오기 |
| `lanti lib import folder 폴더` | 폴더의 모든 PDF와 EPUB를 복사해 넣기. 안의 폴더는 컬렉션이 됨 |
| `lanti lib connector` | 앱 없이 브라우저 확장 프로그램에서 논문 받기 |
| `lanti lib check` | 프로젝트에 문제가 있는지 확인 |

`lib search`에서는 여러 단어를 따옴표 없이 쓰세요. 예: `lanti lib search attention vaswani`

인용 키는 `KEY`로 써도 되고 `@KEY`로 써도 됩니다.

몇 가지 예입니다.

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## 참고문헌 파일 {#ref-files}

프로젝트 없이 `.bib`나 RIS 같은 참고문헌 파일만 다루는 명령입니다.

| 명령 | 하는 일 |
|---|---|
| `lanti lib file show 파일` | 파일에 들어 있는 내용 |
| `lanti lib file convert 파일 -o 결과.ris` | BibTeX, RIS, CSL JSON, EndNote XML로 변환하고 빠지는 정보를 알려 줌 |
| `lanti lib file rekey 파일.bib` | 항목에 Lanti 방식의 인용 키 붙이기. `--dry-run`을 쓰면 나열만 함 |
| `lanti lib file edit 파일.bib KEY --set year=2017` | 필드 하나만 바꾸고 파일의 나머지는 그대로 두기 |
| `lanti lib file duplicates 파일` | 두 번 이상 들어 있는 논문 |
| `lanti default-app` | PDF와 참고문헌 파일을 여는 앱. `--set bib,ris`를 쓰면 Lanti로 지정(Windows에서는 설정이 열리고, 거기서 직접 고름) |

## 인용과 참고문헌 목록 {#cite}

라이브러리의 논문을 [인용 스타일](/ko/docs/styles/)에 맞춰 출력하는 명령입니다.

| 명령 | 하는 일 |
|---|---|
| `lanti lib cite KEY…` | `(Vaswani et al., 2017)` 같은 본문 인용 |
| `lanti lib cite KEY… --bibliography` | 이 논문들의 참고문헌 목록. 키가 없으면 프로젝트 전체 |
| `lanti lib cite --collection 경로` | 컬렉션의 참고문헌 목록 |
| `lanti lib style search 단어…` | 이름으로 스타일 찾기. `--kind numeric`, `--field biology`로 범위를 좁힐 수 있음 |
| `lanti lib style set 스타일` | 프로젝트의 스타일로 정하기. `--locale`로 언어를 정하고, `--copy`로 스타일 파일도 프로젝트에 넣음 |
| `lanti lib style unset` | 프로젝트에 정해 둔 스타일 없애기 |
| `lanti lib style list` | 직접 추가한 스타일 |
| `lanti lib style add 파일` | `.csl` 파일이나 웹 주소에서 스타일 추가 |
| `lanti lib style remove ID` | 직접 추가한 스타일을 휴지통으로 이동 |
| `lanti lib style check 파일` | `.csl` 파일에서 잘못된 곳과 줄 번호 알려 주기 |

`--style`이 없으면 프로젝트의 스타일을, 그것도 없으면 APA를 씁니다. 언어는 `--locale ko-KR`처럼 정합니다.

논문이 한 편일 때는 `--locator "p. 5"`로 인용한 곳을 밝히고, `--prefix`와 `--suffix`로 앞뒤에 말을 붙이고, `--suppress-author`로 저자를 뺄 수 있습니다.

`-o`는 파일로 저장합니다. `.rtf`, `.html`, `.md`, `.txt`를 쓸 수 있습니다. 파일로 저장하지 않을 때는 `--format`으로 형식을 고릅니다. 쪽 번호가 있는 논문에는 웹 주소가 붙지 않으며, 붙이려면 `--urls`를 더하세요.

## 논문 안에서 {#pdf}

PDF를 받는 명령이라면 어디서나 `@KEY`로 라이브러리의 논문을 가리킬 수 있습니다. 파일 경로도 됩니다.

| 명령 | 하는 일 |
|---|---|
| `lanti text @KEY --pages 3-5` | 텍스트 추출 |
| `lanti search @KEY "단어"` | 논문 한 편에서 검색 |
| `lanti grep "단어" "refs/**/*.pdf"` | 여러 PDF의 본문에서 검색 |
| `lanti outline @KEY` | 목차 |
| `lanti render @KEY --pages 1 -o page.png` | 페이지를 이미지로 변환 |
| `lanti annotate @KEY --quote "텍스트"` | [문장에 하이라이트 표시](/ko/docs/agents/#annotate) |
| `lanti annotations @KEY` | 주석 나열 |
| `lanti annotate edit @KEY --id ID --text "…"` | 주석의 댓글 바꾸기. `--color`로 색도 바꿀 수 있음 |
| `lanti annotate delete @KEY --id ID` | 주석 삭제 |
| `lanti annotate export @KEY -o 파일.xfdf` | 주석 내보내기 |
| `lanti annotate import 파일 --to @KEY` | 주석 가져오기 |
| `lanti takeoff @KEY --csv 파일.csv` | 측정 결과를 표로 저장 |
| `lanti ocr @KEY` | 스캔한 문서의 텍스트 인식. Linux에서는 먼저 앱에서 스캔한 문서를 한 번 열어 모델을 다운로드해야 함. Windows에서는 그렇게 하면 더 정확해짐 |

이 밖에도 PDF 전반을 다루는 명령이 수십 가지 더 있습니다. 병합, 분할, 회전, 압축, 암호화, 서명, 양식 작성, 두 버전 비교 등입니다. `lanti --help`를 보세요. 이 명령들은 라이브러리의 PDF를 절대 바꾸지 않고, Lanti가 함께 보관하는 파일도 덮어쓰지 않습니다. 다른 파일로 저장하려면 `-o`를 쓰세요.

## 설정과 로그 {#paths}

`lanti paths`는 설정 파일, 로그, 프로젝트 목록이 어디에 있는지, 현재 폴더가 어느 프로젝트에 속하는지 출력합니다. 스크립트에서 쓸 때는 이름을 붙이면 경로 하나만 출력합니다.

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## 업데이트 {#update}

앱에 들어 있는 명령은 앱과 함께 업데이트됩니다. 명령만 따로 설치했다면 `lanti update`로 최신 버전으로 바꿀 수 있고, `lanti update --check`는 새 버전이 있는지만 알려 줍니다.

## 스크립트에서 쓰기 {#scripts}

- `--json`을 쓰면 JSON으로 출력합니다. 잘못된 옵션을 비롯한 오류도 표준 오류에 JSON으로 나오며, 코드와 함께 힌트가 들어 있을 때가 많습니다.
- 라이브러리를 바꾸는 명령에는 `--dry-run`을 쓸 수 있습니다. 무엇이 일어날지 알려 주기만 하고 아무것도 바꾸지 않습니다.
- `lanti schema lib-list`는 `lanti lib list`의 출력 형식을 설명하며, 다른 명령도 마찬가지입니다. `lanti commands --json`은 모든 명령과 옵션, 모든 오류 코드를 나열합니다.
- `lanti batch`는 표준 입력에서 여러 작업을 읽어 동시에 실행합니다.
- 명령이 도중에 멈춰 질문하는 일은 없습니다.

| 종료 코드 | 의미 |
|---|---|
| 0 | 성공 |
| 1 | 실행은 했지만 결과가 “아니요”: 논문이 이미 있거나 식별할 수 없음, `grep`이나 `lib style search`가 아무것도 찾지 못함, `lib cite`로 인용할 항목이 없음, `lib check`나 `lib style check`에서 오류를 찾음, `--strict`로 변환하면 정보가 빠짐, 또는 이름 변경이나 이동, 삭제는 끝났지만 그 항목을 가리키는 링크를 바로잡지 못함 |
| 2 | 잘못된 옵션이거나, 그런 프로젝트, 항목, 컬렉션이 없음 |
| 3 | 파일을 읽거나 쓸 수 없거나, 다른 프로그램이 프로젝트를 계속 바꾸고 있음 |
| 4 | 파일이 손상되었거나 내용을 해석할 수 없음 |
| 5 | 암호가 필요함 |
| 6 | 그 밖의 실패 |
| 7 | 스캐너 문제 |
| 8 | 네트워크 또는 온라인 서비스 오류 |
