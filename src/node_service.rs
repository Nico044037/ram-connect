use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
use sysinfo::System;
use uuid::Uuid;

const DEFAULT_POOL_PERCENT: usize = 70;
const MAX_TRANSFER_BYTES: usize = 1024 * 1024;
// Bound each allocation request so one client cannot reserve the whole pool.
const MAX_SINGLE_ALLOCATION_BYTES: usize = 256 * 1024 * 1024;
const DEFAULT_PORT: u16 = 8765;
const DISCOVERY_REQUEST: &[u8] = b"RAMCONNECT_DISCOVER_V1";

#[derive(Clone)]
struct AppState {
    node_id: String,
    node_name: String,
    accepting_allocations: Arc<AtomicBool>,
    max_pool_bytes: usize,
    addresses: Vec<IpAddr>,
    api_port: u16,
    pool: Arc<Mutex<Pool>>,
}

struct Pool {
    allocated_bytes: usize,
    allocations: HashMap<String, AllocationData>,
}
struct AllocationData {
    bytes: Vec<u8>,
}
#[derive(Serialize)]
struct AllocationResponse {
    id: String,
    size_bytes: usize,
}
#[derive(Serialize, Clone)]
struct StatusResponse {
    node_id: String,
    node_name: String,
    total_memory_bytes: u64,
    available_memory_bytes: u64,
    allocated_bytes: usize,
    allocation_count: usize,
    max_pool_bytes: usize,
    max_allocation_bytes: usize,
    accepting_allocations: bool,
    addresses: Vec<IpAddr>,
    api_port: u16,
}
#[derive(Deserialize)]
struct AllocateRequest {
    size_bytes: usize,
}
#[derive(Deserialize)]
struct ReadQuery {
    length: usize,
}
#[derive(Deserialize)]
struct AcceptingRequest {
    accepting: bool,
}

fn error(status: StatusCode, message: &'static str) -> Response {
    (status, message).into_response()
}

fn private_lan_ips() -> Result<Vec<IpAddr>, Box<dyn std::error::Error>> {
    let mut addresses = Vec::new();
    for interface in if_addrs::get_if_addrs()? {
        if let if_addrs::IfAddr::V4(v4) = interface.addr {
            if v4.ip.is_private() && !v4.ip.is_loopback() && !v4.ip.is_unspecified() {
                let ip = IpAddr::V4(v4.ip);
                if !addresses.contains(&ip) {
                    addresses.push(ip);
                }
            }
        }
    }
    addresses.sort_by_key(|ip| match ip { IpAddr::V4(v4) => u32::from(*v4), _ => 0 });
    if addresses.is_empty() {
        return Err("No private IPv4 LAN interfaces found. Connect to a private network first.".into());
    }
    Ok(addresses)
}

fn current_status(state: &AppState) -> StatusResponse {
    let mut system = System::new();
    system.refresh_memory();
    let pool = state.pool.lock().unwrap();
    StatusResponse {
        node_id: state.node_id.clone(),
        node_name: state.node_name.clone(),
        total_memory_bytes: system.total_memory(),
        available_memory_bytes: system.available_memory(),
        allocated_bytes: pool.allocated_bytes,
        allocation_count: pool.allocations.len(),
        max_pool_bytes: state.max_pool_bytes,
        max_allocation_bytes: MAX_SINGLE_ALLOCATION_BYTES.min(state.max_pool_bytes),
        accepting_allocations: state.accepting_allocations.load(Ordering::Relaxed),
        addresses: state.addresses.clone(),
        api_port: state.api_port,
    }
}

fn start_discovery_responder(state: AppState, ip: IpAddr, port: u16) -> Result<(), Box<dyn std::error::Error>> {
    // Bind discovery to the same private interface as the HTTP API.
    let socket = UdpSocket::bind(SocketAddr::new(ip, port))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    thread::Builder::new()
        .name("ramconnect-lan-discovery".into())
        .spawn(move || {
            let mut buffer = [0u8; 256];
            loop {
                match socket.recv_from(&mut buffer) {
                    Ok((length, source)) => {
                        let source_is_private = match source.ip() {
                            IpAddr::V4(ip) => ip.is_private() || ip.is_loopback(),
                            IpAddr::V6(ip) => ip.is_unique_local() || ip.is_loopback(),
                        };
                        if !source_is_private || &buffer[..length] != DISCOVERY_REQUEST {
                            continue;
                        }
                        if let Ok(payload) = serde_json::to_vec(&current_status(&state)) {
                            let _ = socket.send_to(&payload, source);
                        }
                    }
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            || error.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(error) => {
                        eprintln!("LAN discovery socket error: {error}");
                        thread::sleep(Duration::from_millis(500));
                    }
                }
            }
        })?;
    Ok(())
}

