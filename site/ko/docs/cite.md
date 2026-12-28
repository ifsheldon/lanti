# 인용하기

모든 논문에는 `vaswani2017attention` 같은 인용 키가 있습니다. 글을 쓸 때 이 키로 논문을 가리키면 참고문헌 목록은 BibTeX가 만들어 줍니다. Lanti에서 원하는 스타일로 [참고문헌 목록을 바로 만들 수도](#styles) 있습니다.

## 복사하기 {#copy}

논문을 선택하고 세부 정보에서 “인용 키 복사”나 “BibTeX 복사”를 클릭하세요. 둘 다 오른쪽 클릭 메뉴에도 있습니다. 여러 편을 선택하면 모두 복사되며, 키는 쉼표로 구분되어 `\cite{}`에 바로 넣을 수 있습니다.

## 프로젝트 전체 내보내기 {#export}

“파일 › BibTeX 내보내기…”를 선택하면 프로젝트 전체가 `.bib` 파일 하나로 저장됩니다. 어느 컬렉션을 보고 있든 항상 모든 논문이 들어갑니다.

명령줄에서도 똑같이 할 수 있으므로, 원고를 빌드하는 스크립트에 넣어 두어도 됩니다.

```sh
lanti lib bib -o references.bib
```

## 일부 논문 내보내기 {#export-some}

논문 한 편이나 선택한 여러 편, 또는 컬렉션을 오른쪽 클릭하고 “내보내기”를 고르세요. BibTeX, RIS, CSL JSON, EndNote XML로 내보낼 수 있습니다. 컬렉션을 내보내면 그 안의 컬렉션도 포함됩니다.

## 필요 없는 필드 빼기 {#fields}

복사한 BibTeX에는 초록과 컴퓨터에 있는 파일의 경로가 들어가지 않습니다. 뺄 필드는 “설정 › 일반”의 “제외할 필드”에서 고르세요. 라이브러리에 있는 정보는 그대로 남습니다.

내보낼 때는 먼저 논문에 어떤 필드가 있는지 보여 줍니다. 선택한 필드는 파일에 쓰지 않으며, 설정에서 고른 필드는 처음부터 선택되어 있습니다.

명령줄에서는 뺄 필드를 직접 적습니다.

```sh
lanti lib bib --without abstract,file -o references.bib
```

## 글에서 인용하기 {#write}

**LaTeX**

```tex
Transformer는 어텐션만 사용한다~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Transformer는 어텐션만 사용한다 @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown(Pandoc, Quarto)**

```md
Transformer는 어텐션만 사용한다 [@vaswani2017attention].
```

인용이 어떤 모양으로 나올지는 이 도구들이 정합니다.

## 참고문헌 목록과 인용 스타일 {#styles}

Lanti에서 인용과 참고문헌 목록을 바로 만들 수도 있습니다. [11,000가지가 넘는 스타일](/ko/docs/styles/)이 있습니다. 복사해서 Word, LibreOffice, Google Docs나 이메일에 붙여넣으세요.

이 프로그램들을 위한 플러그인은 없으므로 붙여넣은 내용은 저절로 바뀌지 않습니다. Markdown으로 글을 쓴다면 같은 `.csl` 스타일로 Pandoc이 Word 파일을 만들어 줍니다.

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## TeX와 PDF 사이를 오가기 {#synctex}

LaTeX로 글을 쓴다면 작성 중인 원고를 Lanti에서 보면서 편집기와 위치를 맞출 수 있습니다. `-synctex=1`을 붙여 빌드하세요. `latexmk -synctex=1`도 됩니다.

- **PDF에서 소스로:** ⇧⌘(Ctrl+Shift)를 누른 채 클릭하거나, 오른쪽 클릭하고 “TeX 소스로 이동”을 선택하세요. 먼저 “설정 › 리더”에서 편집기를 선택해야 합니다. VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX 또는 다른 프로그램을 쓸 수 있습니다.
- **소스에서 PDF로:** 편집기에서 아래 명령을 실행하도록 설정하세요. 파일과 줄 번호는 편집기의 표기법으로 바꾸세요.

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## 인용 키 {#keys}

키는 논문을 추가할 때 만들어집니다. 제1저자의 성, 연도, 제목에서 처음 나오는 의미 있는 단어로 이루어집니다. 중국어 이름과 제목은 병음으로 씁니다. 이미 쓰고 있는 키라면 `a`나 `b`를 붙입니다.

그 뒤로는 저절로 바뀌지 않습니다. 이미 글에서 사용했을 수 있기 때문입니다.

바꾸려면 세부 정보에서 인용 키를 클릭하고 새 키를 입력한 다음 Return 키를 누르세요. 폴더, PDF 이름, BibTeX의 키가 함께 바뀝니다. 원고에 쓴 키는 직접 고쳐야 합니다.

키에는 영문자, 숫자, `_`, `-`, `.`을 쓸 수 있으며 영문자나 숫자로 시작합니다.

## 세부 정보 바꾸기 {#edit}

세부 정보에서 바로 고치거나, 항목 폴더에 있는 `ref.bib`를 아무 편집기로나 여세요. 직접 바꾼 내용을 Lanti가 온라인에서 찾은 정보로 덮어쓰지 않습니다.

세부 정보에서는 보이는 그대로 평범한 글자로 입력합니다. BibTeX에 필요한 표기는 Lanti가 더합니다. 대문자를 유지해야 하는 단어는 `{BERT}`처럼 중괄호로 묶고, `&`나 `%` 같은 기호 앞에는 백슬래시를 붙입니다. 바꾸지 않은 부분은 원래 쓰인 그대로 남습니다.
