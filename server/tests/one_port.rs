//! One port answers both plain HTTP and gRPC.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use spider_proto::spider::v1::ListWorkspacesRequest;
use spider_proto::spider::v1::auth_client::AuthClient;
use spider_server::Config;

#[tokio::test]
async fn http_and_grpc_share_one_port() {
    let (addr, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");

    let mut http = tokio::net::TcpStream::connect(addr)
        .await
        .expect("the port is open");
    http.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .expect("the request goes out");
    let mut response = String::new();
    http.read_to_string(&mut response)
        .await
        .expect("the response comes back");
    assert!(
        response.starts_with("HTTP/1.1 200"),
        "plain HTTP over the same port: {response}"
    );

    let mut auth = AuthClient::connect(format!("http://{addr}"))
        .await
        .expect("gRPC connects over the same port");
    let workspaces = auth
        .list_workspaces(ListWorkspacesRequest {})
        .await
        .expect("the gRPC call is answered")
        .into_inner();
    assert_eq!(workspaces.workspaces.len(), 2);
}
