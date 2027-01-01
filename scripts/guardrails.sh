#!/usr/bin/env bash
# Cheap checks to run before pushing (a second or two; nothing is built): the core crates stay
# UI-free, the product's name lives in brand.rs, every UI string goes through en.ftl and the
# locales know only its messages and placeables, one Rune pin and one Psychoscript pin, no build output or benchmarks
# tracked, the former product name nowhere in the tree, the release notes well-formed; warns when files of upstream's we leave out are back. Exits non-zero on any failure. Clippy and cargo test run
# separately.
#   scripts/guardrails.sh
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
ROOT=$PWD
. scripts/brand.sh
fails=0
fail() { printf 'FAIL  %s\n' "$1"; [ -n "${2:-}" ] && printf '%s\n' "$2" | sed 's/^/      /'; fails=$((fails + 1)); }

# 1. Core stays UI-free: no Rune, winit or wgpu under the crates the apps build on. One cargo tree
# prints a tree for each (blank-line separated); --no-dedupe, or a dependency an earlier tree
# showed would hide what it pulls in from the later ones. reader-js is in the list so the engine
# can never pull Rune, winit or wgpu in behind the core.
ui=$(cargo tree -q --no-dedupe -p reader-core -p "$LOWER-library" -p "$LOWER-lookup" -p "$LOWER-files" -p ref-formats -p "$LOWER-library-pdf" -p "$LOWER-library-zotero" -p "$LOWER-state" -p "$LOWER-connector" -p "$LOWER-default-app" -p "$LOWER-trash" -p "$LOWER-skill" -p ref-styles -p "$LOWER-styles" -p reader-export -p reader-ops -p reader-js -p reader-scan -p reader-ocr -p reader-ocr-wasm -p reader-3d -p reader-format-epub -e normal,build --prefix none --target all 2>&1 |
  awk 'BEGIN { RS = "" } { n = split($0, l, "\n"); root = l[1]; sub(/ .*/, "", root); s = ""
    for (i = 2; i <= n; i++) { split(l[i], w, " "); if (w[1] ~ /^(rune|rune-[a-z-]+|winit|wgpu|wgpu-[a-z-]+)$/ && !seen[root SUBSEP w[1]]++) s = s " " w[1] }
    if (s != "") print root ":" s }') || fail "cargo tree" "$ui"
[ -z "$ui" ] || fail "core crates depend on UI crates" "$ui"

# 2. The product's name (NAME_ZH_* too) and bundle id are spelled in apps/desktop/src/brand.rs only (and the CLI's
# name in its Cargo.toml): no string literal in Rust, no message in a
# locale, and nothing (comments too) in the scripts, which read scripts/brand.sh. scripts/site is left
# out: the website's words and page templates, which say the name as the pages in site/ do.
# The library is ours, not upstream's: its crates, its schema names and its environment variable
# carry the name, so its code and its tests are left out of the Rust check.
ours=(':!crates/library' ':!crates/lookup' ':!crates/files' ':!crates/skill' ':!crates/ref-styles' ':!crates/styles' ':!crates/ref-formats' ':!crates/library-pdf' ':!crates/library-zotero' ':!crates/state' ':!crates/connector' ':!apps/desktop/src/library' ':!apps/cli/src/cmd/library' ':!apps/cli/tests/it/library*.rs' ':!apps/cli/tests/it/state.rs')
id_re=$(printf '%s' "$ID" | sed 's/\./\\./g')
names="$NAME|$NAME_HANS|$NAME_HANT"
# Compared as bytes: in a UTF-8 locale glibc's -i takes the Turkish dotless i for an i, and
# "bağlantı" (link) for the name.
hits=$(LC_ALL=C git grep --untracked -n -i -E "\"[^\"]*($names|$id_re)[^\"]*\"" -- '*.rs' ':!apps/desktop/src/brand.rs' "${ours[@]}" | grep -v -E '^[^:]+:[0-9]+:\s*//')
hits+=$(LC_ALL=C git grep --untracked -n -i -E "$names|$id_re" -- 'crates/i18n/locales/*.ftl' | grep -v -E '^[^:]+:[0-9]+:\s*#')
hits+=$(LC_ALL=C git grep --untracked -n -i -E "$names|$id_re" -- scripts ':!scripts/site')
[ -z "$hits" ] || fail "the name or bundle id outside brand.rs" "$hits"

