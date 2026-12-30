# katana-render-mermaid

KatanAのMermaid・ZenUMLレンダラーです。既定では組み込みV8を使います。
従来の `MermaidRenderer`、`RuntimePathResolver` とCLIは既定のまま利用できます。

## ホストが選んだNode.jsを使う場合

```toml
[dependencies]
katana-render-mermaid = { version = "0.4.29", default-features = false, features = ["node"] }
```

ホストで解決したNode.js実行ファイルの絶対パスと制限時間を渡します。
`node:vm` の `DONT_CONTEXTIFY` が利用できるNode.jsが必要です。
ワーカーは最初の描画時に起動します。同じレンダラーを使い回すと、初回の読み込みとコンパイルを繰り返さずに済みます。

```rust
use katana_render_mermaid::{NodeMermaidRenderer, RenderError, RenderInput, RenderOutput, Renderer};
use std::{path::PathBuf, time::Duration};

fn create_renderer(node: PathBuf) -> Result<NodeMermaidRenderer, RenderError> {
    NodeMermaidRenderer::new(node, Duration::from_secs(30))
}

fn preview(renderer: &NodeMermaidRenderer, input: &RenderInput) -> Result<RenderOutput, RenderError> {
    renderer.render(input)
}
```

- パスの探索やダウンロードは行いません。起動・描画に失敗するとエラーを返します。
- `render_cancellable` は呼び出し元の `AtomicBool` を監視します。処理中のキャンセルや期限切れで破棄したワーカーは次の描画で再作成します。
- 公式JSとDOM、フォント・図形の計測処理は両構成で共通です。ZenUML用のJSはワーカーごとに最初のZenUML描画で転送します。
- 同じビルドで別の依存が `embedded-v8` を有効にすると、Cargoは両機能を有効にします。ホスト全体の `cargo tree -e normal,build` と最終リンクを確認してください。

## 比較検査

`cargo test --locked --no-default-features --features node --all-targets` でNode.js単独構成を検査します。
テストでは `KATANA_TEST_NODE` に絶対パスを指定できます。未指定の場合はテスト側が `node` から取得します。

`cargo test --locked --all-features --test mermaid_node_parity -- --show-output` は
日英の図117件と空入力2件のピクセル、寸法、診断、再描画を同じOS上で照合します。
各OSで保存済みの公式ダークテーマSVGを同じ描画器で画像化し、左上をそろえた場合の差分画素数を両構成で比較します。公式SVGのハッシュと画像寸法も記録します。
別プロセスで日本語フロー図の初回・再表示・編集後の時間を測り、それぞれの描画直後に親と直接の子のRSSを記録します。
`KATANA_MERMAID_REPORT_DIR` に新規出力先を指定するとJSONが残ります。
この観測にはピークRSSと公式参照画像による採点は含まれません。
