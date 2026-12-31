# Rustype 1.4 benchmark / 性能测试

[1.4.2 paired trials and learning checks](benchmark-142.csv) · [1.4.1 paired trials and extra evaluation](benchmark-141.csv) · [Original four-engine trials](benchmark-runs.csv) · [Everyday examples](benchmark-cases.txt) · [Rust replay](../examples/replay.rs)

## What was measured

An optimized x64 Windows 11 Pro build 28000 on a Ryzen 5 7500F with Rust 1.101.0 and thin LTO. Timed runs used separate processes, one at a time. In the original comparison, three rounds rotated the order (Rustype–A–C–B, C–B–A–Rustype, B–Rustype–A–C). We later repeated the same protocol for Rustype 1.4.0 and 1.4.1, alternating which version ran first. For 1.4.2 we ran five paired trials against 1.4.1 and a separate five paired repeat trials against C, alternating the order in each comparison. A, B and C passage figures still come from the original comparison. Each table reports the median of the individual trial statistics. Durations are in microseconds per keystroke. P95 is the nearest-rank 95th percentile within a run.

The clock started before adding the next letter and stopped after collecting at most five strings. Engines can do different amounts of work internally. The resulting text must match the full reference passage. In the main comparison we reset composition between cases, without committing the target or reusing a personal history. All used their first synchronous offline result with default caches, no left context and no later neural or cloud reranking. The main comparison excludes rendering, IME messaging, launch time and learning writes. These are Windows engine measurements. Outcomes in a particular editor, Mac app or other input method can differ.

Process memory was sampled after the passage replay, before the timing log was flushed. Private bytes are committed private allocations. Working set includes shared code and mapped data that was recently accessed. The figures overlap. Both include the harness and buffers. They do not estimate idle RAM, the cost of every open window or installer size.

### Passage test

