# 兰亭：Rust 写法

文献库这部分代码怎么写。改文献库的 Rust 代码之前先读这份。

## 工具链

- Rust 的版本钉在 `rust-toolchain.toml`，工作区的 `rust-version` 和它一致。现在是 1.100.1。
- 上游把版本钉在 Rune 用的那一版。兰亭可以比它新：新版本的语言特性、标准库 API 和 lint 对文献库的代码有用（见下一节），而 Rune 和上游的代码在更新的编译器上照样能编。不能比上游旧。
- 合并上游时这两处如果冲突，取版本高的那个。
- 升版本时要重新过一遍的东西：
  - `cargo clippy --workspace --release --all-targets -- -D warnings`。新版 clippy 会多报，上游的代码也会被报到。上游的代码里只在被报的那一个函数上加一条 `#[allow]` 和一句原因，不改写它；我们自己的代码照改。
  - 全部测试。Cargo 可能改构建目录的布局（1.100 改过一次），测试里找命令行可执行文件的办法不能依赖它在第几层目录。
  - 第 13.1 节的几个速度数字。
- 用 rustup 的 `cargo`（`~/.cargo/bin/cargo`）。系统自带的 `cargo` 不看这个文件。

## 语言特性和 API

（待补。）

## 非默认 lint

clippy 默认那一套之外，文献库的代码还开了一批 lint，都是 `warn`。CI 里 clippy 带 `-D warnings` 跑，所以任何一条命中都过不了 CI；本地写代码的时候它只是警告，不挡编译。

### 在哪里配置

- `crates/library`、`crates/library-pdf`、`crates/state` 三个 crate：各自 `Cargo.toml` 的 `[lints.rust]`（`unsafe_code = "forbid"`）和 `[lints.clippy]`。
- 桌面应用和 CLI 是和上游共用的 crate，不能整个 crate 开，否则上游的模块也会被管到，每次合并上游都要改它们的代码。所以只在我们自己模块的根上用内部属性开同一张表：`apps/desktop/src/library/mod.rs` 和 `apps/cli/src/cmd/library/mod.rs` 开头的 `#![forbid(unsafe_code)]` 和 `#![warn(clippy::…)]`。子模块继承这个级别。
- 四处的列表要一致。差别只有两处：CLI 那张不开 `print_stdout`（CLI 的输出就是写 stdout）；应用那张多开 `print_stderr`（应用里写 stderr 的只有 `READER_TRACE` 的那一个函数）。
- 加一条或去一条，四处一起改，再在这里写一句为什么。

### 开了哪些，各防什么

**文本和数据上的 panic。** `string_slice`、`expect_used`、`unwrap_used`、`unreachable`、`panic`、`todo`、`unimplemented`、`get_unwrap`。

文献库读的东西几乎都来自别人：`ref.bib`、`lock.toml`、标注文件、Crossref 和 arXiv 的回复、PDF 里的文字。按字节下标切字符串，碰到多字节字符就 panic。比如作者名 `Šťastný`，`Š` 占两个字节，`&name[..1]` 会直接让程序崩掉；真实的例子是 BibTeX 解析器里 `&self.s[start..self.i]` 这样的写法，下标是数出来的，只要数错一个字节，一个带重音的标题就能让整个扫描崩溃。开这条之前代码里有 57 处这样的切法，现在都换成了 `get`、`split_once`、`split_at_checked`、`strip_prefix`、`rsplit_once` 或者迭代器，切不到就当没有，不会崩。`expect` 和 `unwrap` 同理：一个文件读不出来、一个回复缺字段，应该是一条错误，不是进程退出。

**经过转换就变了的数字。** `cast_possible_truncation`、`cast_possible_wrap`、`cast_sign_loss`、`cast_lossless`、`cast_precision_loss`、`lossy_float_literal`、`float_cmp`、`unchecked_time_subtraction`。

`as` 不报错，截断、变号、丢精度都不出声。页码从标注文件读出来是 `u64`，`as usize` 在 32 位上会截断；状态库里存的页码是 `i64`，一个手写的负数 `as u32` 会变成四十多亿。现在一律用 `try_from`，失败的情况自己处理（多数是饱和到“超出范围”，让后面的检查拒掉它，而不是绕回到一个看起来合法的值）；不可能丢的转换用 `From`。`Duration` 相减改成 `saturating_sub`：时钟往回走的时候不会 panic。顺手修掉了一个真问题：表格为空时按方向键，`clamp(0, len - 1)` 的上界比下界小，会 panic。

**不出声地丢掉的结果。** `let_underscore_must_use`、`map_err_ignore`。

`let _ = …` 把错误扔了，谁也不知道。`DESIGN.md` 的要求是：用户应该看到的错误不能只进日志。现在应用里每个后台任务（扫描、补全、导出、删除、添加、监视、重读）起线程失败时，都按它的工作失败的方式报出来，出现在那个工作本来就用的提示条、行或者通知里。重命名失败又没能复原时，错误里写清哪个文件在哪里。真要放掉的（报告第一个错误之后的 `ROLLBACK`、马上就要关闭的文件的解锁），写一行注释说明为什么可以放掉。