async fn status(State(state): State<AppState>) -> Json<StatusResponse> {
    Json(current_status(&state))
}

async fn set_accepting(
    State(state): State<AppState>,
    Json(request): Json<AcceptingRequest>,
) -> StatusCode {
    state.accepting_allocations.store(request.accepting, Ordering::Relaxed);
    StatusCode::NO_CONTENT
}

async fn allocate(
    State(state): State<AppState>,
    Json(request): Json<AllocateRequest>,
) -> Response {
    if !state.accepting_allocations.load(Ordering::Relaxed) {
        return error(StatusCode::SERVICE_UNAVAILABLE, "node is disabled for new allocations");
    }
    if request.size_bytes == 0 || request.size_bytes > MAX_SINGLE_ALLOCATION_BYTES {
        return error(StatusCode::BAD_REQUEST, "allocation must be between 1 byte and 256 MiB");
    }
    if request.size_bytes > state.max_pool_bytes {
        return error(StatusCode::INSUFFICIENT_STORAGE, "allocation exceeds this node's configured pool limit");
    }
    let mut pool = state.pool.lock().unwrap();
    let total = match pool.allocated_bytes.checked_add(request.size_bytes) {
        Some(value) => value,
        None => return error(StatusCode::INSUFFICIENT_STORAGE, "pool size overflow"),
    };
    if total > state.max_pool_bytes {
        return error(StatusCode::INSUFFICIENT_STORAGE, "pool quota exceeded");
    }
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(request.size_bytes).is_err() {
        return error(StatusCode::INSUFFICIENT_STORAGE, "allocation failed");
    }
    bytes.resize(request.size_bytes, 0);
    let id = Uuid::new_v4().to_string();
    pool.allocations.insert(id.clone(), AllocationData { bytes });
    pool.allocated_bytes = total;
    (StatusCode::CREATED, Json(AllocationResponse { id, size_bytes: request.size_bytes })).into_response()
}

async fn write(
    State(state): State<AppState>,
    Path((id, offset)): Path<(String, usize)>,
    body: Bytes,
) -> Response {
    if body.is_empty() || body.len() > MAX_TRANSFER_BYTES {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "write must contain 1 byte to 1 MiB");
    }
    let mut pool = state.pool.lock().unwrap();
    let allocation = match pool.allocations.get_mut(&id) {
        Some(value) => value,
        None => return error(StatusCode::NOT_FOUND, "allocation not found"),
    };
    let end = match offset.checked_add(body.len()) {
        Some(value) => value,
        None => return error(StatusCode::RANGE_NOT_SATISFIABLE, "offset overflow"),
    };
    if end > allocation.bytes.len() {
        return error(StatusCode::RANGE_NOT_SATISFIABLE, "write exceeds allocation bounds");
    }
    allocation.bytes[offset..end].copy_from_slice(&body);
    StatusCode::NO_CONTENT.into_response()
}

async fn read(
    State(state): State<AppState>,
    Path((id, offset)): Path<(String, usize)>,
    Query(query): Query<ReadQuery>,
) -> Response {
    if query.length == 0 || query.length > MAX_TRANSFER_BYTES {
        return error(StatusCode::BAD_REQUEST, "read length must be between 1 byte and 1 MiB");
    }
    let pool = state.pool.lock().unwrap();
    let allocation = match pool.allocations.get(&id) {
        Some(value) => value,
        None => return error(StatusCode::NOT_FOUND, "allocation not found"),
    };
    let end = match offset.checked_add(query.length) {
        Some(value) => value,
        None => return error(StatusCode::RANGE_NOT_SATISFIABLE, "offset overflow"),
    };
    if end > allocation.bytes.len() {
        return error(StatusCode::RANGE_NOT_SATISFIABLE, "read exceeds allocation bounds");
    }
    let mut response = allocation.bytes[offset..end].to_vec().into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, "application/octet-stream".parse().unwrap());
    response
}

