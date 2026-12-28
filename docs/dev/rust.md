# 兰亭：Rust 写法

文献库这部分代码怎么写。改文献库的 Rust 代码之前先读这份。

## 工具链

- Rust 的版本钉在 `rust-toolchain.toml`，工作区的 `rust-version` 和它一致。现在是 1.101.0。
- 上游把版本钉在 Rune 用的那一版。兰亭可以比它新：新版本的语言特性、标准库 API 和 lint 对文献库的代码有用（见下一节），而 Rune 和上游的代码在更新的编译器上照样能编。不能比上游旧。
- 合并上游时这两处如果冲突，取版本高的那个。
- 升版本时要重新过一遍的东西：
  - `cargo clippy --workspace --release --all-targets -- -D warnings`。新版 clippy 会多报，上游的代码也会被报到。上游的代码里只在被报的那一个函数上加一条 `#[allow]` 和一句原因，不改写它；我们自己的代码照改。
  - 全部测试。Cargo 可能改构建目录的布局（1.100 改过一次），测试里找命令行可执行文件的办法不能依赖它在第几层目录。
  - 规格 13.1 的几个速度数字，用显卡测。
  - 新旧两版 clippy 各跑一次 `clippy-driver -W help`，比较每条 lint 的默认级别。clippy 会把默认开的 lint 挪进 pedantic 或 nursery，挪走以后它就不再报了，升级时没有任何提示（见“非默认 lint”里的 `overly_complex_bool_expr` 和 `search_is_some`）。
  - 发布说明里的“Compatibility Notes”，对照下一节“这几版改了的行为”逐条看。
  - 发布说明里写着“已稳定”的 API，用之前让编译器认一次：临到发布又撤回的，说明里不一定删掉（1.101 的 `Result::into_ok`、`into_err`）。clippy 的 changelog 常常比发布晚，那时看两版 `-W help` 的差别和它合并的 PR。
- 钉版本时取那个小版本的最后一个补丁版。1.96.1、1.97.1、1.98.1、1.99.1 修的都是编译器生成错误代码的问题，1.100.1 修的是有些类型没被认出实现了 `Iterator`。1.101 到 2026-12-25 还没有补丁版，出了就跟上。
- 用 rustup 的 `cargo`（`~/.cargo/bin/cargo`）。系统自带的 `cargo` 不看这个文件。

## 接口

各个 crate 的接口照发布的标准设计（所有者 2026-12-28 定）：只给自己用的 crate，文档可以少写，接口可以常变，设计不能将就。

- **外面的人会拿来比较的词，是一个枚举。** 出了什么错（`ErrorKind`、`ProblemKind`）、标注的种类（`MarkKind`）、阅读状态都是。字符串只在读写文件和输出 JSON 时出现，经过它的 `as_str`（错误是 `code`）和 `parse`；别人写的、我们不认识的词照原样留着。
- **要先锁好才能调用的函数，第一个参数是那把锁。** 每种锁有自己的类型，记着锁的是哪里（`guard.rs`），所以忘了锁、拿错了锁都编不过；只有拿的是别的项目的锁要到运行时才知道，调试版会停下来。没有锁也对的情况，如试运行，写成 `Option`。
- **返回的几样东西，看类型分不出谁是谁的，用有名字的结构或枚举。** 两个 `PathBuf`、两个 `bool`、两个列表都算；“原来在这里，现在在那里”一律是 `tree::Move`。`Result<(String, Entry)>` 这样类型自己说清楚了的，照旧用元组。
- **加一样的时候，先看别处有没有同一个意思的类型。** 它在用它的几个 crate 都够得着的最底下那个里。

## 语言特性和 API

按用途分。每条写的是：它是什么，哪一版进来的，用在我们代码的哪里，为什么比原来的写法好。写新代码时先在这里找有没有现成的。

### `Option`、`Result`、`bool` 的收尾

- **`Option::map_or_default`、`Result::map_or_default`（1.98）。** 有值就算一下，没有就用类型的默认值。原来写成 `.map(f).unwrap_or_default()`，是两步，中间多一个 `Option`。文献库里到处是“这个字段可能没有，没有就当空”：

  ```rust
  // 原来
  self.get("author").map(|v| names::parse(&v.latex())).unwrap_or_default()
  // 现在
  self.get("author").map_or_default(|v| names::parse(&v.latex()))
  ```

  代码里到处是这个写法。要的默认值不是 `Default::default()` 时，用 `map_or`、`map_or_else`。

