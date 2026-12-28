# 인용 스타일

인용 스타일은 인용과 참고문헌 목록의 모양을 정합니다. APA, IEEE, Nature, GB/T 7714, 투고할 학술지가 요구하는 스타일까지 Lanti에는 11,000가지가 넘게 들어 있습니다. 설치할 것이 없고 오프라인에서도 됩니다.

## 스타일 찾기 {#find}

스타일을 고르는 곳에서 `JAMA`, `7714`, `nature`처럼 이름의 일부를 입력하세요. 선택한 논문이 본문의 인용과 참고문헌 목록 모두 그 스타일로 바로 나타나므로, 찾던 것인지 한눈에 알 수 있습니다.

인용 방식(저자와 연도, 번호, 각주)이나 분야로 목록을 좁힐 수도 있습니다. 다른 학술지와 같은 스타일을 쓰는 학술지가 많은데, 어느 것과 같은지 목록에 나옵니다. 언어는 맨 아래에서 고릅니다. 스타일에 언어가 정해져 있으면 바꿀 수 없습니다.

명령줄에서는 이렇게 찾습니다.

```sh
lanti lib style search jama
```

각 줄의 맨 앞이 스타일의 ID입니다. `--style`에 이 ID를 씁니다.

## 참고문헌 목록 만들기 {#bibliography}

선택한 논문이나 컬렉션을 오른쪽 클릭해 참고문헌 목록을 만드세요. 프로젝트 전체로도 만들 수 있습니다. 전체를 먼저 보고 나서 복사하거나 프린트하거나 RTF, HTML, Markdown으로 저장합니다. RTF는 Word와 LibreOffice에서 열립니다. 연도가 빠진 논문은 표시되며, 클릭해서 채울 수 있습니다.

빨리 복사하려면 논문을 선택하고 참고문헌 목록은 ⇧⌘C(Ctrl+Shift+C), 인용은 ⌥⌘C(Alt+Shift+C)를 누른 다음 쓰고 있는 글에 붙여넣으세요. 기울임꼴도 그대로 유지됩니다. 자주 쓰는 스타일은 설정에서 고릅니다.

붙여넣은 내용은 저절로 바뀌지 않습니다. 나중에 다른 논문을 더 인용하면 참고문헌 목록을 다시 복사하세요.

명령줄에서도 할 수 있습니다.

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

첫 번째 명령은 프로젝트 전체의 참고문헌 목록을 파일로 저장합니다. 두 번째 명령은 `(Vaswani et al., 2017, p. 5)`를 출력합니다. 나머지는 [명령줄](/ko/docs/cli/#cite)에 있습니다.

## 프로젝트에 한 가지 스타일 쓰기 {#project}

참고문헌 목록을 만들 때 스타일을 고르고 미리보기 아래의 “이 프로젝트에서 항상 사용”에 체크하세요. 그러면 함께 작업하는 사람 모두가 같은 모양의 인용을 얻습니다. 체크 상자 옆에 보이는 것이 프로젝트 폴더의 `lanti.toml`에 들어갈 줄입니다.

```toml
style = "ieee"
```

실행을 취소할 수도 있고, 나중에 체크를 해제할 수도 있습니다.

직접 추가한 스타일은 다른 사람에게 없으므로 파일도 프로젝트에 함께 들어갑니다. Lanti에 들어 있는 스타일에는 “스타일 파일도 프로젝트에 넣기”라는 상자가 하나 더 있습니다. 여기에 체크하면 `lanti.toml`에 `ieee.csl` 같은 파일 이름이 적히고, Lanti에 새 버전이 들어와도 스타일은 지금 그대로 유지됩니다.

명령줄에서도 할 수 있습니다.

```sh
lanti lib style set ieee
lanti lib style set apa --locale ko-KR
lanti lib style unset
```

`--locale`은 언어입니다. `--copy`는 스타일 파일도 프로젝트에 넣고, `--dry-run`은 무엇이 바뀔지 보여 주기만 합니다.

`lanti.toml`에 직접 적어도 됩니다. `style`에는 스타일의 ID나 프로젝트 폴더에 있는 `.csl` 파일을, `locale`에는 언어를 적습니다. 프로젝트의 스타일을 쓸 수 없거나 나에게만 있으면 `lanti lib check`가 알려 줍니다.

## 중국어와 영어로 된 GB/T 7714 {#gbt7714}

`7714`를 검색해 이름에 “双语”(두 언어)가 있는 스타일을 고르세요. 2025년판과 2015년판이 있고, 각각 번호, 저자와 연도, 주석 방식이 있습니다. 중국어 문헌에는 “等”, 영어 문헌에는 “et al.”이 붙습니다.

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti는 제목을 보고 언어를 알아냅니다.

## 내 스타일 추가하기 {#own}

학술지나 대학에서 `.csl` 파일을 받았다면 스타일을 고르는 창에 끌어다 놓거나 목록 맨 아래에서 추가하세요. 파일에 잘못된 곳이 있으면 무엇이 몇 번째 줄에서 잘못되었는지 Lanti가 알려 줍니다.

명령줄에서는 파일이나 웹 주소를 쓸 수 있습니다.

```sh
lanti lib style add my-journal.csl
```

ID가 같은 스타일을 추가하면 전에 추가한 것을 대신합니다. `lanti lib style list`는 직접 추가한 스타일을 보여 줍니다. 2010년 이전의 옛 형식으로 된 스타일은 쓸 수 없습니다.

## 스타일 고치기 {#change}

`.csl`은 일반 텍스트 파일이라 아무 텍스트 편집기로나 고칠 수 있고, 에이전트에게 맡겨도 됩니다. 필요한 것과 비슷한 스타일에서 시작하세요. 모든 스타일이 GitHub에 있으며, [CSL 프로젝트](https://github.com/citation-style-language/styles)와 [중국어권 Zotero 커뮤니티](https://github.com/zotero-chinese/styles)에서 공개합니다. 다른 이름으로 저장하고 안에 있는 `<title>`과 `<id>`도 바꾸면 원래 스타일도 그대로 남습니다. 파일에 무엇을 쓸 수 있는지는 [CSL 문서](https://docs.citationstyles.org)에 나와 있습니다.

고칠 때마다 파일을 검사하고 결과를 확인하세요.

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check`는 잘못된 곳을 모두 줄 번호와 함께 알려 줍니다.

```text
my-journal.csl:7: there is no variable titel; is it title?
```

다 되었으면 Lanti에 추가하거나, 프로젝트 폴더에 두고 `lanti.toml`에 이름을 적으세요.

## 스타일을 만드는 사람들 {#authors}

스타일은 [Citation Style Language 프로젝트](https://citationstyles.org)와 중국어권 Zotero 커뮤니티가 만들었습니다. 많은 저자가 [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) 라이선스로 공개하고 있습니다. 모든 분께 감사드립니다.

학술지 이름의 약어는 MEDLINE의 학술지 목록과 [ISSN 국제 센터](https://www.issn.org)가 관리하는 List of Title Word Abbreviations(LTWA)에서 가져왔습니다. 두 곳에도 감사드립니다.
