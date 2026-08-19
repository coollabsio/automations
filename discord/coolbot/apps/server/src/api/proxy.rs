use std::{net::IpAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, Request},
    middleware::Next,
    response::Response,
};

use crate::bot::State as BotState;

pub async fn resolve_client_ip(
    State(state): State<Arc<BotState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    mut request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let client_ip = trusted_client_ip(request.headers(), peer, state.trusted_proxy_hops);
    request.extensions_mut().insert(client_ip);
    next.run(request).await
}

fn trusted_client_ip(headers: &HeaderMap, peer: std::net::SocketAddr, hops: usize) -> IpAddr {
    if hops == 0 || !is_private(peer.ip()) {
        return peer.ip();
    }

    let mut chain = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .into_iter()
        .flat_map(|value| value.split(','))
        .filter_map(|value| value.trim().parse::<IpAddr>().ok())
        .collect::<Vec<_>>();
    chain.push(peer.ip());

    chain
        .len()
        .checked_sub(hops + 1)
        .and_then(|index| chain.get(index))
        .copied()
        .unwrap_or(peer.ip())
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}
