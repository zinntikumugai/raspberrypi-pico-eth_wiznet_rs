use defmt::*;
use embassy_net::{Config, Stack, StackResources};
use embassy_net_wiznet::chip::W5500;
use embassy_net_wiznet::{Device, Runner, State};
use embassy_rp::gpio::{Input, Output};
use embassy_futures::yield_now;
use embassy_time::Timer;
use static_cell::StaticCell;

// ネットワークスタック用のバッファ
const SOCKET_COUNT: usize = 4;
const STATE_SIZE: usize = 8;

pub type NetworkStack = Stack<'static>;
pub type W5500Device = Device<'static>;
pub type W5500Runner<SPI> = Runner<'static, W5500, SPI, Input<'static>, Output<'static>>;
pub type NetRunner = embassy_net::Runner<'static, W5500Device>;

static STACK: StaticCell<Stack<'static>> = StaticCell::new();
static STACK_RESOURCES: StaticCell<StackResources<SOCKET_COUNT>> = StaticCell::new();
static STATE: StaticCell<State<STATE_SIZE, STATE_SIZE>> = StaticCell::new();

/// W5500デバイスとネットワークスタックを初期化
pub async fn init_network<SPI>(
    spi_device: SPI,
    w5500_int: Input<'static>,
    w5500_reset: Output<'static>,
    mac_addr: [u8; 6],
    use_dhcp: bool,
    seed: u64,
) -> Result<(&'static NetworkStack, W5500Runner<SPI>, NetRunner), &'static str>
where
    SPI: embedded_hal_async::spi::SpiDevice,
{
    info!("Initializing W5500...");
    info!("MAC address: {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
          mac_addr[0], mac_addr[1], mac_addr[2], mac_addr[3], mac_addr[4], mac_addr[5]);

    // W5500の状態を初期化
    let state = STATE.init(State::<STATE_SIZE, STATE_SIZE>::new());

    // W5500デバイスとランナーを作成
    let (device, w5500_runner) = embassy_net_wiznet::new(
        mac_addr,
        state,
        spi_device,
        w5500_int,
        w5500_reset,
    )
    .await
    .map_err(|_| "Failed to create W5500 device")?;

    info!("W5500 device created");

    // ネットワークスタックの設定
    let config = if use_dhcp {
        Config::dhcpv4(Default::default())
    } else {
        // 静的IP設定（必要に応じて変更）
        Config::ipv4_static(embassy_net::StaticConfigV4 {
            address: embassy_net::Ipv4Cidr::new(
                embassy_net::Ipv4Address::new(192, 168, 1, 100),
                24,
            ),
            dns_servers: Default::default(),
            gateway: Some(embassy_net::Ipv4Address::new(192, 168, 1, 1)),
        })
    };

    // スタックリソースの初期化
    let resources = STACK_RESOURCES.init(StackResources::new());

    // ネットワークスタックとランナーを作成
    let (stack, net_runner) = embassy_net::new(
        device,
        config,
        resources,
        seed,
    );

    let stack = STACK.init(stack);

    info!("Network stack initialized");

    Ok((stack, w5500_runner, net_runner))
}

/// DHCP設定が完了するまで待機
pub async fn wait_for_config(stack: &'static NetworkStack) {
    info!("Waiting for DHCP...");
    let mut timeout_count = 0;
    const TIMEOUT_SECONDS: u32 = 30; // 30秒のタイムアウト
    
    loop {
        if let Some(config) = stack.config_v4() {
            info!("DHCP configuration complete");
            info!("IP address: {}", config.address);
            if let Some(gateway) = config.gateway {
                info!("Gateway: {}", gateway);
            }
            return;
        }
        
        // タイムアウトチェック（1秒ごと）
        Timer::after_secs(1).await;
        timeout_count += 1;
        
        if timeout_count >= TIMEOUT_SECONDS {
            warn!("DHCP timeout after {} seconds", TIMEOUT_SECONDS);
            warn!("Network may not be configured. Check cable connection and DHCP server.");
            return; // タイムアウトしても続行（静的IPにフォールバックする可能性がある）
        }
        
        if timeout_count % 5 == 0 {
            info!("Still waiting for DHCP... ({}s)", timeout_count);
        }
        
        yield_now().await;
    }
}

/// W5500イーサネットタスク
pub async fn ethernet_task<SPI>(runner: W5500Runner<SPI>) -> !
where
    SPI: embedded_hal_async::spi::SpiDevice,
{
    runner.run().await
}

/// ネットワークスタックのタスク
pub async fn net_task(mut runner: NetRunner) -> ! {
    runner.run().await
}