- **`bool::ok_or_else`、`bool::ok_or`（1.98）。** 条件成立就是 `Ok(())`，不成立就是这个错误。用在函数最后一步是一个检查的地方：状态库的 `check_hash`、`finish_task`、`fail_task`，假网络的 `offline` 检查，应用里“附件是只读的”那个守卫。原来是 `if ok { Ok(()) } else { Err(…) }`，或者 `if !ok { return Err(…); } Ok(())`。检查在函数中间、后面还有别的语句时，不用它，照旧提前返回。

- **`Option::take_if`（1.80）、`Result::inspect_err`（1.76）、`Option::transpose`。** 分别代替“先看一眼再 `take`”、“`map_err` 的闭包只为了记一行日志”、“`match` 里把 `Option` 拆开又原样包回去”。比如：剪切的条目粘贴过一次，剪贴板里的那一份就去掉；阅读架上打不开的论文记一行，`lib copy --from` 的参数。

### 字符串去头去尾

- **`str::trim_prefix`、`str::trim_suffix`、`Path::trim_prefix`（1.100）。** 有这个前缀（后缀）就去掉一次，没有就原样返回。原来写成 `s.strip_prefix(p).unwrap_or(s)`，`s` 要写两遍，所以前面常常还要多一个 `let`：

  ```rust
  // 原来
  dir.strip_prefix(&p.root).unwrap_or(dir).to_string_lossy()
  // 现在
  dir.trim_prefix(&p.root).to_string_lossy()
  ```

  用在把路径变成相对于项目根的路径（`lib check`、扫描报的问题、CLI 的输出），和 arXiv 编号、DOI、标题的清理。注意它和 `trim_start_matches` 不一样：`trim_start_matches` 会把重复的前缀全去掉，`trim_prefix` 只去一次。去一次才是本意的地方（`v2` 的 `v`、路径前缀）用 `trim_prefix`。

- **`str::strip_circumfix`（1.98）。** 前缀和后缀都有才去掉，返回 `Option`。用在 `<key>v2.pdf` 这样的文件名、MARC 里用 `[]` 或 `()` 括起来的值、查回来的标题里 `<i>` 这样的标签。原来是两次 `strip_` 连着 `?`，或者数字符个数再掐头去尾。

- **`str::floor_char_boundary`（1.91）、带谓词的 `split_once`。** 键太长要截断时，`s.get(..s.floor_char_boundary(max))` 截在字符边界上，不用自己往回找。`split_once(char::is_whitespace)` 代替“找到第一个空白的位置，再按位置切两半”。两者都不会切在多字节字符中间，和 `string_slice` 那条 lint 的要求一致。

- **切片的 `split_once`、`rsplit_once`（1.101）。** 和字符串的同名方法一样，在第一个（最后一个）满足条件的元素处切成两半，那个元素不在任何一半里，没有就是 `None`。代替“`position` 找到下标，再 `get(..i)`”。用在 Windows 上读程序名：系统填好的 UTF-16 缓冲区，取第一个 0 之前的部分（`crates/default-app`）。只要前一半、而且没有分隔符时要整个切片的地方，仍然用 `split(…).next()`，如 ISO 2709 记录的目录。

### 出错时把做了一半的事收拾掉

- **`std::mem::DropGuard`（1.100）。** 把一个值和一个闭包包在一起，离开作用域时不管走哪条路（正常返回、`?`、panic）都会运行闭包；事情做成了就 `DropGuard::dismiss(guard)`，闭包不再运行。原来每个这样的地方都要自己写一个结构体和一个 `Drop`。最早的两处：

  - 添加条目（`ingest`）：下载到临时文件、在暂存文件夹里把条目拼好，中间任何一步失败都要把它们删掉。原来的 `Cleanup` 结构体（带一个 `keep()`）没有了，现在是 `hidden.rs` 的 `file()` 和 `folder()`，返回 `Hidden`（`DropGuard<PathBuf, fn(PathBuf)>`），离开作用域就删掉。
  - 状态库的事务（`engine.rs` 的 `tx`）：

    ```rust
    // 原来：成功和失败两条路上各写一遍 ROLLBACK
    match f(self) {
        Ok(v) => {
            if let Err(e) = self.batch("COMMIT") {
                self.batch("ROLLBACK").unwrap_or_default();
                return Err(e);
            }
            Ok(v)
        }
        Err(e) => {
            self.batch("ROLLBACK").unwrap_or_default();
            Err(e)
        }
    }
    // 现在：只写一遍，`f` 里 panic 也会回滚
    let undo = DropGuard::new((), |()| self.batch("ROLLBACK").unwrap_or_default());
    let v = f(self)?;
    self.batch("COMMIT")?;
    DropGuard::dismiss(undo);
    Ok(v)
    ```

  以后凡是“失败了要撤销”的地方都用它，不再手写 `Drop`。拿着它的变量要有名字（`_count` 也行），不能是 `_`：`let _ = DropGuard::new(…)` 当场就运行闭包。从 1.101 起 rustc 会拦下这种写法（`let_underscore_drop_guard`，默认 `deny`）。