**锁拿得太久。** `significant_drop_tightening`、`significant_drop_in_scrutinee`、`rc_mutex`、`mutex_atomic`。

界面每帧都会拿标注监视器的锁。监视线程如果拿着锁去 `stat` 一个网络盘上的文件，界面就卡住了。读完数据就放锁，唤醒界面放在放锁之后。

**没用的复制和分配。** `redundant_clone`、`assigning_clones`、`or_fun_call`、`format_push_string`、`cloned_instead_of_copied`、`clone_on_ref_ptr`、`implicit_clone`、`redundant_closure_for_method_calls`、`iter_over_hash_type`、`naive_bytecount`、`string_add`、`rc_buffer`、`large_types_passed_by_value`、`needless_collect`、`inefficient_to_string`、`verbose_file_reads`。

速度是产品的一部分（`specs.md` 13.1）。这一组都是改了行为不变、只少做事的写法：最后一次用的值直接移走，赋值时复用原来的缓冲区（`clone_from`），默认值要用时才构造（`map_or_else`），往字符串里写而不是先 `format!` 一个新的再拼上去。`Arc::clone(&x)` 让人一眼看出这是加引用计数，不是深拷贝。`iter_over_hash_type` 防的是输出顺序随哈希种子变：列表、导出、JSON 的顺序都应该是确定的。

**文件和路径。** `create_dir`、`filetype_is_file`、`path_buf_push_overwrite`。

`create_dir_all` 在文件夹已经存在时也成功，所以用 `create_dir` 的地方必须是有意的。文献库里有两处：建条目文件夹就是占用这个键，已经有同名文件夹就必须报错。`PathBuf::push` 一个绝对路径会把原来的路径整个换掉，文件名来自别人的文件时这是个安全问题。

**循环和遗留。** `infinite_loop`、`mem_forget`、`dbg_macro`、`print_stdout`、`print_stderr`（仅应用）。

**属性。** `allow_attributes`、`allow_attributes_without_reason`。见下一节。

**`unsafe_code = "forbid"`。** 文献库不需要 `unsafe`。原生库按 `AGENTS.md` 的规则放在后端 trait 后面，不在这几个 crate 里。

### 怎么正确地关掉一条

确实需要的时候，在那一条语句或那一个函数上写 `#[expect(clippy::…, reason = "…")]`，`reason` 说清楚为什么这里是对的。不用 `#[allow]`：`expect` 在不再需要时会报 `unfulfilled_lint_expectations`，例外不会在代码改了以后还留着。也不要在模块或 crate 上整片地关。

能用 `expect` 的只有这几类情况：

- 不变量是真的，而且就在眼前。例如 `pattern::compile` 编译的正则是本 crate 源码里的常量，不是输入，编译不过是 bug，测试第一次跑到就会发现。所有正则都走这一个函数，所以整个 crate 只有这一个 `expect_used`。
- 截断就是本意。例如 OCR 层和状态库存的是 `f32`，从 `f64` 取最近的那个值正是想要的。
- 行为就是要这样。例如 Zotero 识别器的锁要横跨整个请求，因为正是这把锁让请求一个接一个地发。

现有的例外都可以用 `grep -rn '#\[expect' crates/library crates/library-pdf crates/state apps/desktop/src/library apps/cli/src/cmd/library` 找到。

### 有意不开的

下面这些常被推荐，但在这份代码里不开。数字是在当前代码上打开后的命中数。

- `indexing_slicing`（253）：用 `[]` 取下标。这份代码里的下标大多来自刚做过的边界检查（`position`、`len()` 之后），全换成 `get` 只是多了一层 `Option`，读起来更难，错误也不会更少。真正危险的是按字节切字符串，那一条 `string_slice` 已经管了。
- `arithmetic_side_effects`（282）：每个 `+`、`-` 都要换成 `checked_` 或 `saturating_`。release 下溢出是回绕，不 panic；会溢出的地方（时间、来自文件的计数）已经单独用了 `saturating_`。全开代价太大，收益很少。
- `needless_pass_by_value`（18）：命中的多数是给 `map_err` 用的错误转换函数（`Error::io(path, e)` 这种按值拿错误是惯用写法），以及参数本来就是调用方临时构造的值。改成借用只会让调用处多一个 `&`，省不下一次复制。
- 只关乎风格的：`absolute_paths`（493）、`str_to_string`（252）、`shadow_unrelated`（172）、`must_use_candidate`（161）、`use_self`（155）、`missing_errors_doc`（97）、`as_conversions`（42，真正有害的转换已由上面的 `cast_*` 管住）、`missing_const_for_fn`（40）、`wildcard_enum_match_arm`（33）、`option_if_let_else`（22）、`many_single_char_names`（21）、`doc_markdown`（21）、`module_name_repetitions`（15）、`too_many_lines`（8）。它们不防 bug，也不影响速度，只会让 diff 变大、和上游的写法分岔。
