# Raspberry Pi Pico + W5500 TCP API Server

Embassy フレームワークを使用した Raspberry Pi Pico (RP2040) + W5500 Ethernet による TCP API サーバーと ICMP Ping 対応の実装です。

## 機能

- ✅ W5500 Ethernet チップによるネットワーク接続
- ✅ DHCP による自動 IP アドレス取得
- ✅ ICMP Ping 応答（自動）
- ✅ TCP API サーバー（ポート 8080）
- ✅ JSON レスポンス対応

## ハードウェア

- **MCU**: Raspberry Pi Pico (RP2040)
- **Ethernet**: W5500 モジュール（SPI 接続）

### ピン配線

| W5500 ピン | Pico ピン | 役割 |
|-----------|----------|------|
| VCC | 3V3 | 電源（3.3V） |
| GND | GND | グラウンド |
| MISO | GP16 | SPI0 RX |
| MOSI | GP19 | SPI0 TX |
| SCK | GP18 | SPI0 CLK |
| CS | GP17 | チップセレクト |
| INT | GP21 | 割り込み |
| RST | GP20 | リセット |

## 技術スタック

- **言語**: Rust (no_std)
- **フレームワーク**: Embassy (非同期組み込みフレームワーク)
- **ネットワークスタック**: embassy-net (smoltcp ベース)
- **W5500 ドライバ**: embassy-net-wiznet
- **ログ**: defmt + RTT

## API エンドポイント

| エンドポイント | メソッド | レスポンス |
|---------------|---------|-----------|
| `/` or `/status` | GET | `{"status":"ok","service":"TCP API Server","version":"1.0"}` |
| `/ping` | GET | `{"message":"pong","timestamp":"now"}` |
| `/api/info` | GET | `{"endpoints":["/status","/ping","/api/info"],"protocol":"HTTP/1.0"}` |

## ビルド・書き込み

### 必要なツール

```bash
# Rust ターゲットの追加
rustup target add thumbv6m-none-eabi

# probe-rs のインストール
cargo install probe-rs-tools --locked
```

### ビルド

```bash
# デバッグビルド
cargo build

# リリースビルド
cargo build --release
```

### 書き込み・実行

```bash
# 書き込みとログ表示
cargo run --release
```

## 動作確認

### ICMP Ping

```bash
ping <デバイスのIPアドレス>
```

### TCP API

```bash
# ステータス確認
curl http://<IP>:8080/status

# Ping エンドポイント
curl http://<IP>:8080/ping

# API 情報
curl http://<IP>:8080/api/info
```

### ポートスキャン

```bash
nmap -p 8080 <IP>
# PORT     STATE SERVICE
# 8080/tcp open  http-proxy
```

## プロジェクト構成

```
src/
├── main.rs          # エントリーポイント、ハードウェア初期化
├── network.rs       # ネットワークスタック初期化、DHCP
└── tcp_server.rs    # TCP API サーバー実装
```

## 設定変更

### MAC アドレス

`src/main.rs` の `mac_addr` を変更：

```rust
let mac_addr = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
```

### TCP ポート

`src/tcp_server.rs` の `TCP_PORT` を変更：

```rust
const TCP_PORT: u16 = 8080;
```

### 静的 IP（DHCP を使用しない場合）

`src/main.rs` で `use_dhcp` を `false` に変更し、`src/network.rs` で静的 IP を設定：

```rust
Config::ipv4_static(embassy_net::StaticConfigV4 {
    address: embassy_net::Ipv4Cidr::new(
        embassy_net::Ipv4Address::new(192, 168, 1, 100),
        24,
    ),
    dns_servers: Default::default(),
    gateway: Some(embassy_net::Ipv4Address::new(192, 168, 1, 1)),
})
```

## トラブルシューティング

### DHCP でIP が取得できない

- Ethernet ケーブルの接続を確認
- W5500 モジュールの電源を確認（3.3V）
- ネットワーク上に DHCP サーバーがあるか確認

### Ping が通らない

- IP アドレスが正しく取得されているか確認（ログで確認）
- 同じネットワークセグメントにいるか確認
- ファイアウォール設定を確認

### TCP 接続が拒否される

- ポート番号が正しいか確認（デフォルト: 8080）
- デバイスのログで `TCP server started on port 8080` が表示されているか確認

### Connection refused エラー

- `accept()` が正しくリスニングしているか確認
- ソケットのタイムアウト設定を確認

## 依存関係

主要な依存関係（`Cargo.toml` 参照）：

- `embassy-executor`: 非同期タスク実行
- `embassy-rp`: RP2040 HAL
- `embassy-net`: ネットワークスタック
- `embassy-net-wiznet`: W5500 ドライバ
- `embassy-time`: 時間管理
- `defmt`: ログ出力

## ライセンス

MIT License

## 参考資料

- [Embassy Book](https://embassy.dev/book/)
- [embassy-net ドキュメント](https://docs.embassy.dev/embassy-net/)
- [W5500 データシート](https://www.wiznet.io/product-item/w5500/)
- [Raspberry Pi Pico データシート](https://datasheets.raspberrypi.com/pico/pico-datasheet.pdf)