- **`File::lock`（1.89）：文件关了锁就放了。** 标注文件的写入要先锁住条目文件夹。原来有一个 `DirLock` 结构体，`Drop` 里调 `unlock`。其实不需要：锁跟着打开的文件走，文件一关锁就没了。现在锁都在 `crates/library/src/guard.rs`：`guard::item(dir)` 返回 `ItemFolder`，里面就是打开的 `File`，没有 `Drop`；拿着它就是拿着锁，要锁好才能做的函数也要它作参数（见“接口”）。别的程序占着时会等，等太久就报 `project_busy`。

### 集合

- **`Vec::from_fn`（1.100）。** 按下标造一个 `Vec`，代替 `(0..n).map(f).collect()`。用在识别器读前几页的文字，和扫描时并行结果的占位。
- **`Vec::extract_if`（1.87）。** 把满足条件的元素取出来，其余留下。废纸篓的倒计时原来是 `while i < len` 加 `remove(i)`，自己管下标，20 行；现在取出到期的那几批，剩下的里面求最近的一个时间，9 行。
- **`Vec::try_remove`（1.101）。** 下标在范围里就取出那个元素，不在就是 `None`，不 panic。代替“先看是不是空的（下标够不够），再 `remove`”：检查和取出是同一步，不会只改了其中一处。

  ```rust
  // 原来
  if was.next.is_empty() {
      return Some(was);
  }
  let (w, to) = was.next.remove(0);
  // 现在
  let Some((w, to)) = was.next.try_remove(0) else { return Some(was) };
  ```

  用在应用里排着队的保存和提问、拖动文件标签，和找回没保存的文献文件。下标刚由 `position` 找到的，照旧用 `remove`。
- **`slice::chunk_by`（1.77）。** 按相邻元素的关系分段。识别器把一行字在标点处切成词，原来每段攒一个 `Vec`。
- **`retain`（`HashMap`、`String`）、`rotate_left`。** 代替“筛一遍收集成新的再赋回去”和“取出第一个再推到最后”。

### 字节变成字符串

- **`String::from_utf8_lossy_owned`（1.99）。** 手里已经有 `Vec<u8>`，要一个 `String`，不合法的字节换成 U+FFFD。原来写 `String::from_utf8_lossy(&b).into_owned()`，内容合法时也要整个复制一遍；新的在合法时直接用原来的缓冲区。用在假网络读回复、读 Zotero 的配置和笔记、浏览器服务解码标题这些地方。真网络那边读回复时本来就按 `String` 读，不经过这一步。

### 路径、开关、静态量

- **`Path::is_empty`（1.98）。** 代替 `p.as_os_str().is_empty()`。`Path::parent()` 对 `a.pdf` 返回的是空路径而不是 `None`，所以“父目录为空就用当前目录”这种判断有好几处。
- **`String::from_utf16le`、`from_utf16be`（1.98）。** 直接从字节读 UTF-16，不用自己两个两个拼。用在读 UTF-16 的文献文件（`crates/ref-formats`）。
- **`bool::toggle`（1.100）。** `x.toggle()` 代替 `x = !x`，路径长的时候不用写两遍。
- **`LazyLock`（1.80）。** 第一次用到时才初始化的静态量。能在编译时建好的不用它：监视打开着的文件的那张表（`WatchedFiles`）就是普通的 `static`，一开始是空的，不必到处处理“还没初始化”。`ref-formats` 的正则用 `pattern::re(&CELL, "…")`（`OnceLock`）：模式写在用它的那一行，比挪到文件顶上的 `LazyLock` 好读。`library-pdf` 的 `preview.rs` 有几个，放在文件顶上，用 `LazyLock`。
- **`SyncView`（1.101）。** 里面的值是不是 `Sync` 都算 `Sync`，代价是只能用 `&mut` 碰它。用在一个标记里：锁住项目的 `Projects` 只能在拿锁的那个线程上放，但别的线程可以看，写成 `PhantomData<SyncView<*const ()>>`，不用 `unsafe`。原来借 `PhantomData<MutexGuard<…>>` 来说这件事，clippy 会当它真是互斥锁，报“拿得太久”。我们的 `Mutex` 都是几个线程真的在共用，换不成它。
- **`LocalKey::set`、`with_borrow`（1.73）。** 线程局部的 `RefCell` 直接 `KEY.set(v)`、`KEY.with_borrow(f)`，不用 `with(|c| *c.borrow_mut() = v)`。

### let 链（1.88，2024 版）

`if let Some(x) = a && cond && let Some(y) = b { … }`。代替 `if let` 里再套 `if`，和为了把两个条件写在一起而造的元组模式 `if let (Some(m), true) = (m.as_ref(), sane)`。代码里到处在用；条件之间是“并且”的关系时都这样写。