async fn free(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let mut pool = state.pool.lock().unwrap();
    match pool.allocations.remove(&id) {
        Some(value) => {
            pool.allocated_bytes = pool.allocated_bytes.saturating_sub(value.bytes.len());
            StatusCode::NO_CONTENT.into_response()
        }
        None => error(StatusCode::NOT_FOUND, "allocation not found"),
    }
}

/// Starts the local RAM service on a background runtime thread.
pub fn start_service() -> Result<(), String> {
    thread::Builder::new()
        .name("ramconnect-memory-service".into())
        .spawn(|| {
            let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("Could not create RAM Connect runtime: {error}");
                    return;
                }
            };
            if let Err(error) = runtime.block_on(run_service()) {
                eprintln!("RAM Connect service stopped: {error}");
            }
        })
        .map(|_| ())
        .map_err(|error| error.to_string())
}

async fn run_service() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("RAMCONNECT_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let addresses = private_lan_ips()?;
    let primary_ip = addresses[0];
    let mut system = System::new();
    system.refresh_memory();
    let default_pool = system.available_memory().saturating_mul(DEFAULT_POOL_PERCENT as u64) / 100;
    let max_pool_bytes = std::env::var("RAMCONNECT_MAX_POOL_BYTES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| usize::try_from(default_pool).unwrap_or(usize::MAX));
    if max_pool_bytes == 0 {
        return Err("RAMCONNECT_MAX_POOL_BYTES must be greater than zero".into());
    }
    let node_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "RAM Connect node".into());
    let node_id = format!("{}@{}", node_name, primary_ip);
    let state = AppState {
        node_id,
        node_name,
        accepting_allocations: Arc::new(AtomicBool::new(true)),
        max_pool_bytes,
        addresses: addresses.clone(),
        api_port: port,
        pool: Arc::new(Mutex::new(Pool { allocated_bytes: 0, allocations: HashMap::new() })),
    };

    // One UDP responder and one TCP API listener for every private IPv4 interface.
    // All interfaces share the same port number, while retaining a single RAM pool.
    for ip in &addresses {
        start_discovery_responder(state.clone(), *ip, port)?;
    }

    let app = Router::new()
        .route("/v1/status", get(status))
        .route("/v1/node/accepting", post(set_accepting))
        .route("/v1/allocations", post(allocate))
        .route("/v1/allocations/:id", delete(free))
        .route("/v1/allocations/:id/:offset", put(write).get(read))
        .layer(DefaultBodyLimit::max(MAX_TRANSFER_BYTES))
        .with_state(state);

    let mut listeners = 0usize;
    for ip in &addresses {
        let address = SocketAddr::new(*ip, port);
        match tokio::net::TcpListener::bind(address).await {
            Ok(listener) => {
                listeners += 1;
                let app_for_interface = app.clone();
                tokio::spawn(async move {
                    if let Err(error) = axum::serve(listener, app_for_interface).await {
                        eprintln!("RAM Connect listener stopped: {error}");
                    }
                });
                println!("RAM Connect API listening on http://{address}");
            }
            Err(error) => eprintln!("Could not bind API on {address}: {error}"),
        }
    }
    if listeners == 0 {
        return Err("Could not bind RAM Connect API on any private LAN interface.".into());
    }
    println!("Node addresses advertised to every peer: {}", addresses.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
    println!("TCP API + UDP discovery use port {port} on every private IPv4 interface.");
    println!("All interfaces expose the same local RAM pool; addresses are alternate routes, not extra RAM.");
    println!("Pool quota: {} MiB (70% of available RAM at startup).", max_pool_bytes / 1024 / 1024);
    println!("No authentication: every device on this trusted private LAN can use this node.");
    // The owning executable controls this service lifetime.
    std::future::pending::<()>().await;
    #[allow(unreachable_code)]
    Ok(())
}
