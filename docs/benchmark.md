# Rustype 1.4 benchmark / 性能测试

[1.4.1 paired trials and extra evaluation](benchmark-141.csv) · [Original four-engine trials](benchmark-runs.csv) · [Everyday examples](benchmark-cases.txt) · [Rust replay](../examples/replay.rs)

## What was measured

An optimized x64 Windows 11 Pro build 28000 on a Ryzen 5 7500F with Rust 1.101.0 and thin LTO. Timed runs used separate processes, one at a time. In the original comparison, three rounds rotated the order (Rustype–A–C–B, C–B–A–Rustype, B–Rustype–A–C). We later repeated the same protocol for Rustype 1.4.0 and 1.4.1, alternating which version ran first. The README shows medians from these newer 1.4.1 runs alongside the original A, B and C runs. We did not rerun their timings. Durations are in microseconds per keystroke. P95 is the nearest-rank 95th percentile within a run.

The clock started before adding the next letter and stopped after collecting at most five strings. Engines can do different amounts of work internally. The resulting text must match the full reference passage. We reset composition between cases, without committing the target or reusing a personal history. All used their first synchronous offline result with default caches, no left context and no later neural or cloud reranking. The timer excludes rendering, IME messaging, launch time and learning writes. These are Windows engine measurements. Outcomes in a particular editor, Mac app or other input method can differ.

Process memory was sampled after the passage replay, before the timing log was flushed. Private bytes are committed private allocations. Working set includes shared code and mapped data that was recently accessed. The figures overlap. Both include the harness and buffers. They do not estimate idle RAM, the cost of every open window or installer size.

### Passage test

The [UD Chinese GSDSimp test split](https://github.com/UniversalDependencies/UD_Chinese-GSDSimp/blob/b79a1c2f7ba7f9b264808d91c6886a67b7f847a3/zh_gsdsimp-ud-test.conllu) provides the text and transliterations. The [extraction script](../scripts/replay.py) joins adjacent Han tokens within each sentence, discards untransliterated spans, keeps 4–12 characters, removes duplicates, strips tones and uses v for ü. Each run warmed up on the 40 everyday examples before the 735 passages. The texts are largely encyclopedic. Some public training corpora may overlap them. The 1.4 development process used separate development data to tune weights and checked the test results during iteration. This is a comparison on a known dataset, not a blind evaluation or a general estimate of conversational accuracy.

| Paired trials | First | Within five | Median µs | P95 µs | Private MiB | Working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rustype 1.4.0 | 421 | 524 | 64.2 | 134.2 | 3.65 | 37.91 |
| Rustype 1.4.1 | 500 | 596 | 40.2 | 93.8 | 3.17 | 25.60 |

First-choice accuracy on this set rose by 79 passages. Version 1.4.1 fixed 104 earlier misses and lost 25 formerly correct results. Compared with B it got 60 passages right that B missed, while B got 47 right that Rustype missed. The lead is specific to this dataset.

### Additional accuracy check

We also ran 5,938 passages (135,946 keys) from the [same revision’s train split](https://github.com/UniversalDependencies/UD_Chinese-GSDSimp/tree/b79a1c2f7ba7f9b264808d91c6886a67b7f847a3). We used this split only for evaluation, excluded matching texts from the dev and test splits and verified identical prompts across engines. These runs score accuracy only. No timings were compared.

| Engine | First | Within five |
| --- | ---: | ---: |
| Rustype 1.4.1 | 3,828 | 4,758 |
| Rustype 1.4.0 | 3,284 | 4,096 |
| A | 3,265 | 3,880 |
| B | 3,680 | 3,707 |
| C | 2,415 | 2,901 |

### Repeated typing

The 40 hand-written cases cover 16 words, 16 short sentences and eight partial or abbreviated inputs. These include known Rustype examples. We scored the first pass, then timed eight passes in varied orders for 3,720 keystrokes per run. This favors engines that cache entire recent inputs. Engine C was fastest here.

| Engine | Median µs | P95 µs | First | Within five |
| --- | ---: | ---: | ---: | ---: |
| Rustype 1.4.1 | 27.70 | 69.10 | 40/40 | 40/40 |
| Rustype 1.4.0 (paired) | 44.40 | 103.50 | 39/40 | 39/40 |
| A | 779.75 | 2643.60 | 35/40 | 38/40 |
| B | 455.90 | 1412.60 | 35/40 | 38/40 |
| C | 1.00 | 1.30 | 26/40 | 30/40 |

### Tested configurations

- Rustype 1.4.0 and 1.4.1 used their respective release dictionary layouts, local sentence scores and a clean SQLite history.
- A v0.4.2 used its base, general and idiom dictionaries, misreading table and full trigram model.
- B v0.1.13 used its pinned v10 data, idioms and local n-gram model.
- C v0.4.3 used its Simplified Chinese finite-state lexicon, word bigrams, emoji and English data. Its public query API accepts the current spelling and keeps an LRU cache.

The three comparison engines are anonymized. These versions and configuration descriptions document the scope. Only Rustype's side of the replay is reproducible from this repository. The ratio in the README divides the lowest other passage median by Rustype's. The private-memory reduction uses the lowest other private-byte count.

## Replay Rustype on Windows

Use the [Windows build prerequisites](../README.md#build--构建) plus Python 3.10 or newer. Download the original test file linked above, preserving its bytes. From the project root run the following in PowerShell.

```powershell
.\scripts\Replay.ps1 -InputFile .\zh_gsdsimp-ud-test.conllu
# Optional second set, with all three files from the same pinned revision
.\scripts\Replay.ps1 -InputFile .\zh_gsdsimp-ud-test.conllu -DevFile .\zh_gsdsimp-ud-dev.conllu -TrainFile .\zh_gsdsimp-ud-train.conllu
```

The script checks the input hash, builds the release example, creates a separate profile under `artifacts/replay` and writes per-key timing files. It does not register or switch a keyboard. Run it three times with other CPU-heavy tasks stopped. Memory in the comparison was sampled by the Windows parent process with `RAMTEST=1` when the harness printed `MEASURE`.

## 中文说明

测试在同一台 Windows 11 电脑上逐一运行四款离线引擎，轮换顺序，报告三轮中位数。单次计时从输入一个字母到取出前五个候选词为止。每轮先用 40 个日常例子预热，再输入 735 段公开文本，共 16,717 次按键。每段重置输入状态，不向个人词库提交答案。只有整段完全匹配才计入命中。另测 40 例日常输入，首轮统计命中，后续重复八次计时，缓存会显著影响结果。

新版的速度和内存来自 1.4.0 与 1.4.1 交替运行的三轮复测，其他三款沿用原始测试数据。首选命中从 421 段提高到 500 段。另取同一语料库训练集中的 5,938 段，仅用于评测，已排除与开发集和测试集重合的文本。Rustype 首选命中 3,828 段，第二名命中 3,680 段。

公开文本多为百科内容，与训练语料可能重叠。开发中查看过测试结果，不代表盲测或日常聊天准确率。私有内存与驻留内存均包含测试程序，二者有重叠。未测界面绘制、跨进程开销、异步重排或 Mac 实际速度。其他三款引擎用字母表示，本仓库提供 Rustype 的复测方法与全部各轮数据。
