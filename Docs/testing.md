# 検証の再現方法

## 目的と環境

人工データから独立に計算できる期待値で3Dを確認し、実行ファイルの引数から最終出力までを通して契約を確認します。既定の互換性と、意図した変更は別々に検証します。実績は [completion.md](completion.md) に記録し、手順の存在を成功の証拠とは扱いません。

Rustの必要版は `Cargo.toml` の `rust-version` を基準にし、依存の再現にはコミットした `Cargo.lock` を使います。通常の検証にBlender、Isaac Sim、CloudCompare、GPU、表示サーバーは不要です。

```sh
rustc --version
cargo --version
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo test --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo check --locked --all-targets --features clipboard
```

最低対応版の確認は、そのRustを導入した環境で別途行います。通常版で通った結果を最低版での成功とは扱いません。`clipboard` のビルド確認も、実際のデスクトップへ書き込めた証拠とは分けます。

## 検証の層

| 層 | 確認すること | 主な人工データ |
|---|---|---|
| 単体 | 正規化、優先順位、形式の解析、数と範囲 | 短い文字列、バイト配列、既知の座標 |
| 結合 | 探索・読込み・レポートの対応、上限、リンク | 一時ディレクトリとファイル |
| E2E | CLI、TOML置換、終了コード、警告、最終出力 | 実行ファイルを起動する隔離された人工ツリー |
| 自己出力 | リポジトリ全体の対象と掲載本文の一致 | `summary.txt_example` と再生成結果 |
| ビルド | 任意の機能を含むコンパイル、最低Rust版 | 固定した依存と対応環境 |

## 実装済みの試験との対応

以下は検証コードの所在です。実行の成功・対象環境は別途記録します。

| 契約 | 試験ファイルと代表する試験 |
|---|---|
| 基準版との通常出力一致 | `tests/contracts.rs::default_report_matches_pre_refactor_snapshot` と `tests/fixtures/default_summary.txt` |
| 3段階のヘルプと副作用のない早期終了 | `tests/help_output.rs`。空の作業ディレクトリでも表示でき、既存出力を変更しないことを確認します。 |
| 設定の往復・生成安定性 | `tests/config_roundtrip.rs` の3試験 |
| 設定の全置換と空の許可一覧 | `tests/contracts.rs::config_replaces_cli_filters_and_empty_allowlist_remains_unrestricted` |
| ファイル名優先とディレクトリ除外 | `tests/contracts.rs::filename_whitelist_wins_but_does_not_reopen_ignored_directories` |
| サイズ・文字コード・NUL境界 | `tests/contracts.rs::size_limit_accepts_the_boundary_and_keeps_placeholders_in_the_tree`、`decoding_and_the_binary_probe_preserve_the_existing_boundary` |
| 自己参照・リンク | `tests/contracts.rs::repeated_output_inside_input_never_includes_itself_even_if_whitelisted`、`symbolic_links_are_not_followed_in_roots_tree_or_contents` |
| 出力先のハードリンク別名 | `tests/contracts.rs::an_output_hard_link_excludes_every_name_for_the_same_file` |
| 任意の3D・通常本文の維持 | `tests/three_d.rs::geometry_is_opt_in_and_regular_source_text_is_unchanged` |
| 標本数と全体の数・範囲 | `tests/three_d.rs::sample_limit_changes_only_samples_not_global_statistics` |
| 設定の除外と3Dの併用 | `tests/three_d.rs::config_blacklists_survive_3d_mode_and_empty_allowlist_is_not_narrowed` |
| バイナリ3D | `tests/three_d.rs::binary_geometry_is_decoded_before_the_generic_nul_probe` |
| URDF・Xacro・USD原文保持 | `tests/three_d.rs::urdf_remains_complete_in_default_and_optional_3d_reports`、`usd_and_xacro_source_is_retained_without_resolving_external_content` |
| 不正・非対応とサイズ上限 | `tests/three_d.rs::invalid_and_unsupported_assets_do_not_abort_other_files`、`size_limit_is_applied_before_geometry_parsing` |
| 引数の上限・依存関係 | `tests/three_d.rs::sample_arguments_are_validated_by_the_cli` |
| 各形式の数値・構文・境界 | `src/geometry/` の各形式と共通処理の単体テスト |
| 自己出力の全体一致 | `tests/self_snapshot.rs::checked_in_summary_matches_current_sources` |

`.github/workflows/ci.yml` はRust 1.70.0と1.85.1について、既定機能と全機能のテストを実行します。整形と全対象・全機能のClippyはRust 1.85.1で実行します。ワークフローの設定と、実際の実行完了は区別して記録します。

## 通常レポートの確認項目

