# rbx

rekordbox の master.db を操作する CLI ツール。
主に coding agent（Claude Code 等）から呼び出すことを想定した、エージェントファーストな設計。

## ⚠️ 先にライブラリをバックアップすること

rbx は rekordbox の master.db に直接書き込む。
`--execute` を伴うコマンドを実行する前に、**必ず rekordbox のライブラリをバックアップすること**。
rekordbox の 環境設定 → 詳細 → データベース → ライブラリーのバックアップ から取れる。
`rbx backup create`（[backup](#backupライブラリのバックアップ) 参照）なら rekordbox を開かずに同じバックアップを書ける。

このソフトウェアは**いかなる保証もなし**で提供される（[ライセンス](#ライセンス)参照）。
バックアップせずに実行してライブラリが壊れても自己責任。

## インストール

[Releases ページ](../../releases) からプラットフォーム向けのビルドをダウンロードする:

| プラットフォーム | アセット |
|---|---|
| Linux / WSL (x86-64) | `rbx-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| macOS (Intel) | `rbx-<version>-x86_64-apple-darwin.tar.gz` |
| macOS (Apple Silicon) | `rbx-<version>-aarch64-apple-darwin.tar.gz` |

```sh
tar xzf rbx-<version>-<target>.tar.gz
# 中のバイナリを PATH の通った場所に置く
```

同じリリースの `SHA256SUMS.txt` でダウンロードを検証すること。
Windows ネイティブ版はない。WSL 上で動かすこと。

自分でビルドする場合は[ビルド](#ビルド)を参照。

## 設計原則

- **Noun-Verb サブコマンド体系**: `rbx tracks list`, `rbx tracks mytags add` 等
- **全出力が構造化 JSON**: `schema_version` / `kind` / `items|item|error` の envelope
- **`describe` による自己記述**: リソース → アクション → フラグ・出力スキーマを階層的に発見可能
- **セマンティック終了コード**: 0=成功, 1=一般エラー, 2=使い方エラー, 3=未発見, 4=設定エラー, 5=競合
- **アクション可能なエラー**: `category` + `message` + `next_step` でリカバリを誘導
- **書き込みはデフォルト dry-run**: `--execute` 明示で実行。dry-run 時は `next_step` で案内

参考: [AIエージェントに自作CLIを効果的に使わせるための8原則](https://zenn.dev/assign/articles/b3d1d07d385b87)

## ビルド

```sh
cargo build --release
```

SQLCipher を static link するため、初回ビルドに時間がかかる。

## コマンドリファレンス

```sh
# DB パスは --db または環境変数で指定
export RBX_DB_PATH=/path/to/master.db
```

### スキーマ発見（DB不要）

```sh
rbx describe                           # リソース一覧
rbx describe tracks                    # tracks のアクション一覧
rbx describe tracks filter             # フラグ・出力スキーマ・例
```

### tracks（トラック操作）

```sh
rbx tracks list                        # 全曲一覧（ストリーミング専用を除く）
rbx tracks get <id>                    # ID指定で1曲取得
rbx tracks search 'query'             # タイトル・アーティスト検索
rbx tracks filter --bpm-min 125 --bpm-max 135 --key 8A --tag TAG_ID
                                       # BPM帯・キー・タグで絞り込み
rbx tracks update <id> --title '...' --artist '...' --bpm 128.0 \
    --key 8A --rating 4 --comment '...'
                                       # トラック情報更新（dry-run）
rbx tracks update <id> --genre '...' --album '...' \
    --track-no 3 --disc-no 1 --year 2018
                                       # artist / genre / album は名前で解決
                                       # （無ければ行を作る。"" でカラムを空にする）
rbx tracks update <id> --path 'F:/Music/new name.m4a'
                                       # ディスク上でファイルを移動したとき FolderPath を書き換える（FileNameL も追従）
rbx tracks update <id> --bpm 130.0 --execute
                                       # トラック情報更新（実行）
```

### tracks bulk-update（一括更新）

JSON のプランで多数のトラックをまとめて更新する。先に全行を検証してから
1 つのトランザクションで書く（全行成功か、何も書かないか）。
`tracks update` を 1 曲ずつ呼ぶよりはるかに速い（プロセス起動・SQLCipher の鍵導出・commit が 1 回で済む。5,151 行で 10 分 → 4 秒ほど）。

```sh
rbx tracks bulk-update updates.json    # 全行を検証してプランを表示（dry-run）
rbx tracks bulk-update updates.json --execute
                                       # 1 トランザクションで全行適用
rbx tracks bulk-update - < updates.json
                                       # プランを stdin から読む
```

プランは `{"id", "fields"}` の配列。フィールド名は `tracks update` のフラグ名を snake_case にしたもの:

```json
[
  { "id": "123", "fields": { "title": "New Title", "artist": "Artist", "track_no": 1 } },
  { "id": "456", "fields": { "path": "F:/Music/new name.m4a", "year": 2018 } }
]
```

- dry-run のプランには、新しく作られる artist / genre / album の名前が `plan.creates` に並ぶ。書く前にタイポに気づける
- 不正な行（存在しないトラック・不明なキー・不明なフィールド名・ID の重複）が 1 つでもあればプラン全体を拒否する。不正な行は `error.errors` にプラン内の index 付きで全部列挙される

### tracks cues（キューポイント操作）

```sh
rbx tracks cues list <track_id>        # MEMORY/HOT CUE 一覧
rbx tracks cues add <track_id> 12345   # MEMORY CUE 追加（dry-run）
rbx tracks cues add <track_id> 12345 --color green
                                       # 緑の MEMORY CUE 追加（dry-run）
rbx tracks cues add <track_id> 92000 --kind hot --slot 1 --color red --comment 'Drop'
                                       # 赤い HOT CUE をスロット1（= A。1〜8 が A〜H）に追加（dry-run）
rbx tracks cues update <cue_id> --msec 15000 --comment 'Verse'
                                       # CUE の位置・コメント変更（dry-run）
rbx tracks cues update <cue_id> --color none
                                       # MEMORY CUE の色を外す（dry-run）
rbx tracks cues add <track_id> 104987 --out-msec 109160 --beats 8 --active
                                       # ActiveLoop が ON の 8 拍の MEMORY ループを追加（dry-run）
rbx tracks cues add <track_id> 92000 --kind hot --slot 2 --out-msec 97750 --beats 16
                                       # 16 拍の HOT CUE ループをスロット2（= B）に追加（dry-run）
rbx tracks cues update <cue_id> --out-msec 100000
                                       # ループの終わりを動かす（dry-run）
rbx tracks cues delete <cue_id>        # CUE 削除（dry-run）
```

ループ: `--beats` はループの拍数（`8`、`1/2`）。拍に合わないループなら付けない。
ActiveLoop は 1 曲に MEMORY ループ 1 つ・HOT CUE ループ 1 つまで同時に設定できる。
HOT CUE の ActiveLoop は CDJ などに export すると効かない。export 先で使うなら MEMORY ループにする。


HOT CUE の色は、rekordbox の HOT CUE の色メニューの 16 色（左から右・上の段から）。名前か番号で指定する:

| # | 名前 | 会話での呼び方 | メニューの色 | ColorTableIndex |
|---|---|---|---|---|
| 1 | violet | バイオレット | #DE44CF | 49 |
| 2 | purple | 紫 | #B432FF | 56 |
| 3 | lavender | ラベンダー | #AA72FF | 60 |
| 4 | slateblue | スレートブルー | #6473FF | 62 |
| 5 | blue | 青 | #305AFF | 1 |
| 6 | sky | 空色 | #50B4FF | 5 |
| 7 | aqua | 水色 | #00E0FF | 9 |
| 8 | teal | 青緑 | #1FA392 | 14 |
| 9 | emerald | エメラルド | #10B176 | 18 |
| 10 | green | 緑 | #28E214 | 22 |
| 11 | lime | 黄緑 | #A5E116 | 26 |
| 12 | olive | オリーブ | #B4BE04 | 30 |
| 13 | yellow | 黄 | #C3AF04 | 32 |
| 14 | orange | 橙 | #E0641B | 38 |
| 15 | red | 赤 | #E62828 | 42 |
| 16 | deeppink | ディープピンク | #FF127B | 45 |

MEMORY CUE の色は pink（桃）・red（赤）・orange（橙）・yellow（黄）・green（緑）・aqua（水）・blue（青）・purple（紫）（Color 0〜7）。rekordbox の英語メニューの表記と同じ。
MEMORY CUE の色に近い HOT CUE の色は同じ名前にしている。
MEMORY CUE の桃は明るい赤紫（HOT CUE の violet に近い）なので、HOT CUE の 16 番は deeppink にした。

CUE は rekordbox と同じ形で書く。
djmdCue の行に加えて、曲ごとの `contentCue`（その曲の全 CUE の JSON）と `djmdContent.CueUpdated` も更新する。
mp3 の曲では、rekordbox は CUE ごとにファイル内の位置も持つ
（`InMpegFrame` / `InMpegAbs`：デコードを始めるフレーム。CUE の 8 フレーム手前）。
rbx はファイル（`FolderPath`。`backup create` と同じくドライブのマウントからたどる）を読んで計算する。
CBR のファイルでは rekordbox と同じく 0 を書く。
規則は、あるライブラリで rekordbox が書いた位置 136 件（VBR、44.1kHz）すべてと照合して求めた。
44.1kHz 以外の VBR は照合できる手本が無かったので断る。
未対応:
FLAC への CUE の配置（rekordbox はシーク情報も持つため）。

### tracks grid（ビートグリッド）

```sh
rbx tracks grid copy <from_id> <to_id> # BPM 変化点も含めて、同じ音源の別の曲にビートグリッドを写す（dry-run）
rbx tracks grid copy <from_id> <to_id> --offset-ms 7 --execute
                                       # ずれを測らずに 7 ms（from − to）ずらす
```

ビートグリッドは master.db ではなく、曲の解析ファイル（`<master.db のフォルダ>/share` + `djmdContent.AnalysisDataPath`）にある。
`grid copy` は写し先の PQTZ（`ANLZ0000.DAT`）にグリッドを書き、写し先の PQT2（`ANLZ0000.EXT`。未解読のもう一つのグリッド）を外す。
PQT2 が無ければ rekordbox は PQTZ のグリッドを表示する（rekordbox 7 で確認）。
一覧の BPM（`djmdContent.BPM`）はグリッドから更新されないので、これも写す。
ずれは、両方のグリッドで同じ BPM の拍どうしの距離の中央値。
ずらして写し先の頭より前に来る拍は書かない。
写し先の元のファイルは隣に `*.rbx-backup` として残す（最初のバックアップは上書きしない）。
実行前に rekordbox を閉じること。

### tracks mytags（トラックへのタグ付け外し）

```sh
rbx tracks mytags list <track_id>      # トラックに付いてるタグ一覧
rbx tracks mytags add <track_id> <tag_id>
                                       # タグ付け（dry-run）
rbx tracks mytags remove <track_id> <tag_id>
                                       # タグ外し（dry-run）
```

rekordbox は同じ曲に同じタグの行を 2 本以上書くことがある。
`list` と `add` はタグの行数（`rows`）を出し、2 本以上あれば `mytags dedupe` を案内する。
`remove` はそのタグの行をすべて外す。

### playlists（プレイリスト操作）

```sh
rbx playlists list                     # プレイリスト・フォルダ一覧
rbx playlists tracks list <playlist_id>
                                       # プレイリスト内のトラック一覧
rbx playlists tracks add <playlist_id> <track_id>
                                       # プレイリストの末尾に曲追加（dry-run）
rbx playlists tracks add <playlist_id> <track_id> --position 3
                                       # 3 曲目に挿入し、後ろの曲を繰り下げる（dry-run）
rbx playlists tracks remove <playlist_id> <track_id>
                                       # プレイリストから曲除去（dry-run）
rbx playlists tracks remove <playlist_id> --position 3
                                       # 3 曲目だけを除去（dry-run）
                                       # 同じ曲が 2 回入っているときはこちらを使う
rbx playlists search <track_id>        # 曲が所属するプレイリスト逆引き
rbx playlists create '名前' --parent FOLDER_ID
                                       # プレイリスト新規作成（dry-run）
rbx playlists create '名前' --folder   # フォルダ新規作成（dry-run）
rbx playlists create '名前' --folder --parent FOLDER_ID
                                       # フォルダの中にフォルダを作成（dry-run）
rbx playlists delete <id>              # プレイリスト・空のフォルダ削除（dry-run）
```

`--parent` にはフォルダを指定する。
中にプレイリストやフォルダが残っているフォルダは `delete` できない。

### mytags（マイタグ自体の管理）

```sh
rbx mytags list                        # カテゴリ・タグ一覧
rbx mytags tracks <tag_id>             # タグに紐づくトラック一覧
rbx mytags create '名前'              # トップレベルカテゴリ作成（dry-run）
rbx mytags create '名前' --parent CATEGORY_ID
                                       # カテゴリ配下にタグ作成（dry-run）
rbx mytags delete <id>                 # タグ削除（dry-run）
rbx mytags dedupe                      # 同じ曲・同じタグの重複行を 1 本にまとめる（dry-run）
```

`dedupe` は曲とタグの組ごとにいちばん古い行を残し、残りを 1 トランザクションで外す。
rekordbox がまた重複を作ったら何度でも回してよい。

### history（再生履歴）

```sh
rbx history list                       # 直近の再生セッション（デフォルト20件）
rbx history list --limit 5             # 件数指定
rbx history tracks <session_id>        # セッション内のトラック（再生順）
```

### backup（ライブラリのバックアップ）

```sh
rbx backup create rekordbox_bak_20261015.zip --like rekordbox_bak_20261014.zip
                                       # zip に入るものを表示（dry-run）
rbx backup create rekordbox_bak_20261015.zip --like rekordbox_bak_20261014.zip --execute
                                       # zip を書く
```

rekordbox 自身のライブラリーのバックアップ（環境設定 → 詳細 → データベース）と同じ形の zip を、rekordbox を開かずに書く。
rekordbox はこれを復元できる。
rekordbox 7.2.18 が作ったバックアップと突き合わせ済み：
44,614 エントリが同じ順に並び、間に変わっていないファイルは中身もすべて一致した。

zip の中身:

- `master.db` と、その隣のライブラリファイル（`masterPlaylists6.xml`・`networkAnalyze6.db` など）
- rekordbox の設定フォルダ（`agentRegistry` の SyncSettingsRootPath）の設定ファイル 13 個、
  キー割り当て `rekordbox_*.mappings`、旧 `Pioneer/rekordbox` フォルダの `playlists3.sync`
- トラックが参照する `share/` 配下の解析フォルダ・アートワークフォルダ
  （`djmdContent.AnalysisDataPath` / `ImagePath`）。どのトラックも参照しないフォルダは rekordbox と同じく入れない
- 小さなマニフェスト `contents.xml`

`contents.xml` の大半は PC の情報（rekordbox のバージョン、Windows のユーザーフォルダ）で、WSL からは見えない。
そこで `--like` に同じ PC で rekordbox が作った以前のバックアップを渡し、
その `contents.xml` を土台にライブラリの値（`DB_ID`・`CONTENT_NUM`・`DIRECTORY_ARRAY`）だけ差し替える。

WSL では `agentRegistry` の設定フォルダは Windows のパスになっている。
rbx はドライブのマウントから場所を割り出す：
rekordbox から見て master.db が `F:\PIONEER\Master`、rbx から見て `/mnt/f/PIONEER/Master` なら、
`C:\Users\…` は `/mnt/c/Users/…`。
外れるときは `--settings-dir` を渡す。

ディスクに無いファイル・フォルダは飛ばして `missing` に並べる。
既存ファイルは上書きしない。`master.db-wal` に中身があるとき（rekordbox が開いている、または正常に閉じなかった）も拒否する。
rekordbox を閉じてから実行すること。

### 生SQL

```sh
rbx query 'SELECT ID, Title FROM djmdContent LIMIT 5'
rbx query 'PRAGMA table_info(djmdContent)'
```

`query` は read-only（SELECT / WITH / PRAGMA / EXPLAIN の単文のみ）。
書き込みには `--unsafe-write` が必要だが、
専用コマンドが維持している rekordbox の不変条件
（USN採番・タイムスタンプ形式・数値ID・masterPlaylists6.xml 同期）をすべてバイパスする。
原則専用コマンドを使うこと。

上記で `(dry-run)` と書いてあるコマンドは、デフォルトでは変更内容のプレビューだけを返す。
`--execute` を付けると実際に書き込む。

## エージェントから使う場合

`rbx describe` から始めれば、利用可能なリソース・アクション・フラグ・出力スキーマを階層的に発見できる。
出力は常に JSON なので `jq` でそのまま処理可能。

## rekordbox master.db について

rekordbox 6 以降の master.db は SQLCipher で暗号化されている。
rbx は固定パスワードで自動的に復号するため、ユーザーが意識する必要はない。

## ライセンス

MIT. [LICENSE](LICENSE) を参照。

本ソフトウェアは "現状のまま" 提供され、いかなる保証もない。
作者は rekordbox ライブラリやデータへのいかなる損害についても責任を負わない。
バックアップを取ること。