The [UD Chinese GSDSimp test split](https://github.com/UniversalDependencies/UD_Chinese-GSDSimp/blob/b79a1c2f7ba7f9b264808d91c6886a67b7f847a3/zh_gsdsimp-ud-test.conllu) provides the text and transliterations. The [extraction script](../scripts/replay.py) joins adjacent Han tokens within each sentence, discards untransliterated spans, keeps 4–12 characters, removes duplicates, strips tones and uses v for ü. Each run warmed up on the 40 everyday examples before the 735 passages. The texts are largely encyclopedic. Some public training corpora may overlap them. The 1.4 development process used separate development data to tune weights and checked the test results during iteration. This is a comparison on a known dataset, not a blind evaluation or a general estimate of conversational accuracy.

| Paired trials | First | Within five | Median µs | P95 µs | Private MiB | Working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rustype 1.4.0 | 421 | 524 | 64.2 | 134.2 | 3.65 | 37.91 |
| Rustype 1.4.1 (vs 1.4.0) | 500 | 596 | 40.2 | 93.8 | 3.17 | 25.60 |
| Rustype 1.4.1 (vs 1.4.2) | 500 | 596 | 40.0 | 93.9 | 3.16 | 26.20 |
| Rustype 1.4.2 | 500 | 596 | 17.8 | 66.0 | 3.17 | 25.68 |

The first five candidates in 1.4.2 matched 1.4.1 in order for all 735 passages and all 5,938 additional passages. Median private usage increased by 8 KiB. One of the five 1.4.2 runs reached 4.07 MiB private, the other four stayed below 3.18 MiB. The Windows installer grew by 17.5 KiB, from 22,644,224 to 22,662,144 bytes. The first-page cache can allocate 36 KiB of data and 8 KiB of index entries per active engine. SQLite uses a smaller per-connection allocation pool.

First-choice accuracy on this set rose by 79 passages. Version 1.4.1 fixed 104 earlier misses and lost 25 formerly correct results. Compared with B it got 60 passages right that B missed, while B got 47 right that Rustype missed. The lead is specific to this dataset.

### Additional accuracy check

We also ran 5,938 passages (135,946 keys) from the [same revision’s train split](https://github.com/UniversalDependencies/UD_Chinese-GSDSimp/tree/b79a1c2f7ba7f9b264808d91c6886a67b7f847a3). We used this split only for evaluation, excluded matching texts from the dev and test splits and verified identical prompts across engines. These runs score accuracy only. No timings were compared.

| Engine | First | Within five |
| --- | ---: | ---: |
| Rustype 1.4.2 and 1.4.1 | 3,828 | 4,758 |
| Rustype 1.4.0 | 3,284 | 4,096 |
| A | 3,265 | 3,880 |
| B | 3,680 | 3,707 |
| C | 2,415 | 2,901 |

### Repeated typing

The 40 hand-written cases cover 16 words, 16 short sentences and eight partial or abbreviated inputs. These include known Rustype examples. We scored the first pass, then timed eight passes in varied orders for 3,720 keystrokes per run. This favors engines that reuse recent results. C previously led at 1.00 µs median and 1.30 µs P95. In the new paired comparison, Rustype's median was lower in all five trials. Clock samples on this machine often fall on 0.1 µs increments. Treat sub-microsecond ratios as approximate.

| Engine | Median µs | P95 µs | First | Within five |
| --- | ---: | ---: | ---: | ---: |
| Rustype 1.4.2 | 0.60 | 0.70 | 40/40 | 40/40 |
| C (retested) | 1.00 | 1.20 | 26/40 | 30/40 |
| Rustype 1.4.1 | 27.70 | 69.40 | 40/40 | 40/40 |
| Rustype 1.4.0 (paired) | 44.40 | 103.50 | 39/40 | 39/40 |
| A | 779.75 | 2643.60 | 35/40 | 38/40 |
| B | 455.90 | 1412.60 | 35/40 | 38/40 |

The 40% reduction is (1.0 − 0.6) / 1.0. Each keystroke is timed through retrieval of up to five suggestions. Rustype reuses eligible Chinese pages and pronunciation hints. Turning to a later page runs the full ranking again. English suggestions, explicit syllable separators, partial selections and enabled language packs bypass this cache. The engine tests also compare the complete visible result after each keystroke against a fresh lookup, including passes that commit and learn the selection.

### Personal dictionary and learning

Both additional tests use isolated, disposable databases. The first uses eight pinned entries and three paired trials. We seeded the isolated choices table with 你好, 室, 创界, 世界, 中国, 我, 尼 and 钟, each with eight uses, recency 1 and priority 2. We left the initials table empty. No choices are committed in that test. The pins change one of the 40 first choices in both versions. All five displayed candidates matched between versions across the repeat and passage sets.

The second runs the existing `typing_latency` test five times per version, alternating the order. Each trial starts with an empty database, types seven spellings 24 times and accepts the first choice after each spelling. This times 1,488 keystrokes and 168 selections separately. Selection includes updating the database synchronously. These are Rustype-only comparisons.

| Median duration in µs | 1.4.1 | 1.4.2 |
| --- | ---: | ---: |
| Repeats with pins, per key | 28.2 | 0.6 |
| Passages with pins, per key | 40.2 | 25.5 |
| Learning enabled, per key | 23.0 | 19.6 |
| Accepting and saving a choice | 13.6 | 14.1 |

```powershell
cargo test --locked --release -p rustype --lib typing_latency -- --ignored --nocapture
```


### Tested configurations

- Rustype 1.4.0, 1.4.1 and 1.4.2 used their respective release dictionary layouts, local sentence scores and a clean SQLite history.
- A v0.4.2 used its base, general and idiom dictionaries, misreading table and full trigram model.
- B v0.1.13 used its pinned v10 data, idioms and local n-gram model.
- C v0.4.3 used its Simplified Chinese finite-state lexicon, word bigrams, emoji and English data. Its public query API accepts the current spelling and keeps an LRU cache.

The three comparison engines are anonymized. These versions and configuration descriptions document the scope. Only Rustype's side of the replay is reproducible from this repository.

## Replay Rustype on Windows

Use the [Windows build prerequisites](../README.md#build--构建) plus Python 3.10 or newer. Download the original test file linked above, preserving its bytes. From the project root run the following in PowerShell.

```powershell
.\scripts\Replay.ps1 -InputFile .\zh_gsdsimp-ud-test.conllu
# Optional second set, with all three files from the same pinned revision
.\scripts\Replay.ps1 -InputFile .\zh_gsdsimp-ud-test.conllu -DevFile .\zh_gsdsimp-ud-dev.conllu -TrainFile .\zh_gsdsimp-ud-train.conllu
```

The script checks the input hash, builds the release example, creates a separate profile under `artifacts/replay` and writes per-key timing files. It does not register or switch a keyboard. Repeat five times with other CPU-heavy tasks stopped for comparison with 1.4.2. Memory in the comparison was sampled by the Windows parent process with `RAMTEST=1` when the harness printed `MEASURE`.

## 中文说明

测试在同一台 Windows 11 电脑上逐一运行四款离线引擎，轮换顺序，报告各轮结果的中位数。单次计时从输入一个字母到取出前五个候选词为止。每轮先用 40 个日常例子预热，再输入 735 段公开文本，共 16,717 次按键。每段重置输入状态，不向个人词库提交答案。只有整段完全匹配才计入命中。另测 40 例日常输入，首轮统计命中，后续重复八次计时，缓存会显著影响结果。

1.4.2 与 1.4.1 交替运行五轮，另与此前重复输入最快的 C 交替复测五轮。重复输入时，Rustype 每键中位耗时 0.6 微秒，C 为 1.0 微秒。其他引擎的长文数据沿用原始三轮测试。Rustype 长文每键中位耗时从 40.0 微秒降至 17.8 微秒，私有内存中位数增加 8 KiB。另取同一语料库训练集中的 5,938 段，仅用于评测，已排除与开发集和测试集重合的文本。Rustype 首选命中 3,828 段，第二名命中 3,680 段。

另外，在带有八个置顶词的独立词库中交替测试三轮，两版的候选顺序一致。逐词上屏并学习的五轮测试中，每键中位耗时从 23.0 微秒降至 19.6 微秒，选词并保存的耗时从 13.6 微秒增至 14.1 微秒。重复输入的加速幅度不能直接套用到实际写作中。

公开文本多为百科内容，与训练语料可能重叠。开发中查看过测试结果，不代表盲测或日常聊天准确率。私有内存与驻留内存均包含测试程序，二者有重叠。未测界面绘制、跨进程开销、异步重排或 Mac 实际速度。其他三款引擎用字母表示，本仓库提供 Rustype 的复测方法与全部各轮数据。