| 契約 | 確認する条件 |
|---|---|
| 既定互換性 | 既存の人工ツリーに対する書式・順序・対象を維持します。 |
| 設定往復 | 生成した既定TOMLから通常の既定実行と同じ出力を得ます。 |
| 全置換 | 矛盾するCLI選別指定よりTOMLを適用します。 |
| 優先順位 | 許可名と除外名、許可名と除外拡張子の重複を確認します。 |
| 照合単位 | basename・ディレクトリ名と相対パスを区別します。 |
| 空の許可一覧 | TOMLの空配列で拡張子を限定せず、拡張子なしも対象にします。 |
| 文字コード | UTF-8、Shift_JIS、不正文字列を使います。 |
| サイズ境界 | 上限未満、同値、超過、0を確認します。 |
| バイナリ | 先頭1024バイト内のNULを本文として表示しません。 |
| 複数ルート | 指定順、同じbasename、親子・重複指定を確認します。 |
| リンク | 対応OSで循環・ルート・ファイルのリンクを作り、追跡しません。 |
| 出力先 | 同じ出力先への反復で過去のレポートを本文に含めません。出力先へのハードリンク別名も作り、2回実行して確認します。 |
| 失敗 | 全対象無効、不正TOML、出力不可、非対応クリップボードを区別します。 |

アクセス権による読込み拒否は、権限やOSによって再現条件が異なります。再現できない環境で成功扱いにせず、適用条件または未検証を記録します。

## 3Dの人工データ

外部資産をダウンロードせず、少数の頂点からなる三角形や各軸の極値が異なる点群を作ります。元の座標から数・最小値・最大値を計算し、出力を検証します。

| 対象 | 正常系 | 異常系・境界 |
|---|---|---|
| OBJ | 既知の頂点と面 | 不正数値、座標不足、参照の不整合 |
| STL | 同じ三角形のASCIIとバイナリ | 切れたレコード、不正宣言数、誤認しやすいヘッダー |
| PLY | 同じ形状のASCII・リトルエンディアン・ビッグエンディアン | 不明な型、過大な宣言数、要素やリストの不足 |
| PCD | 同じ点群のASCII・非圧縮バイナリ | 不整合ヘッダー、切れたデータ、非対応圧縮 |
| XYZ | 既知の座標列 | 不正値、座標不足、空データ |
| USD関連 | USDA・ASCII USDの原文 | USDC・USDZの非対応理由 |
| URDF・Xacro | link・joint・mesh参照の原文保持 | 外部参照の未解決、Xacro未実行を明示 |
| BLEND | 非対応表示 | 通常のバイナリ除外と区別できる理由 |

共通で順序、標本の既定数、0件、明示した上限を確認します。NaN・Infinityなどの非有限点は全体数と別の件数に含み、範囲・標本からは除外することを確認します。標本を減らしても、範囲が標本だけから計算されないことを確認します。

形式の範囲は [契約](contracts.md#3dテキスト出力) に合わせます。非対応形式の理由表示を確認したことを、その形式の解析に成功したこととは扱いません。URDFとXacroは通常時の既存本文も維持します。

## CLIからの3D確認

1. 無効時に従来の対象を維持すること。
2. 有効時に3Dと通常テキストを含めること。
3. `.obj` が既定では除外され、有効化したCLI経路で追加されること。
4. 明示した拡張子除外やTOMLの除外を有効化が打ち消さないこと。
5. TOMLの空の許可一覧と併用しても、3Dだけに狭まらないこと。
6. `--3d-samples 0` と小さな件数で、標本数と全体の計算を確認すること。
7. 有効化なしの標本指定、負数、1000超を引数エラーにすること。
8. サイズ超過、不正・非対応の3Dが他の出力を妨げず理由を残すこと。

## 自己出力の再現性

`summary.txt_example` はコードだけでなく、文書、テスト、人工データの生成方法、継続的検証の設定、依存固定などを含めます。ルートから次の手順で更新・確認します。

```sh
sh scripts/update-summary.sh
cargo test --locked --test self_snapshot
```

生成時の主要条件は次のとおりです。

```sh
cargo run --locked -- -d . --ignore-dirs +,temp \
  --extensions +,.sh,.yml,.yaml \
  --whitelist-filenames Dockerfile,Makefile,justfile,Cargo.lock \
  --ignore-files summary.txt_example -o summary.txt_example
```

同じ相対パス表示を使い、自身、ビルド結果、バージョン管理用の内部情報、一時的な作業物を除きます。生成途中の出力は、出力先除外に加えて明示的なファイル名除外でも対象外にします。

確認では、一部の見出しやファイル名だけでなく、保存した全体と再生成した全体をバイト単位で比較します。文書やテストを後から編集した場合も、自己出力を最後に再生成します。再生成確認に失敗した状態を完成した自己出力とは扱いません。
