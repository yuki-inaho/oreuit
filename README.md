# oreuit

oreuit は、指定したディレクトリの構成とファイル内容を、一つのテキストレポートへまとめるツールです。[uithub](https://uithub.com/) に着想を得ています。公開していないローカルのコードにも利用できます。

`--include-3d` を付けると、対応するメッシュ・点群の数、座標範囲、少数の座標標本や、URDFなどの原文も含めます。通常はこの機能を無効にし、既存のテキスト出力を使います。

## インストール

`Cargo.toml` の `rust-version` を満たすRustとCargoが必要です。

```sh
git clone https://github.com/yuki-inaho/oreuit.git
cd oreuit
cargo build --release --locked
```

実行ファイルは `target/release/oreuit` です。クリップボードも使う場合は、任意の機能を付けます。

```sh
cargo build --release --locked --features clipboard
```

## 基本の使い方

```sh
# カレントディレクトリをまとめる
oreuit -d . -o summary.txt

# 複数の対象と追加の拡張子を指定する
oreuit -d src,tests -e +,.json -o summary.txt

# 設定のひな形を作って利用する
oreuit --generate-config > oreuit.toml
oreuit --config oreuit.toml -d . -o summary.txt

# メッシュ・点群などを含め、座標標本を3件まで出す
oreuit -d assets --include-3d --3d-samples 3 -o assets_summary.txt
```

### 実行ファイル内のヘルプ

READMEや設定ファイルを手元に置かなくても、実行ファイルから次の3段階で使い方を確認できます。

| 指定 | 掲載する内容 |
|---|---|
| `oreuit -h` | 概要、オプション一覧、通常出力と3D出力の短い実行例 |
| `oreuit --help` | 全オプション、選別の優先順位、既定値、設定の置換、URDF・3Dの概要、用途別の実行例 |
| `oreuit --detail-help` | `--help` の全内容に加え、TOML例、形式別の対応範囲、3D出力項目の意味、終了コード、問題の調べ方 |

詳細ヘルプには、その実行ファイルがクリップボード機能を有効にしてビルドされているかも表示します。ヘルプ本文は実行ファイルへ組み込まれており、表示時の外部文書取得は不要です。`--detail-help` は設定生成・読込み・探索・クリップボード・出力ファイルへの書込みより先に終了します。併用する引数自体の構文検査は行います。

## 主なオプション

| オプション | 動作 |
|---|---|
| `-d, --directory` | カンマ区切りの対象。既定は `.` です。 |
| `-e, --extensions` | 許可拡張子。`+,` は既定へ追加、それ以外は置換します。 |
| `-i, --ignore-extensions` | 除外拡張子を置換。空文字は拡張子除外を無効にします。 |
| `-I, --ignore-dirs` | 除外ディレクトリ名。`+,` は既定へ追加します。 |
| `--ignore-files` | 除外するbasename。相対パスとは照合しません。 |
| `-w, --whitelist-filenames` | 常に対象にするbasename。ファイル名・拡張子除外より優先します。 |
| `-o, --output` | 出力先。既定は `summary.txt` です。 |
| `--max-size` | 各ファイルの読込み上限。既定は10,485,760バイトです。 |
| `-c, --clipboard` | ファイルの代わりにクリップボードへ出力。対応ビルドが必要です。 |
| `--config` | TOMLへ選別条件を切り替えます。CLIの選別条件とは混ぜません。 |
| `--generate-config` | 既定の選別条件をTOMLとして標準出力へ出し、終了します。 |
| `--detail-help` | 設定例・対応形式・終了コードなどを含む詳細ヘルプを表示して終了します。 |
| `--include-3d` | 対応する3Dファイルを追加対象にしてテキストで表現します。 |
| `--3d-samples` | 座標標本の上限。既定5件、0〜1000件。3Dの有効化が必要です。 |

拡張子は `rs`、`.rs`、` RS ` を同じ `.rs` として扱います。`.json` は既定に含まれず、必要なら `-e +,.json` で追加します。拡張子なしの `Dockerfile`、`Makefile`、`LICENSE`、`README`、`.gitignore`、`.gitattributes`、`justfile` は別の規則で対象にします。

除外ディレクトリは名前で照合し、その配下を探索しません。シンボリックリンクは根・配下とも追いません。出力先自身とそのハードリンク別名も対象外なので、再出力で過去のレポートを取り込みません。

## TOMLによる選別

```toml
[whitelist]
extensions = [".rs", ".py"]
files = ["Dockerfile", "Makefile", "justfile"]

[blacklist]
extensions = [".png", ".jpg"]
files = ["Cargo.lock"]
directories = [".git", "target", "node_modules"]
```

`--config` を指定すると、拡張子・ディレクトリ名・ファイル名の選別はTOMLへ切り替わります。対象、出力、最大サイズ、クリップボード、3D指定は引き続きCLIが有効です。

`whitelist.files` は `blacklist.files` と拡張子除外より優先します。ただし除外ディレクトリを探索する指定にはなりません。空の `whitelist.extensions` は拡張子の許可一覧を無効にし、除外に一致しないファイルを広く対象にします。

## 任意の3D出力

| 形式 | 扱い |
|---|---|
| OBJ、STL（ASCII・バイナリ） | 座標数・面数・範囲と、少数の座標標本を要約します。 |
| PLY 1.0（ASCII・バイナリ両エンディアン） | 座標数・面数・範囲と、少数の座標標本を要約します。 |
| PCD 0.7（ASCII・非圧縮リトルエンディアン）、XYZ | 点数・範囲と、少数の座標標本を要約します。XYZは空白区切りです。 |
| USDA、ASCII USD | `#usda 1.0` で始まるUTF-8を、シーンを合成せず原文として表示します。 |
| URDF、Xacro | UTF-8のlink・joint・mesh参照を原文として保持します。XMLの意味評価、外部mesh解決、Xacro実行は行いません。 |
| BLEND、USDC、USDZ、圧縮PCD | 非対応である理由を表示します。 |

点数は全座標を数え、座標範囲と標本には有限点を使います。標本は先頭から指定数まで表示します。NaNや無限大を含む点は別途数え、範囲と標本には含めません。標本が不要なら `--3d-samples 0` を指定します。通常と同じ最大サイズを解析前に適用し、原文保持の形式は標本へ縮約しません。

OBJの面数は三角形へ分割する前の多角形数、STLの点数は共有頂点を統合しない出現数です。形式ごとの対応範囲と表示の意味は [3Dの契約](Docs/contracts.md#3dテキスト出力) を参照してください。

URDFとXacroは従来から通常のテキスト対象です。3D指定なしの既定動作も維持します。

有効化しても明示した除外は尊重します。CLIで拡張子除外を省略した場合に限り、組込み除外から `.obj` を外します。生成した既定TOMLには `.obj` の除外が残るため、OBJを含める場合は編集してください。

単位・軸・姿勢を推定したり外部参照を取得したりはしません。Blender、Isaac Sim、CloudCompareで扱う対応形式をファイルとして読む機能であり、それらのアプリケーションは起動しません。形状の要約だけから元の資産を完全復元することは保証しません。

## 出力と失敗時の扱い

レポートは `＜Directory Structure＞` と `＜File Contents＞` の二つのセクションを持ちます。通常テキストはUTF-8を優先し、続いてShift_JISを試します。

| 条件 | 内容欄 |
|---|---|
| サイズ上限超過 | `[File size exceeds limit; skipped]` |
| 通常テキストの先頭1024バイトにNUL | `[Binary file skipped]` |
| 文字コードを解釈できない | `[Cannot decode file content]` |
| 不正・非対応の3D | その理由を示す表示 |

無効な個別ルートは警告してスキップします。有効な対象がない場合、設定ファイルの読込み・TOML解析・出力の失敗、利用できないクリップボードは非ゼロで終了します。不正・非対応の3Dファイルは該当欄へ理由を表示し、他のファイルを処理します。探索中の読込み失敗は標準エラーへ警告します。

## 仕様と検証

[Docs/](Docs/README.md) に、変更前の仕様、現在の契約、構造、人工データ・E2E、完了条件を記載しています。

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo test --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo check --locked --all-targets --features clipboard
```

`summary.txt_example` はコード・文書・テストをoreuit自身でまとめた出力です。手編集せず、ルートから更新・確認します。

```sh
sh scripts/update-summary.sh
cargo test --locked --test self_snapshot
```

詳しくは [自己出力の再現性](Docs/testing.md#自己出力の再現性) を参照してください。
