# 에이전트와 함께 쓰기

Lanti에는 `lanti` 명령이 함께 들어 있습니다. Codex, Claude Code 같은 에이전트는 이 명령으로 논문을 찾고, 읽고, 구절에 하이라이트를 표시합니다. 에이전트가 추가한 주석은 열어 둔 논문에 바로 나타나며, 에이전트의 이름이 붙습니다.

Lanti에는 자체 AI가 없으며, 논문을 모델로 보내는 일도 없습니다. 에이전트가 읽은 내용을 제공업체로 보내는지는 사용하는 에이전트에 따라 다릅니다.

## 준비하기 {#setup}

“설정 › 일반”의 “명령줄과 AI 에이전트”에서 두 가지를 설치합니다.

- **`lanti` 명령.** macOS에서는 여기에서 설치하고 제거합니다. Linux와 Windows에서는 앱과 함께 설치됩니다.
- **AI 에이전트용 스킬.** 에이전트에게 Lanti 사용법을 알려 주는 안내입니다. `~/.claude/skills`(Claude Code)와 `~/.agents/skills`(Codex 등)에 저장되며 앱과 함께 업데이트됩니다.

Lanti를 처음 열 때도 설치할지 묻습니다. 명령줄에서 스킬을 설치하려면 실행하세요.

```sh
lanti skill install
```

스킬을 지원하지 않는 에이전트라면 `lanti --help`를 실행하게 하세요.

## 써 보기 {#try}

프로젝트 폴더에서 에이전트를 열고 평소 말하듯이 부탁하세요.

- “arXiv에서 1706.03762를 transformers 컬렉션에 추가해 줘.”
- “2020년 이후에 나온 강화 학습 논문 중에 나한테 있는 게 뭐야?”
- “@vaswani2017attention을 읽고 학습 비용을 다루는 부분에 하이라이트하고 댓글을 달아 줘.”
- “draft.tex에 있는 인용을 모두 확인해 줘. 논문에 정말 그런 내용이 있어?”
- “아직 안 읽은 논문을 주제별 컬렉션으로 정리해 줘.”
- “draft.md에서 인용한 논문으로 APA 참고문헌 목록을 만들어 줘.”

## 문장에 하이라이트 표시하기 {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "핵심 주장" --by Claude
```

- `@` 뒤에는 인용 키를 씁니다.
- `--quote`는 논문에 있는 텍스트입니다. 위치는 Lanti가 찾습니다. 텍스트가 없거나 두 군데 이상 있으면 오류가 나고 아무것도 쓰지 않습니다.
- `--page`는 없어도 됩니다. 없으면 논문 전체에서 찾습니다.
- `--by`는 에이전트의 이름입니다. 에이전트가 단 주석과 직접 단 주석을 구별할 수 있습니다.
- `--kind`에는 `underline`, `squiggly`, `strikeout`, `note`(`--comment` 필요)도 쓸 수 있고, `--color`로 색상을 바꿉니다.

논문에 있는 주석을 모두 나열하려면 실행하세요.

```sh
lanti annotations @vaswani2017attention
```

이 목록에는 주석마다 ID가 있습니다. 그 ID로 주석을 바꾸거나 삭제합니다.

```sh
lanti annotate edit @vaswani2017attention --id ID --text "3절을 뒷받침함"
lanti annotate delete @vaswani2017attention --id ID
```

## 참고문헌 목록 만들기 {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

첫 번째 명령은 지정한 논문의 참고문헌 목록을 만듭니다. 논문을 지정하지 않으면 프로젝트 전체가 대상입니다. `--style`을 쓰지 않으면 프로젝트에 정해 둔 스타일을 쓰고, 그것도 없으면 APA를 씁니다. 두 번째 명령은 [스타일](/ko/docs/styles/)을 이름으로 찾습니다.

## 파일 읽고 쓰기 {#files}

태그는 `lanti lib tag`로 붙이거나 떼고, 이름도 바꿀 수 있습니다. `ref.bib`의 내용은 `lanti lib file edit`로 바꿉니다. 메모를 쓰는 명령은 없습니다. 에이전트가 [프로젝트 폴더](/ko/docs/files/)의 파일을 직접 편집한 다음 `lanti lib check`를 실행해 문제가 없는지 확인합니다.

## 에이전트가 망가뜨릴 수 없는 것 {#safety}

- `lanti` 명령은 논문의 PDF를 절대 바꾸지 않습니다. 편집한 내용은 사본에 저장되고, 출력 파일로 Lanti가 논문과 함께 보관하는 파일을 덮어쓸 수도 없습니다.
- 라이브러리를 바꾸는 명령에는 `--dry-run`을 쓸 수 있습니다. 무엇이 일어날지만 알려 줍니다.
- 프로젝트를 Git에 두면 에이전트가 바꾼 내용을 모두 확인하고 되돌릴 수 있습니다.