### 少做事的几种写法

这几条不是新 API，是热路径（扫描、列表、过滤、导出、写标注文件）上反复出现的情况。括号里的数字是 5,000 条的项目上这样写省下的时间，用来说明量级。

- **多数时候不用复制，就返回 `Cow`。** BibTeX 字段的值绝大多数只有一段（`{…}` 或 `"…"`），`Value::latex()` 原来每次都拼一个新 `String`，现在一段的时候借用。
- **先看是不是已经好了。** `latex::clean` 最后要转成 NFC，但几乎所有文字本来就是 NFC；先 `is_nfc` 查一下（查表），是就原样返回。`key::fold_search` 对纯 ASCII 直接转小写，不走 Unicode 分解（5,000 个标题 2.66 ms → 0.075 ms）。
- **切开以后借用，不要每段一个 `String`。** 作者名按 `and`、逗号、空格切三层，原来每层的每一段都分配；现在都是 `&str`，只有最后的 `Person` 是新分配的（3.95 ms → 2.60 ms）。
- **只为了改一个字段，不要克隆整个结构。** `lib bib` 导出时每个条目的键要换成文件夹名，原来克隆整个 `Entry` 再改键；现在是 `Entry::to_canonical_as(key)`（19.8 ms → 15.4 ms）。写标注文件时原来把每条标注的字段克隆进一个新对象再写，现在按排好的顺序直接写（2,000 条标注 3.67 ms → 1.74 ms）。
- **只在出错时才造错误信息。** 解析器的 `expect(b'=', &format!("= after {name}"))` 每个字段都格式化一次，成功时白做；参数改成 `impl Display`，传 `format_args!(…)`，出错时才真的格式化。
- **能从已有的数据答出来，就不要先造一个列表。** 表格的一行要知道“有没有附件、在不在盘上”，原来先造出整个附件列表再看；现在直接看 `files` 和 `lock`。

这几条合起来，5,000 行的表格数据从 27 ms 降到 16 ms。扫描里读盘的那部分（47 ms）不受这些写法影响，它花在读文件上。

### 成品里不带本机的路径

- **Cargo 的 `trim-paths = "object"`（1.101）。** 编进程序的源文件路径改成 `.`、`/cargo/…`、`/rustc/…` 开头，不再是构建者的主文件夹。原来在自己电脑上构建的应用里有 4,674 处带用户名的路径，命令行里有 2,089 处，现在都是 0，两个文件各小约 0.1 MB；日志里 panic 的位置也不再带出这些路径。写在工作区 `Cargo.toml` 的 `[profile.release]`，发布用的 `dist` 和两个 wasm 配置继承它；`dev` 不开，调试时路径照旧。它只管 Rust 的源文件路径，链接器自己写进去的不归它管；如果以后给发布版加调试信息，Cargo 会在旁边写一个 `*.trim-paths.json`，里面是本机路径，不能打包发出去。

### 看过但不用的

这几版里比较显眼、但不适合这份代码的东西。以后情况变了再回来看。

- **`fmt::NumBuffer`、整数的 `format_into`（1.98）**：不分配地把整数写成文本。标注文件里的数字读进来就按原文保存、原样写回（`Json::Num(String)`），热路径上没有成批格式化整数的地方。
- **新的 `core::range::Range` 等（1.96，是 `Copy`）、`str::substr_range`（1.98）**：解析器里的位置是自己数的字节下标，存成 `(usize, usize)`，用的时候 `s.get(a..b)`。换成新类型不少写一个字，也不会少出错。
- **`assert_matches!`（1.96）**：测试几乎全是跑一遍命令行再比较输出的 JSON 和文字，没有对着枚举做模式匹配的断言。
- **`!` 类型和 `Infallible = !`（1.100）**：“不会失败的 `Result`”只有一处（`annotate.rs` 的 `modify`），没有不返回的函数。
- **`Allocator` API、`conjure_zst`、C 可变参数、浮点的 `algebraic_*`（1.98 到 1.100）**：前三个要 `unsafe` 或者是 FFI，这几个 crate 禁了 `unsafe`。`algebraic_*` 允许编译器改变浮点运算的结果，而标注的坐标是要写进文件的，同样的输入必须写出同样的数。
- **`String::into_chars`（1.101）**：拿走 `String` 的字符迭代器。我们的 `chars()` 都是在还活着的字符串上当场用完，没有要把迭代器带出函数的地方，换了也不少分配。
- **`#[optimize(size)]`、`#[optimize(speed)]`（1.101）**：给单个函数定优化的方向，只是提示。应用和 CLI 本来就按速度优化，没有量出哪个函数需要它。
- **`fmt` 各个 `Debug` 辅助类型的 `field_with`、`entry_with` 等，`CStr::display`，`NonZero` 的引用和数组转换，`funnel_shl`，指针的 `cast_slice`、`try_cast_aligned`（1.101）**：没有手写的 `Debug`，没有 `CStr`，也没有对应的运算；指针那几个是给 `unsafe` 用的。
- **`Result::into_ok`、`into_err`**：1.101 的发布说明里有，但发布前两天撤回了，仍然不稳定。
- **Cargo 的 `build.profile`、`install.profile`（1.101）**：改默认用哪个 profile。脚本和 CI 都明写 `--profile`、`--release` 或者就要 dev，不改默认。
- **`fs::set_times`（1.99）、`VecDeque::retain_back`、`Arc::map`、`Box::map`（1.100）、`bit_width`（1.97）**：没有对应的用处。我们不改文件时间。
- **Cargo 的 `build.warnings`（1.97）**：可以代替 `-D warnings`。CI 的命令和上游共用，不单独改。
- **Cargo 的 `min-publish-age`（1.100）**：新发布的依赖版本先放几天再用。这是整个工作区的设置，要和上游一起定，不在文献库这里定。

