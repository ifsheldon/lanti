#!/bin/sh
# 示例小说：每种语言一个文件夹，名字是应用的语言代码。里面的文件都叫一样的名字：
#   story.md         稿子
#   story.bib        条目
#   story.pdf        排好的（PDF/UA-1），由这个脚本从 story.md 生成
#   annotation.jsonc 批注，只有简体和繁体有
#
#   ./build.sh en    排一种；不带参数排全部
#
# 版式都在 template.typ。字体从 TeX Live 里取；思源宋体（繁体和韩文用）不进仓库，要自己放进
# fonts/source-han-serif/：github.com/adobe-fonts/source-han-serif 的 release 分支，
# SubsetOTF/TW 和 SubsetOTF/KR 里的 Regular 和 Bold，一共四个文件。
cd "$(dirname "$0")" || exit 1
T=${TEXMF_FONTS:-/usr/local/texlive/2025/texmf-dist/fonts}
H=fonts/source-han-serif
[ $# -eq 0 ] && set -- $(ls -d */ | tr -d /)
failed=0
for l in "$@"; do
  [ -f "$l/story.md" ] || continue
  # 缺字体时 Typst 只警告一声就换别的字体，所以先查。
  case $l in zh-Hant) need=TW ;; ko) need=KR ;; *) need= ;; esac
  if [ -n "$need" ] && ! { [ -f "$H/SourceHanSerif$need-Regular.otf" ] && [ -f "$H/SourceHanSerif$need-Bold.otf" ]; }; then
    echo "$l: 缺思源宋体 $need，见 build.sh 开头" >&2; failed=1; continue
  fi
  typst compile template.typ "$l/story.pdf" --root . --input locale="$l" --pdf-standard ua-1 --ignore-system-fonts \
    --font-path "$T/opentype/public/cochineal" --font-path "$T/opentype/kosch/crimson" --font-path "$T/opentype/public/fandol" \
    --font-path "$T/truetype/public/amiri" --font-path "$T/opentype/public/shobhika" --font-path "$T/opentype/public/haranoaji" \
    --font-path "$T/truetype/public/arphic-ttf" --font-path fonts && echo "$l/story.pdf" || failed=1
done
exit $failed
