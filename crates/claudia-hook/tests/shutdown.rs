//! A frontend can stop the daemon (the app then relaunches it).

use claudia_core::EngineConfig;
use claudiad::server::{Options, Server, Stop};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const TOKEN: &str = "00112233445566778899aabbccddeeff00112233";

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_message_stops_the_server() {
    let srv = Server::bind(Options {
        ws_port: 0,
        hook_port: 0,
        token: TOKEN.into(),
        engine: EngineConfig::default(),
        event_log: None,
        watch_config: None,
        event_log_path: None,
        force_log: false,
        claude_json: None,
        usage_from_claude_code: false,
    })
    .await
    .unwrap();
    let ws_addr = srv.ws_addr;
    let run = tokio::spawn(srv.run());

    // A bad token can't do it.
    assert!(tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token=nope")).await.is_err());

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token={TOKEN}")).await.unwrap();
    ws.next().await.unwrap().unwrap(); // initial state
    ws.send(Message::Text(r#"{"type":"shutdown"}"#.into())).await.unwrap();
    let stop = tokio::time::timeout(Duration::from_secs(5), run).await.expect("server did not stop");
    assert_eq!(stop.unwrap().unwrap(), Stop::Requested);
}