### 这几版改了的行为

1.96 到 1.101 的发布说明里和我们的代码有关的行为变化，以及由此定下的规矩。

- **`{:?}` 打印字符串时转义的字符变多了（1.98、1.100）。** 我们用 `{:?}` 打印字符串的地方几乎都在给人看的错误信息里（`"{name:?} isn't a path inside the item folder"`），没有一处写进文件或 JSON 的字段。规矩：`{:?}` 的输出会随版本变，不能用它生成任何要存盘或者要被程序读的内容。
- **标准库换成了 Unicode 18（1.100）。** `char::is_alphanumeric`、`to_lowercase` 的结果对新收的字符会变。搜索用的折叠文本和查重索引都用到它们，但都是每次运行现算的，不存盘；引用键只在生成时算一次，之后就是文件夹的名字，不会重算。规矩：依赖 Unicode 表算出来的东西，不存下来留着以后和新算的比。
- **`ENOTSUP` 现在是 `ErrorKind::Unsupported`（1.100）。** 文件夹的锁（`guard.rs` 的 `wait`）只分“别人占着”和别的错误：占着就等，别的错误（不支持锁的网络盘）就不加锁照常写。不受影响。
- **Cargo 的构建目录布局（1.100）。** 见上一节：测试从自己的位置一层层往上找可执行文件，不假定层数。
- **Cargo 默认报没用到的依赖（1.100，`cargo::unused_dependencies`）。** 见“非默认 lint”。
- **链接器的输出默认显示了（1.97，`linker_messages`）。** 有的链接器每次链接都会多一条 `linker stdout` 的警告。它不在 `warnings` 组里，`-D warnings` 不会因此失败。不要为了它去改上游的 `Cargo.toml`。
- **符号名改用 v0 方案（1.97）。** 回溯和性能分析工具里的函数名写法变了，代码不依赖它。
- **Cargo 抓 git 依赖默认用 `git` 命令（1.101）。** Rune 等 65 个包来自 git。没装 `git` 时 Cargo 退回内置的实现，给一条警告；以后的版本可能不再退回。`scripts/release-linux.sh` 里编静态 CLI 的 `debian:12` 容器装了 `git`。
- **表达式上的 `#[cfg]`，去掉它会使语法不成立的，现在在哪个平台上都报错（1.101）。** 原来条件成立的平台能编，别的平台才报错。我们的代码里没有这种写法。
- **Nix 的包和 shell 用 nixpkgs 的 Rust**，比 `rust-version` 旧时 Cargo 会报错停下。升版本后要等 nixpkgs 也有了，再 `nix flake update`。2026-12-29 nixpkgs 还只有 1.100，所以 `nix build` 现在编不过，两份 README 里都说了。等它有了 1.101，更新 `flake.lock`，再去掉 README 里的那句。
- **`cargo run` 不再把 `OUT_DIR` 传给运行的程序（1.101）。** 只有各个 `build.rs` 读它，不受影响。
- **和 `Ord` 有关的几处（`BTreeMap::append` 1.96、`derive(PartialOrd)` 1.98、`Iterator::min`/`max` 1.100）** 只影响 `Ord` 和 `PartialOrd` 写得不一致的类型。我们的代码里没有手写的 `Ord`，全是派生的。

## 非默认 lint

clippy 默认那一套之外，文献库的代码还开了一批 lint，都是 `warn`。CI 里 clippy 带 `-D warnings` 跑，所以任何一条命中都过不了 CI；本地写代码的时候它只是警告，不挡编译。

