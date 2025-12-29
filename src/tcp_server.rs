use defmt::*;
use embassy_net::tcp::TcpSocket;
use embassy_time::Timer;
use heapless::String;
use core::fmt::Write as FmtWrite;
use crate::network::NetworkStack;

const TCP_PORT: u16 = 8080;
const READ_BUFFER_SIZE: usize = 1024;
const WRITE_BUFFER_SIZE: usize = 1024;
const MAX_RETRIES: u32 = 10;

/// TCP APIサーバーのタスク
pub async fn tcp_server_task(stack: &'static NetworkStack) {
    info!("TCP server started on port {}", TCP_PORT);
    
    Timer::after_millis(500).await;
    
    let mut rx_buffer = [0u8; READ_BUFFER_SIZE];
    let mut tx_buffer = [0u8; WRITE_BUFFER_SIZE];
    
    loop {
        let mut socket = TcpSocket::new(*stack, &mut rx_buffer, &mut tx_buffer);
        socket.set_timeout(Some(embassy_time::Duration::from_secs(10)));
        
        debug!("[TCP] Waiting for connection...");
        
        match socket.accept(TCP_PORT).await {
            Ok(_) => {
                debug!("[TCP] Connection accepted");
                handle_connection(&mut socket).await;
                socket.close();
                Timer::after_millis(100).await;
            }
            Err(e) => {
                warn!("[TCP] Accept error: {:?}", e);
                socket.abort();
                Timer::after_millis(500).await;
            }
        }
    }
}

/// TCP接続を処理
async fn handle_connection(socket: &mut TcpSocket<'_>) {
    let mut rx_buffer = [0u8; READ_BUFFER_SIZE];

    // ARP解決待ち
    Timer::after_millis(100).await;
    socket.set_timeout(Some(embassy_time::Duration::from_secs(5)));

    // HTTPリクエストを読み込む
    let mut total_received = 0;
    
    loop {
        match socket.read(&mut rx_buffer[total_received..]).await {
            Ok(0) => {
                if total_received == 0 {
                    return;
                }
                break;
            }
            Ok(n) => {
                total_received += n;
                
                // HTTPリクエスト終了検出
                if let Ok(s) = core::str::from_utf8(&rx_buffer[..total_received]) {
                    if s.contains("\r\n\r\n") || s.contains("\n\n") {
                        break;
                    }
                }
                
                if total_received >= READ_BUFFER_SIZE {
                    break;
                }
            }
            Err(_) => {
                if total_received == 0 {
                    return;
                }
                break;
            }
        }
        Timer::after_millis(10).await;
    }

    // リクエスト解析
    let request = match core::str::from_utf8(&rx_buffer[..total_received]) {
        Ok(s) => s,
        Err(_) => {
            warn!("[TCP] Invalid UTF-8");
            return;
        }
    };

    // レスポンス生成・送信
    let response = parse_and_handle_request(request);
    let response_bytes = response.as_bytes();
    
    // 送信（リトライ付き）
    let mut written = 0;
    let mut retry_count = 0;
    
    while written < response_bytes.len() {
        match socket.write(&response_bytes[written..]).await {
            Ok(0) => break,
            Ok(n) => {
                written += n;
                retry_count = 0;
            }
            Err(_) => {
                retry_count += 1;
                if retry_count > MAX_RETRIES {
                    warn!("[TCP] Write failed after {} retries", MAX_RETRIES);
                    break;
                }
                Timer::after_millis(100).await;
            }
        }
    }

    // フラッシュ（リトライ付き）
    retry_count = 0;
    loop {
        match socket.flush().await {
            Ok(_) => break,
            Err(_) => {
                retry_count += 1;
                if retry_count > MAX_RETRIES {
                    break;
                }
                Timer::after_millis(100).await;
            }
        }
    }
    
    Timer::after_millis(50).await;
}

/// HTTPリクエストを解析してレスポンスを生成
fn parse_and_handle_request(request: &str) -> String<256> {
    let lines: heapless::Vec<&str, 16> = request.lines().collect();
    
    if lines.is_empty() {
        return create_error_response(400, "Bad Request");
    }

    let parts: heapless::Vec<&str, 4> = lines[0].split_whitespace().collect();
    
    if parts.len() < 2 {
        return create_error_response(400, "Bad Request");
    }

    let method = parts[0];
    let path = parts[1];

    debug!("{} {}", method, path);

    match path {
        "/" | "/status" => handle_status(),
        "/ping" => handle_ping(),
        "/api/info" => handle_api_info(),
        _ => create_error_response(404, "Not Found"),
    }
}

/// ステータスエンドポイント
fn handle_status() -> String<256> {
    create_json_response(200, r#"{"status":"ok","service":"TCP API Server","version":"1.0"}"#)
}

/// Pingエンドポイント
fn handle_ping() -> String<256> {
    create_json_response(200, r#"{"message":"pong","timestamp":"now"}"#)
}

/// API情報エンドポイント
fn handle_api_info() -> String<256> {
    create_json_response(200, r#"{"endpoints":["/status","/ping","/api/info"],"protocol":"HTTP/1.0"}"#)
}

/// JSONレスポンスを作成
fn create_json_response(status: u16, body: &str) -> String<256> {
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };

    let mut response = String::<256>::new();
    let _ = FmtWrite::write_fmt(&mut response, format_args!("HTTP/1.0 {} {}\r\n", status, status_text));
    let _ = response.push_str("Content-Type: application/json\r\n");
    let _ = FmtWrite::write_fmt(&mut response, format_args!("Content-Length: {}\r\n", body.len()));
    let _ = response.push_str("Connection: close\r\n\r\n");
    let _ = response.push_str(body);

    response
}

/// エラーレスポンスを作成
fn create_error_response(status: u16, message: &str) -> String<256> {
    let mut body = String::<128>::new();
    let _ = FmtWrite::write_fmt(&mut body, format_args!(r#"{{"error":"{}"}}"#, message));
    create_json_response(status, body.as_str())
}


