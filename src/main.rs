#![no_std]
#![no_main]

mod network;
mod tcp_server;

use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::{
    clocks::RoscRng,
    gpio::{Input, Level, Output, Pull},
    peripherals::SPI0,
    spi::{Async, Config as SpiConfig, Spi},
};
use embassy_time::Timer;
use embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice;
use embassy_sync::mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

// W5500のピン設定（必要に応じて変更）
// SPI0を使用する場合:
// - MOSI: GP19
// - MISO: GP16
// - SCK: GP18
// - CS: GP17
// - INT: GP21
// - RST: GP20

type ExclusiveSpiDevice = SpiDevice<'static, CriticalSectionRawMutex, Spi<'static, SPI0, Async>, Output<'static>>;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("Starting W5500 TCP API Server...");

    let p = embassy_rp::init(Default::default());
    let mut rng = RoscRng;

    // LEDの初期化（デバッグ用）
    let mut led = Output::new(p.PIN_25, Level::Low);

    // SPIバスの初期化（SPI0を使用、Asyncモード）
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 50_000_000; // 50MHz（W5500は最大80MHzをサポート）
    let (miso, mosi, clk) = (p.PIN_16, p.PIN_19, p.PIN_18);
    let spi = Spi::new(p.SPI0, clk, mosi, miso, p.DMA_CH0, p.DMA_CH1, spi_config);
    let cs = Output::new(p.PIN_17, Level::High);
    let w5500_int = Input::new(p.PIN_21, Pull::Up);
    let w5500_reset = Output::new(p.PIN_20, Level::High);

    // embassy-embedded-halのSpiDeviceを使用
    static SPI_BUS: StaticCell<Mutex<CriticalSectionRawMutex, Spi<'static, SPI0, Async>>> = StaticCell::new();
    let spi_bus = SPI_BUS.init(Mutex::new(spi));
    let spi_device = SpiDevice::new(&*spi_bus, cs);

    // MACアドレス（必要に応じて変更）
    let mac_addr = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];

    // ランダムシードを生成
    let seed = rng.next_u64();

    // ネットワークスタックの初期化（DHCPを使用）
    let (stack, w5500_runner, net_runner) = match network::init_network(
        spi_device,
        w5500_int,
        w5500_reset,
        mac_addr,
        true,
        seed,
    )
    .await
    {
        Ok(result) => {
            info!("Network initialized successfully");
            led.set_high(); // ネットワーク初期化成功を示す
            result
        }
        Err(e) => {
            error!("Failed to initialize network: {}", e);
            loop {
                // エラー時はLEDを点滅させる
                led.set_high();
                Timer::after_millis(100).await;
                led.set_low();
                Timer::after_millis(100).await;
            }
        }
    };

    // W5500イーサネットタスクをspawn
    spawner.spawn(ethernet_task(w5500_runner)).unwrap();

    // ネットワークスタックタスクをspawn（DHCP処理に必要）
    spawner.spawn(net_task(net_runner)).unwrap();

    // DHCP設定が完了するまで待機（ネットワークスタックが実行された後）
    network::wait_for_config(stack).await;

    // TCPサーバータスクをspawn
    spawner.spawn(tcp_server_task(stack)).unwrap();

    info!("All tasks spawned, entering main loop");

    // メインループ（必要に応じて他の処理を追加）
    loop {
        // 定期的にLEDを点滅させて動作確認
        led.set_high();
        Timer::after_secs(2).await;
        led.set_low();
        Timer::after_secs(2).await;
    }
}

#[embassy_executor::task]
async fn ethernet_task(runner: network::W5500Runner<ExclusiveSpiDevice>) -> ! {
    network::ethernet_task(runner).await
}

#[embassy_executor::task]
async fn net_task(runner: network::NetRunner) -> ! {
    network::net_task(runner).await
}

#[embassy_executor::task]
async fn tcp_server_task(stack: &'static network::NetworkStack) {
    tcp_server::tcp_server_task(stack).await;
}