### 在哪里配置

- `crates/library`、`crates/lookup`、`crates/files`、`crates/library-pdf`、`crates/library-zotero`、`crates/state`、`crates/connector`、`crates/ref-formats`、`crates/default-app`、`crates/trash`、`crates/skill`、`crates/ref-styles`、`crates/styles` 十三个 crate：各自 `Cargo.toml` 的 `[lints.rust]`（`unsafe_code = "forbid"`，`library` 和 `default-app` 是 `deny`，见下）、`[lints.clippy]` 和 `[lints.cargo]`（`unused_dependencies = "deny"`）。`ref-styles` 另开 `missing_docs`：它的接口是给别人用的。
- 桌面应用和 CLI 是和上游共用的 crate，不能整个 crate 开，否则上游的模块也会被管到，每次合并上游都要改它们的代码。所以只在我们自己模块的根上用内部属性开同一张表：`apps/desktop/src/library/mod.rs` 和 `apps/cli/src/cmd/library/mod.rs` 开头的 `#![forbid(unsafe_code)]` 和 `#![warn(clippy::…)]`。子模块继承这个级别。
- 十五处的列表要一致（十三个 crate 和两个应用里的 `library` 模块）。差别只有两处：CLI 那张不开 `print_stdout`（CLI 的输出就是写 stdout）；应用那张多开 `print_stderr`（应用里写 stderr 的只有 `READER_TRACE` 的那一个函数）。`[lints.cargo]` 管的是整个 crate 的依赖表，只能写在我们自己的十三个 crate 里。
- 加一条或去一条，十五处一起改，再在这里写一句为什么。漏改一处，`scripts/guardrails.sh` 会指出来。
- 不放进 `[workspace.lints]`：试过，工作区里一有这张表，Cargo 就对每个没写 `[lints]` 的 crate 报一条 `missing_lints_inheritance`，编一次 CLI 就有 29 条，几乎全是上游的 crate。

### 开了哪些，各防什么

**文本和数据上的 panic。** `string_slice`、`expect_used`、`unwrap_used`、`unreachable`、`panic`、`todo`、`unimplemented`、`get_unwrap`。

文献库读的东西几乎都来自别人：`ref.bib`、`lock.toml`、标注文件、Crossref 和 arXiv 的回复、PDF 里的文字。按字节下标切字符串，碰到多字节字符就 panic。比如作者名 `Šťastný`，`Š` 占两个字节，`&name[..1]` 会直接让程序崩掉；真实的例子是 BibTeX 解析器里 `&self.s[start..self.i]` 这样的写法，下标是数出来的，只要数错一个字节，一个带重音的标题就能让整个扫描崩溃。开这条之前代码里有 57 处这样的切法，现在都换成了 `get`、`split_once`、`split_at_checked`、`strip_prefix`、`rsplit_once` 或者迭代器，切不到就当没有，不会崩。`expect` 和 `unwrap` 同理：一个文件读不出来、一个回复缺字段，应该是一条错误，不是进程退出。

**经过转换就变了的数字。** `cast_possible_truncation`、`cast_possible_wrap`、`cast_sign_loss`、`cast_lossless`、`cast_precision_loss`、`lossy_float_literal`、`float_cmp`、`needless_type_cast`、`unchecked_time_subtraction`。

`as` 不报错，截断、变号、丢精度都不出声。页码从标注文件读出来是 `u64`，`as usize` 在 32 位上会截断；状态库里存的页码是 `i64`，一个手写的负数 `as u32` 会变成四十多亿。现在一律用 `try_from`，失败的情况自己处理（多数是饱和到“超出范围”，让后面的检查拒掉它，而不是绕回到一个看起来合法的值）；不可能丢的转换用 `From`。`Duration` 相减改成 `saturating_sub`：时钟往回走的时候不会 panic。顺手修掉了一个真问题：表格为空时按方向键，`clamp(0, len - 1)` 的上界比下界小，会 panic。`needless_type_cast`（clippy 新加的）管的是另一头：变量声明成一种整数类型，却每次用都 `as` 成另一种。那就该一开始声明成要用的类型，少掉的每一个 `as` 都是少一处要想“会不会截断”的地方。

**不出声地丢掉的结果。** `let_underscore_must_use`、`map_err_ignore`。

`let _ = …` 把错误扔了，谁也不知道。`interaction.md` 的要求是：用户应该看到的错误不能只进日志。现在应用里每个后台任务（扫描、补全、导出、删除、添加、监视、重读）起线程失败时，都按它的工作失败的方式报出来，出现在那个工作本来就用的提示条、行或者通知里。重命名失败又没能复原时，错误里写清哪个文件在哪里。真要放掉的（报告第一个错误之后的 `ROLLBACK`、马上就要关闭的文件的解锁），写一行注释说明为什么可以放掉。