# 3. i18n: every message a locale defines is in en.ftl and uses only the placeables its English
# has (a message used in code but missing from en.ftl already fails the build); no English
# written into the interface (a string passed straight to what shows words).
i18n=$(perl -CSD -e '
  sub load { my ($f) = @_; my (%m, $k); open my $h, "<", $f or die "$f: $!";
    while (<$h>) { next if /^\s*#/; if (/^([a-z][a-z0-9-]*)\s*=/) { $k = $1; $m{$k} = {} }
      elsif (/^\S/) { undef $k } if (defined $k) { $m{$k}{$1} = 1 while /\$([A-Za-z_][A-Za-z0-9_-]*)/g } }
    return \%m }
  my $en = load("crates/i18n/locales/en.ftl");
  for my $f (sort glob "crates/i18n/locales/*.ftl") { next if $f =~ /\/en\.ftl$/; my $m = load($f);
    for my $k (sort keys %$m) {
      if (!exists $en->{$k}) { print "$f: $k is not in en.ftl\n"; next }
      for my $v (sort keys %{$m->{$k}}) { print "$f: $k uses \$$v, which its English does not\n" unless $en->{$k}{$v} } } }')
[ -z "$i18n" ] || fail "locales" "$i18n"
# Every locale parses, has every message en.ftl has, and no merge conflict's markers: the build
# only warns of these, and a locale that stops parsing shows in English from there on.
ftl=$(perl -CSD -e '
  sub read_ftl { my ($f) = @_; my (%k, @bad); open my $h, "<", $f or die "$f: $!";
    while (<$h>) { s/\r?\n$//;
      if (/^(<<<<<<<|=======|>>>>>>>)(\s|$)/) { push @bad, "$f:$.: a merge conflict marker" }
      elsif (/^([a-z][a-z0-9-]*)\s*=/) { $k{$1} = 1 }
      elsif (!/^(\s|#|\}\s*$|$)/) { push @bad, "$f:$.: does not parse: " . substr($_, 0, 60) } }
    return (\%k, \@bad) }
  my ($en, $bad) = read_ftl("crates/i18n/locales/en.ftl"); print "$_\n" for @$bad;
  for my $f (sort glob "crates/i18n/locales/*.ftl") { next if $f =~ /\/en\.ftl$/; my ($k, $b) = read_ftl($f); print "$_\n" for @$b;
    my @miss = grep { !$k->{$_} } sort keys %$en;
    print "$f: " . @miss . " missing: " . join(", ", @miss[0 .. ($#miss < 7 ? $#miss : 7)]) . (@miss > 8 ? ", ..." : "") . "\n" if @miss } ')
[ -z "$ftl" ] || fail "locales: every one parses and translates every message in en.ftl" "$ftl"
english=$(git ls-files 'apps/desktop/src/*.rs' | xargs perl -CSD -ne '
  BEGIN { @sinks = (".help(", ".label(", ".description(", ".placeholder(", "text(", "Button::new(", "IconButton::new(", "Dialog::new(", "chrome::dialog(", "chrome::dialog_closable(", "PopupItem::new(",
    "SegmentedControl::new(&[", "Popover::new(", "error = Some(", "set_error(s, ", "notes.push(", ".submenu(", "Failure::new(", "notice(");
    %id_first = map { $_ => 1 } ("Dialog::new(", "chrome::dialog(", "chrome::dialog_closable(", "PopupItem::new(", "Popover::new(") }
  $in_test = 1 if /^\s*#\[cfg\(test\)\]/; if ($in_test) { $in_test = 0, close ARGV if eof; next }
  if (/^\s*\/\//) { close ARGV if eof; next }
  for my $s (@sinks) { my $from = 0;
    while ((my $at = index($_, $s, $from)) >= 0) { $from = $at + length $s;
      next if $s =~ /^[A-Za-z]/ && $at > 0 && substr($_, $at - 1, 1) =~ /\w/;
      my $rest = substr($_, $from);
      next if $s eq "text(" && $rest !~ /^\s*("|format!\(|if )/;
      my ($depth, $n, $i) = (1, 0, 0);
      while ($i < length $rest) { my $c = substr($rest, $i, 1);
        if ($c eq "(") { $depth++ } elsif ($c eq ")") { last if --$depth == 0 }
        elsif ($c eq "\"") { my $start = $i; my $lit = ""; $i++;
          while ($i < length $rest) { my $d = substr($rest, $i, 1);
            if ($d eq "\\") { $lit .= substr($rest, ++$i, 1) } elsif ($d eq "\"") { last } else { $lit .= $d } $i++ }
          my $before = substr($rest, 0, $start); $before =~ s/\s+$//;
          my $not_words = $before =~ /(=|keycap\(|label\()$/;
          print "$ARGV:$.: \"$lit\"\n" if !($n == 0 && $id_first{$s}) && !$not_words && $lit =~ /\p{L}/ && $lit ne "Esc" && $lit !~ /^\{/;
          $n++ }
        $i++ } } }
  close ARGV if eof;')
[ -z "$english" ] || fail "English written into the interface: add it to crates/i18n/locales/en.ftl and use reader_i18n::t" "$english"

# 4. One Rune: every anomalyco/rune dependency names the same rev.
revs=$(git grep -h -o -E 'anomalyco/rune"?, rev = "[0-9a-f]+' -- '*Cargo.toml' | sed 's/.*rev = "//' | sort -u)
[ "$(printf '%s\n' "$revs" | grep -c .)" -le 1 ] || fail "more than one Rune rev" "$revs"

# 5. No build output, and no benchmarks, tracked.
built=$(git ls-files | grep -E '(^|/)(target|dist)/|\.(o|a|rlib|dylib|so|dll|exe|pdb)$')
[ -z "$built" ] || fail "build output tracked" "$built"
bench=$(git ls-files | grep -i -E '(^|/)bench(es)?/|(^|/)scripts/[^/]*bench')
[ -z "$bench" ] || fail "benchmarks tracked" "$bench"

# 8. Adobe's PDF editor isn't named anywhere in the tree (code, comments, tests, docs, scripts),
# any case; vendor/ (others' code) and binary files (a PDF's own producer string) aside. The
# pattern is spelled so this line doesn't match itself.
named=$(git grep -n -i -I -E 'acro[b]at' -- . ':!vendor')
[ -z "$named" ] || fail "Adobe's PDF editor named (AGENTS.md: say what the behaviour is, or name another app)" "$named"

# 9. The product's former name isn't named anywhere in the tree (code, comments, tests, docs,
# scripts), any case, binary files too; the pattern is spelled so this line doesn't match itself.
old=$( { git grep -I -i -l -E 'derr[i]nger' -- .; git grep -a -i -l -E 'derr[i]nger' -- .; } | sort -u)
[ -z "$old" ] || fail "the product's former name in the tree" "$old"

# 11. One Psychoscript: every anomalyco/psychoscript dependency names the same rev (reader-js's,
# and a precompiled prelude's build must match it).
ps=$(git grep -h -o -E 'anomalyco/psychoscript"?, rev = "[0-9a-f]+' -- '*Cargo.toml' | sed 's/.*rev = "//' | sort -u)
[ "$(printf '%s\n' "$ps" | grep -c .)" -le 1 ] || fail "more than one Psychoscript rev" "$ps"

# 12. The browser app never carries OCR: text recognition is its own module (crates/ocr-wasm),
# fetched when it is asked for, and its models are downloaded from the release service, never
# tracked. The offline list must leave the module and models to the worker.
browser_ocr=$(cargo tree -q -p "$LOWER-desktop" --no-default-features --target wasm32-unknown-unknown -e normal,build --prefix none 2>&1 |
  grep -E '^(reader-ocr|reader-ocr-wasm|rten|rten-[a-z0-9-]+) ')
[ -z "$browser_ocr" ] || fail "the browser build depends on OCR" "$browser_ocr"
models=$(git ls-files | grep -E '\.(onnx|onnx\.br|rten)$')
[ -z "$models" ] || fail "model binaries tracked" "$models"
served=$(grep -c 'rel.parts\[0\] in ("ocr", "models")' scripts/web.sh || true)
[ "$served" -ge 1 ] || fail "scripts/web.sh's offline list doesn't exclude the OCR module and models" "served() in scripts/web.sh"

# 13. GitHub Releases and the app read the same concise notes.
version=$VERSION
# A prerelease (0.1.0-alpha.1) has the notes of the version it leads to.
numbers=${version%%-*}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta)\.[1-9][0-9]*)?$ && $version = "$(pkg_version apps/cli/Cargo.toml)" ]] ||
  fail "apps/desktop and apps/cli must have the same X.Y.Z or X.Y.Z-alpha.N version"
[ -s "docs/releases/$numbers.md" ] || fail "missing or empty release notes: docs/releases/$numbers.md"
notes=$(perl -CSD -e '
  my $brand = shift;
  for my $file (glob "docs/releases/*.md") {
    die "$file: expected X.Y.Z.md\n" unless $file =~ m{/\d+\.\d+\.\d+\.md$};
    open my $fh, "<", $file or die "$file: $!\n";
    my ($title, $sections, $bullets) = (0, 0, 0);
    while (<$fh>) {
      s/\s+$//;
      next if /^$/;
      my $where = "$file:$.";
      die "$where: prohibited name\n" if /(?:\Q$brand\E|acro[b]at|derr[i]nger)/i;
      die "$where: GitHub takes \@name for a person, and lists them as a contributor\n" if /(?<![\w.])\@\w/;
      die "$where: no emoji\n" if /[\p{Extended_Pictographic}\p{Regional_Indicator}\x{FE0F}\x{20E3}]/;
      die "$where: no commit dumps\n" if m{\b[0-9a-f]{7,64}\b|/(?:commit|compare)/|^- (?:Merge pull request|git log|Full Changelog)\b}i;
      if (!$title) {
        die "$where: expected # title (up to 60 characters)\n" unless /^# \S.{0,59}$/;
        $title = 1;
      } elsif (/^## \S.{0,59}$/) {
        die "$where: section has no bullets\n" if $sections && !$bullets;
        ++$sections;
        $bullets = 0;
      } elsif ($sections && /^- \S.{0,139}$/) {
        ++$bullets;
      } else {
        die "$where: expected ## heading (up to 60 characters) or - bullet (up to 140)\n";
      }
      die "$where: limit of four sections with four bullets each\n" if $sections > 4 || $bullets > 4;
    }
    close $fh;
    die "$file: each release needs sections with bullets\n" unless $bullets;
  }' "$NAME" 2>&1) || fail "release notes" "$notes"

# 14. One integration test binary per crate (excluding vendor/): every Cargo
# integration test target links the crate graph again, multiplying link time and target/ size.
# New integration tests belong as modules under tests/it/main.rs.
test_sprawl=$(perl -e '
  use File::Find;
  sub norm {
    my ($p) = @_;
    $p =~ s{\\}{/}g;
    $p =~ s{/+}{/}g;
    1 while $p =~ s{(?:^|/)\./}{/};
    $p =~ s{^/}{};
    $p =~ s{^\./}{};
    return $p;
  }
  my @manifests;
  find({
    wanted => sub {
      if (-d $_ && $_ ne "." && (/^\./ || /^(?:vendor|target(?:[-_].*)?|node_modules)$/)) {
        $File::Find::prune = 1;
        return;
      }
      push @manifests, $File::Find::name if $_ eq "Cargo.toml";
    },
  }, ".");
  for my $m (sort @manifests) {
    (my $dir = $m) =~ s{/Cargo\.toml$}{};
    $dir =~ s{^\./}{};
    my $tdir = $dir eq "." ? "tests" : "$dir/tests";
    my $autotests = 1;
    my @explicit_tests;
    if (open my $h, "<", $m) {
      my $section = "";
      my $cur;
      my $in_inline_test;
      my $inline_buf = "";
      my $flush_inline = sub {
        while ($inline_buf =~ /\{([^}]*)\}/g) {
          my $body = $1;
          my %t;
          $t{name} = defined $1 ? $1 : $2 if $body =~ /\bname\s*=\s*(?:"([^"]+)"|\x27([^\x27]+)\x27)/;
          $t{path} = defined $1 ? $1 : $2 if $body =~ /\bpath\s*=\s*(?:"([^"]+)"|\x27([^\x27]+)\x27)/;
          push @explicit_tests, \%t;
        }
        $in_inline_test = 0;
        $inline_buf = "";
      };
      while (<$h>) {
        s/^((?:[^"\x27#]|"[^"]*"|\x27[^\x27]*\x27)*)#.*/$1/;
        if ($in_inline_test) {
          $inline_buf .= " " . $_;
          $flush_inline->() if $inline_buf =~ /\]/;
          next;
        }
        if (/^\s*\[\[\s*test\s*\]\]\s*$/) {
          $section = "test";
          $cur = {};
          push @explicit_tests, $cur;
        } elsif (/^\s*\[\[\s*([^\[\]]+?)\s*\]\]\s*$/) {
          $section = $1;
          undef $cur;
        } elsif (/^\s*\[\s*([^\[\]]+?)\s*\]\s*$/) {
          $section = $1;
          undef $cur;
        } elsif ($section eq "" && /^\s*test\s*=\s*\[(.*)$/) {
          $in_inline_test = 1;
          $inline_buf = $1;
          $flush_inline->() if $inline_buf =~ /\]/;
        } elsif ($section eq "package" && /^\s*autotests\s*=\s*false\b/) {
          $autotests = 0;
        } elsif ($cur && /^\s*(name|path)\s*=\s*(?:"([^"]+)"|\x27([^\x27]+)\x27)/) {
          $cur->{$1} = defined $2 ? $2 : $3;
        }
      }
    }
    my %bins;
    if ($autotests && -d $tdir) {
      for my $f (sort glob("$tdir/*.rs"), sort glob("$tdir/*/main.rs")) {
        $bins{norm($f)} = 1;
      }
    }
    for my $t (@explicit_tests) {
      if (defined $t->{path}) {
        my $p = $dir eq "." ? $t->{path} : "$dir/$t->{path}";
        $bins{norm($p)} = 1;
      } elsif (defined $t->{name}) {
        my $p1 = norm("$tdir/$t->{name}.rs");
        my $p2 = norm("$tdir/$t->{name}/main.rs");
        my $p = -f $p1 ? $p1 : (-f $p2 ? $p2 : "$m:[[test]] name=$t->{name}");
        $bins{$p} = 1;
      } else {
        $bins{"$m:[[test]]#" . scalar(keys %bins)} = 1;
      }
    }
    my @list = sort keys %bins;
    if (@list > 1) {
      print "$dir: " . scalar(@list) . " integration test binaries (" . join(", ", @list) . ")\n";
    }
  }
')
[ -z "$test_sprawl" ] || fail "more than one integration test binary in a crate (fold into tests/it/main.rs)" "$test_sprawl"

# 15. Every crate the apps link (the setup's and the Safari shell's too, on any platform) names its licence:
# About lists it, and the packages' THIRD-PARTY-NOTICES.txt (scripts/third-party-notices.py)
# prints its texts.
unlicensed=$(cargo tree -q -p "$LOWER-desktop" -p "$LOWER-cli" -p "$LOWER-safari" -p "$LOWER-setup" -e normal --target all --prefix none -f '{p}	{l}' 2>&1 |
  awk -F '\t' 'NF && $2 == "" { sub(/ \(\*\)$/, "", $1); print $1 }' | sort -u)
[ -z "$unlicensed" ] || fail "crates without a licence expression (THIRD-PARTY-NOTICES.txt needs one)" "$unlicensed"

# 16. The library's lints are one list in fifteen places (docs/dev/rust.md): our crates' Cargo.toml and
# the two apps' library modules. Not `[workspace.lints]`: Cargo then warns about every crate
# without a `[lints]` of its own, upstream's nearly all: 29 warnings building the CLI.
lints() { # <file>: the clippy lints it turns on
  case "$1" in
    *.toml) awk '/^\[/{on = $0 == "[lints.clippy]"} on && / = "warn"$/{print $1}' "$1" ;;
    *) awk '/^#!\[warn\(/{on = 1} /^\)\]/{on = 0} on' "$1" | sed -n 's/^ *clippy::\([a-z_]*\),*$/\1/p' ;;
  esac | LC_ALL=C sort
}
uneven=$(for f in crates/{lookup,files,library-pdf,library-zotero,ref-formats,state,connector,default-app,trash,skill,ref-styles,styles}/Cargo.toml apps/{cli/src/cmd,desktop/src}/library/mod.rs; do
  # What may differ: the CLI prints, and the app's module also keeps stderr quiet.
  # The patterns' opening brackets: macOS's bash 3.2 takes a `)` alone here for the end of `$(`.
  case "$f" in (apps/cli/*) but='^. *print_stdout$' ;; (apps/desktop/*) but='^. *print_stderr$' ;; (*) but='^$' ;; esac
  diff <(lints crates/library/Cargo.toml) <(lints "$f") | grep '^[<>]' | grep -v "$but" | sed "s|^<|$f lacks|; s|^>|$f alone has|"
done)
[ -z "$uneven" ] || fail "the library's lints differ (docs/dev/rust.md: change all fifteen)" "$uneven"

# 18. Text that can be selected says in which colour: Rune's own is a white wash, which nobody sees on
# a light page.
unseen=$(git ls-files 'apps/desktop/src/*.rs' | tr '\n' '\0' | xargs -0 grep -nF '.selectable(true)' | grep -vF '.selection_color(' || true)
[ -z "$unseen" ] || fail "selectable text whose selection can't be seen in the light theme (add .selection_color(k.selection()))" "$unseen"

# 17. Only a warning: what we leave out of upstream's tree (scripts/left-out.txt) and a merge brought
# back, and upstream's release notes, which the app would show as its own: any version past ours.
back=$(grep -vE '^(#|$)' scripts/left-out.txt | tr '\n' '\0' | xargs -0 git ls-files --)
back+=$(git ls-files 'docs/releases/*.md' | while IFS= read -r f; do
  v=$(basename "$f" .md)
  [ "$(printf '%s\n' "$v" "$numbers" | sort -V | tail -1)" = "$numbers" ] || printf '\n%s' "$f"
done)
back=$(printf '%s\n' "$back" | sed '/^$/d')
if [ -n "$back" ]; then
  printf 'WARN  %s of upstream'"'"'s files that we leave out are back (scripts/left-out.txt): look, then git rm them or drop their line\n' "$(printf '%s\n' "$back" | grep -c .)"
  printf '%s\n' "$back" | head -20 | sed 's/^/      /'
  [ "$(printf '%s\n' "$back" | grep -c .)" -le 20 ] || echo "      ..."
fi

[ "$fails" -eq 0 ] && echo "guardrails: ok" || { echo "guardrails: $fails failed"; exit 1; }
