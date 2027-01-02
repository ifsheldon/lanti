# 프로젝트 폴더

프로젝트는 일반 폴더이고, 그 안의 파일이 곧 라이브러리입니다. 다른 곳에 숨겨진 데이터베이스는 없습니다. 편집기로 고치든, 스크립트로 처리하든, 에이전트에게 맡기든 결과가 Lanti에 바로 나타납니다.

## 폴더의 구조 {#layout}

```
my-research/
  lanti.toml                      프로젝트 표시와 설정
  refs/                           논문이 들어 있는 곳
    transformers/                 컬렉션
      vaswani2017attention/       논문. 이름은 인용 키
        vaswani2017attention.pdf
        ref.bib                   세부 정보
        metadata.toml             태그와 추가한 날짜
        lock.toml                 PDF의 출처와 체크섬
        annotation.jsonc          주석
        assets/                   메모, 슬라이드, 동영상
    course/week1/                 또 다른 컬렉션
      vaswani2017attention/
        link.toml                 위 논문으로 가는 링크
```

원고와 코드도 프로젝트 폴더에 함께 둘 수 있습니다. Lanti는 `refs/`만 관리합니다.

## 각 파일 {#each}

| 파일 | 내용 | 편집해도 되나요? |
|---|---|---|
| `lanti.toml` | 프로젝트의 이름, 인용 스타일, 그 밖의 설정 | 예 |
| `KEY.pdf`, `KEY.epub` | 논문 | 하지 않는 편이 좋습니다. 주석의 위치가 어긋납니다 |
| `ref.bib` | BibTeX 항목 하나 | 예 |
| `metadata.toml` | 태그와 추가한 날짜 | 예 |
| `annotation.jsonc` | 주석 | 예 |
| `KEY.pdf.ocr.json` | 스캔한 문서에서 인식한 텍스트 | Lanti가 씁니다 |
| `assets/` | 논문과 관련된 그 밖의 자료 | 예. 무엇이든 넣으세요 |
| `lock.toml` | 각 PDF의 다운로드 주소와 체크섬 | Lanti가 씁니다 |
| `link.toml` | 다른 컬렉션에 있는 항목을 가리킴 | Lanti가 씁니다 |

편집한 뒤에는 모든 파일이 제대로 읽히는지 확인하세요.

```sh
lanti lib check
```

인용 키는 폴더 이름을 바꾸지 말고 앱이나 `lanti lib rename`으로 바꾸세요. 키가 여러 파일에 적혀 있기 때문입니다.

## 프로젝트 설정 {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

`lanti.toml`의 내용입니다. 어느 줄이든 없어도 되고, 빈 파일이어도 됩니다.

- `name`은 앱에 표시되는 프로젝트 이름입니다. 없으면 폴더 이름을 씁니다.
- `refs`는 논문이 들어 있는 폴더입니다.
- `style`은 [인용 스타일](/ko/docs/styles/#project)입니다. 적어 두면 이 프로젝트를 쓰는 모두의 인용이 똑같아집니다. Lanti에 들어 있지 않은 스타일을 쓰려면 그 `.csl` 파일을 `lanti.toml` 옆에 두고 여기에 파일 이름을 적으세요.
- `locale`은 인용에 쓰는 언어입니다. 스타일에 정해진 언어가 없을 때 쓰입니다.
- `related`에는 [서로 관련된 논문](/ko/docs/library/#related)이 한 줄에 한 묶음씩 들어갑니다.

직접 적어 넣은 설명은 그대로 남습니다.

## 세부 정보 {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

파일 하나에 항목 하나만 들어 있고, 키는 폴더 이름과 같습니다. 악센트 부호가 있는 문자나 한자는 그대로 쓰면 됩니다. 영화나 발표처럼 BibTeX에 맞는 유형이 없는 것은 `@misc`로 쓰고, 무엇인지는 `entrysubtype`에 적습니다.

## 태그 {#metadata}

```toml
tags = ["nlp", "정독"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track`은 없어도 됩니다. 여기에 적은 `assets/`의 파일은 `lock.toml`에 체크섬도 기록됩니다.

## 주석 {#annotations}

주석은 한 줄에 하나씩 있어 무엇이 추가되고 바뀌었는지 Git에서 바로 보입니다.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "핵심 주장", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote`는 표시한 텍스트, `comment`는 거기에 단 댓글, `by`는 추가한 사람입니다.
- `quads` 같은 위치는 PDF 자체의 좌표로 적습니다. 주석을 추가할 때는 위치를 알아서 계산해 주는 [`lanti annotate`](/ko/docs/agents/#annotate)가 더 편합니다.
- 책의 주석에는 `page`와 `quads` 대신 `chapter`와 `at`을 씁니다. 몇 번째 장인지, 그 안의 몇 번째 글자부터 몇 번째 글자까지인지를 나타냅니다.
- `//` 뒤에 설명을 쓸 수 있습니다. 한 줄을 따로 차지하는 설명은 유지됩니다.

이런 파일의 전체 형식을 보려면 다음과 같이 실행하세요.

```sh
lanti schema annotation.jsonc
```

## 프로젝트에 없는 것 {#outside}

읽던 페이지, 읽음 여부, 창과 목록의 배치, 설정은 프로젝트 밖에, 이 컴퓨터에만 저장됩니다. 이 정보가 없어져도 논문과 주석은 그대로 남습니다.

| 시스템 | 설정 | 나머지 | 로그 |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | 같은 폴더 | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | 바로 앞 폴더의 `Logs` |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | 바로 앞 폴더의 `logs` |

내 컴퓨터에서 어디에 있는지 보려면 실행하세요.

```sh
lanti paths
```

- **설정**은 `settings.toml`에 있습니다. 모든 설정이 기본값, 설명과 함께 나열되어 있으며, 설정 창에 나오지 않는 것도 몇 가지 있습니다. 파일을 고치고 Lanti 창으로 돌아오면 적용됩니다.
- **로그**는 최근 3일 치를 보관합니다. “설정 › 문제 해결”에서 바꿀 수 있습니다.