**锁拿得太久。** `significant_drop_tightening`、`significant_drop_in_scrutinee`、`rc_mutex`、`mutex_atomic`。

界面每帧都会拿标注监视器的锁。监视线程如果拿着锁去 `stat` 一个网络盘上的文件，界面就卡住了。读完数据就放锁，唤醒界面放在放锁之后。

**没用的复制和分配。** `redundant_clone`、`assigning_clones`、`or_fun_call`、`format_push_string`、`cloned_instead_of_copied`、`clone_on_ref_ptr`、`implicit_clone`、`redundant_closure_for_method_calls`、`iter_over_hash_type`、`naive_bytecount`、`string_add`、`rc_buffer`、`large_types_passed_by_value`、`needless_collect`、`inefficient_to_string`、`verbose_file_reads`。

速度是产品的一部分（规格 13.1）。这一组都是改了行为不变、只少做事的写法：最后一次用的值直接移走，赋值时复用原来的缓冲区（`clone_from`），默认值要用时才构造（`map_or_else`），往字符串里写而不是先 `format!` 一个新的再拼上去。`Arc::clone(&x)` 让人一眼看出这是加引用计数，不是深拷贝。`iter_over_hash_type` 防的是输出顺序随哈希种子变：列表、导出、JSON 的顺序都应该是确定的。

**写了等于没写的条件。** `overly_complex_bool_expr`、`search_is_some`。

条件里有一项不管真假都不影响结果（`a && b || a`、`x && !x`），几乎总是写错了：本来想写的是另一个变量。`find(…).is_some()` 应该是 `any(…)`，`s.find(x).is_none()` 应该是 `!s.contains(x)`。这两条 clippy 原来默认就查（一条是 `deny`，一条是 `warn`），后来被挪进了 pedantic 和 nursery，默认不再报。我们的代码在它们还开着的时候就是干净的，所以在自己的列表里把它们开回来，没有命中。

**没用到的依赖。** `[lints.cargo]` 的 `unused_dependencies = "deny"`（Cargo 1.100）。

依赖表里列了、代码里没用的 crate 照样要下载和编译；对文献库来说它还关系到 `AGENTS.md` 的“核心保持可移植”：列在那里的依赖就是对外的承诺。Cargo 1.100 默认只是警告，而 clippy 的 `-D warnings` 管不到 Cargo 自己的 lint，所以这里设成 `deny`。它只在所有目标都编译时才报（CI 的 `--all-targets` 满足），`net` 特性开和关都过。`dev-dependencies` 它不查。

**文件和路径。** `create_dir`、`filetype_is_file`、`path_buf_push_overwrite`。

`create_dir_all` 在文件夹已经存在时也成功，所以用 `create_dir` 的地方必须是有意的。文献库里这样的地方都是在占一个名字（条目、集合、链接、临时文件夹），已经有同名的就必须报错。`PathBuf::push` 一个绝对路径会把原来的路径整个换掉，文件名来自别人的文件时这是个安全问题。

**循环和遗留。** `infinite_loop`、`mem_forget`、`dbg_macro`、`print_stdout`、`print_stderr`（仅应用）。

**属性。** `allow_attributes`、`allow_attributes_without_reason`。见下一节。

**`unsafe_code = "forbid"`。** 文献库不需要 `unsafe`。原生库按 `AGENTS.md` 的规则放在后端 trait 后面，不在这几个 crate 里。例外有两个，都是要直接调系统的接口，没有安全的封装：`crates/default-app` 读和改系统的默认程序，`crates/library` 在 Windows 上按系统的时区算日期（`time.rs`，只有一处）。它们设成 `deny`，在调用的地方用 `#[expect(unsafe_code, reason = "…")]` 单独放行。

### 怎么正确地关掉一条

确实需要的时候，在那一条语句或那一个函数上写 `#[expect(clippy::…, reason = "…")]`，`reason` 说清楚为什么这里是对的。不用 `#[allow]`：`expect` 在不再需要时会报 `unfulfilled_lint_expectations`，例外不会在代码改了以后还留着。也不要在模块或 crate 上整片地关。

能用 `expect` 的只有这几类情况：

- 不变量是真的，而且就在眼前。例如 `pattern::compile` 编译的正则是本 crate 源码里的常量，不是输入，编译不过是 bug，测试第一次跑到就会发现。`ref-formats` 的正则都走这一个函数，所以整个 crate 只有这一个 `expect_used`；`lookup` 的 `pattern.rs` 和 `library-pdf` 的 `preview.rs` 也各有这样一个。
- 截断就是本意。例如 OCR 层和状态库存的是 `f32`，从 `f64` 取最近的那个值正是想要的。
- 行为就是要这样。例如 Zotero 识别器的锁要横跨整个请求，因为正是这把锁让请求一个接一个地发。

现有的例外都可以用 `grep -rn '#\[expect' crates/library crates/lookup crates/files crates/library-pdf crates/library-zotero crates/state crates/connector crates/ref-formats crates/default-app crates/trash crates/skill crates/ref-styles crates/styles apps/desktop/src/library apps/cli/src/cmd/library` 找到。

### 有意不开的

下面这些常被推荐，但在这份代码里不开。数字是 2026-12-25 用 1.101.0 打开后的命中数，算的是八个 crate 和两个应用里的 `library` 模块。

- `indexing_slicing`（399）：用 `[]` 取下标。这份代码里的下标大多来自刚做过的边界检查（`position`、`len()` 之后），全换成 `get` 只是多了一层 `Option`，读起来更难，错误也不会更少。真正危险的是按字节切字符串，那一条 `string_slice` 已经管了。
- `arithmetic_side_effects`（518）：每个 `+`、`-` 都要换成 `checked_` 或 `saturating_`。release 下溢出是回绕，不 panic；会溢出的地方（时间、来自文件的计数）已经单独用了 `saturating_`。全开代价太大，收益很少。
- `needless_pass_by_value`（23）：命中的是给 `map_err` 用的错误转换函数（`Error::io(path, e)` 这种按值拿错误是惯用写法），以及参数本来就是调用方临时构造的值。改成借用只会让调用处多一个 `&`，省不下一次复制。
- `dead_code_pub_in_binary`（rustc 1.97，默认不开）：报可执行程序里没人用的 `pub` 项。它只能在 crate 根上开，写在模块上会被忽略；CLI 的 crate 根是上游的 `main.rs`。而且 CLI 里我们的模块挂在私有的 `mod cmd` 下面，没人用的 `pub fn` 本来就会被 `dead_code` 报出来（试过）。在库 crate 上开也没有用：库里的 `pub` 项都算有人用，它什么都报不出来。Cargo 1.101 以前，`--all-targets` 把库编译成测试程序时还会全部误报（`lanti-library` 一个 crate 612 条），现在 Cargo 在那里替我们关掉了它。
- 这几版 clippy 新加的或新挪出默认的、在我们的代码上试过的：`nonminimal_bool`（2）、`collapsible_else_if`（0）、`manual_assert_eq`（0）、`with_capacity_zero`（0）、`duration_suboptimal_units`（1）、`assert_is_empty`（10）、`rest_pattern_accessible_field`（97）。前五条几乎没有命中，防的也只是写法；`assert_is_empty` 的 10 处都在 CLI 的文献库测试里，它建议的 `assert_eq!(x, [] as [String; 0])` 比 `assert!(x.is_empty())` 难读；`rest_pattern_accessible_field` 要求把解构里的 `..` 换成逐个写 `字段: _`，而那些 `..` 正是“其余的不关心”的意思。
- 1.101 新加的、默认不开的：`new_instead_of_clear`（0，nursery）、`ifs_as_logical_ops`（0）、`bufreader_stdin`（0）、`must_use_without_reason`（1）、`deprecated_attributes_without_since` 和 `deprecated_attributes_without_note`（0，我们不用 `#[deprecated]`）。第一条防的是该 `clear()` 时造一个新集合，和“没用的复制和分配”那一组同类，但还在 nursery，也没有命中，等它稳定了再看；其余只关乎写法。
- 1.101 没有一条 lint 改了默认级别。默认就开的里面，新的 `unnecessary_as_slice` 和管得更宽的 `unnecessary_lazy_evaluations`（现在也查 `map_or_else`，和只做算术的 `then(|| …)`）各报到过上游一处，后一条还报到我们两处，已改成 `map_or`、`then_some`。
- 新版 clippy 默认就开的那些（`manual_take`、`manual_pop_if`、`some_filter`、`map_or_identity`、`manual_option_zip`、`useless_borrows_in_formatting` 等）不用列进来：它们随 `-D warnings` 已经生效，我们的代码没有命中。
- 只关乎风格的：`absolute_paths`（1236）、`str_to_string`（754）、`use_self`（514）、`shadow_unrelated`（438）、`must_use_candidate`（371）、`many_single_char_names`（200）、`missing_errors_doc`（163）、`doc_markdown`（123）、`as_conversions`（104，真正有害的转换已由上面的 `cast_*` 管住）、`missing_const_for_fn`（86）、`wildcard_enum_match_arm`（69）、`module_name_repetitions`（54）、`option_if_let_else`（50）、`too_many_lines`（23）。它们不防 bug，也不影响速度，只会让 diff 变大、和上游的写法分岔。
