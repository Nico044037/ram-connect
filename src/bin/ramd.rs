use axum::{
 body::Bytes, extract::{DefaultBodyLimit, Path, Query, State},
 http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Response},
 routing::{delete, get, post, put}, Json, Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::SocketAddr, sync::{Arc, Mutex}};
use subtle::ConstantTimeEq;
use uuid::Uuid;
const MAX_TRANSFER_BYTES: usize = 1024 * 1024;
const DEFAULT_POOL_PERCENT: usize = 90;
const MAX_TRANSFER_BYTES: usize = 1024 * 1024;
#[derive(Clone)] struct AppState { token_hash: [u8;32], max_pool_bytes: usize, pool: Arc<Mutex<Pool>> }
struct Pool { allocated_bytes: usize, allocations: HashMap<String, AllocationData> }
struct AllocationData { owner: String, bytes: Vec<u8> }
#[derive(Serialize)] struct AllocationResponse { id: String, size_bytes: usize }
#[derive(Serialize)] struct StatusResponse { allocated_bytes: usize, allocation_count: usize, max_pool_bytes: usize, max_allocation_bytes: usize }
#[derive(Deserialize)] struct AllocateRequest { size_bytes: usize }
#[derive(Deserialize)] struct ReadQuery { length: usize }
fn error(status: StatusCode, message: &'static str) -> Response { (status, message).into_response() }
fn owner_from_headers(headers: &HeaderMap, state: &AppState) -> Option<String> {
 let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
 let token = value.strip_prefix("Bearer ")?;
 let digest: [u8;32] = Sha256::digest(token.as_bytes()).into();
 if bool::from(digest.ct_eq(&state.token_hash)) { Some(hex::encode(digest)) } else { None }
}
async fn status(State(state): State<AppState>, headers: HeaderMap) -> Response {
 if owner_from_headers(&headers,&state).is_none() { return error(StatusCode::UNAUTHORIZED,"unauthorized"); }
 let pool=state.pool.lock().unwrap();
 Json(StatusResponse { allocated_bytes:pool.allocated_bytes, allocation_count:pool.allocations.len(),
 max_pool_bytes:state.max_pool_bytes,max_allocation_bytes:state.max_pool_bytes }).into_response()
}
async fn allocate(State(state):State<AppState>,headers:HeaderMap,Json(request):Json<AllocateRequest>)->Response {
 let owner=match owner_from_headers(&headers,&state){Some(v)=>v,None=>return error(StatusCode::UNAUTHORIZED,"unauthorized")};
 if request.size_bytes==0 || request.size_bytes>state.max_pool_bytes { return error(StatusCode::BAD_REQUEST,"allocation must be between 1 byte and the configured pool limit"); }
 let mut pool=state.pool.lock().unwrap();
 let total=match pool.allocated_bytes.checked_add(request.size_bytes){Some(v)=>v,None=>return error(StatusCode::INSUFFICIENT_STORAGE,"pool size overflow")};
 if total>state.max_pool_bytes{return error(StatusCode::INSUFFICIENT_STORAGE,"pool quota exceeded");}
 let mut bytes=Vec::new();
 if bytes.try_reserve_exact(request.size_bytes).is_err(){return error(StatusCode::INSUFFICIENT_STORAGE,"allocation failed");}
 bytes.resize(request.size_bytes,0);
 let id=Uuid::new_v4().to_string();
 pool.allocations.insert(id.clone(),AllocationData{owner,bytes}); pool.allocated_bytes=total;
 (StatusCode::CREATED,Json(AllocationResponse{id,size_bytes:request.size_bytes})).into_response()
}
async fn write(State(state):State<AppState>,headers:HeaderMap,Path((id,offset)):Path<(String,usize)>,body:Bytes)->Response {
 let owner=match owner_from_headers(&headers,&state){Some(v)=>v,None=>return error(StatusCode::UNAUTHORIZED,"unauthorized")};
 if body.is_empty() || body.len()>MAX_TRANSFER_BYTES{return error(StatusCode::PAYLOAD_TOO_LARGE,"write must contain 1 byte to 1 MiB");}
 let mut pool=state.pool.lock().unwrap();
 let allocation=match pool.allocations.get_mut(&id){Some(v) if v.owner==owner=>v,_=>return error(StatusCode::NOT_FOUND,"allocation not found")};
 let end=match offset.checked_add(body.len()){Some(v)=>v,None=>return error(StatusCode::RANGE_NOT_SATISFIABLE,"offset overflow")};
 if end>allocation.bytes.len(){return error(StatusCode::RANGE_NOT_SATISFIABLE,"write exceeds allocation bounds");}
 allocation.bytes[offset..end].copy_from_slice(&body); StatusCode::NO_CONTENT.into_response()
}
async fn read(State(state):State<AppState>,headers:HeaderMap,Path((id,offset)):Path<(String,usize)>,Query(query):Query<ReadQuery>)->Response {
 let owner=match owner_from_headers(&headers,&state){Some(v)=>v,None=>return error(StatusCode::UNAUTHORIZED,"unauthorized")};
 if query.length==0 || query.length>MAX_TRANSFER_BYTES{return error(StatusCode::BAD_REQUEST,"read length must be between 1 byte and 1 MiB");}
 let pool=state.pool.lock().unwrap();
 let allocation=match pool.allocations.get(&id){Some(v) if v.owner==owner=>v,_=>return error(StatusCode::NOT_FOUND,"allocation not found")};
 let end=match offset.checked_add(query.length){Some(v)=>v,None=>return error(StatusCode::RANGE_NOT_SATISFIABLE,"offset overflow")};
 if end>allocation.bytes.len(){return error(StatusCode::RANGE_NOT_SATISFIABLE,"read exceeds allocation bounds");}
 let mut response=allocation.bytes[offset..end].to_vec().into_response();
 response.headers_mut().insert(header::CONTENT_TYPE,"application/octet-stream".parse().unwrap()); response
}
async fn free(State(state):State<AppState>,headers:HeaderMap,Path(id):Path<String>)->Response {
 let owner=match owner_from_headers(&headers,&state){Some(v)=>v,None=>return error(StatusCode::UNAUTHORIZED,"unauthorized")};
 let mut pool=state.pool.lock().unwrap();
 match pool.allocations.get(&id){Some(v) if v.owner==owner=>{},_=>return error(StatusCode::NOT_FOUND,"allocation not found")}
 if let Some(value)=pool.allocations.remove(&id){pool.allocated_bytes=pool.allocated_bytes.saturating_sub(value.bytes.len());}
 StatusCode::NO_CONTENT.into_response()
}
#[tokio::main] async fn main()->Result<(),Box<dyn std::error::Error>> {
 let token=std::env::var("RAMCONNECT_TOKEN").map_err(|_|"Set RAMCONNECT_TOKEN to a random secret of at least 32 characters")?;
 if token.len()<32{return Err("RAMCONNECT_TOKEN must contain at least 32 characters".into());}
 let mut system=sysinfo::System::new();
 system.refresh_memory();
 let available=system.available_memory();
 let default_pool=available.saturating_mul(DEFAULT_POOL_PERCENT as u64)/100;
 let max_pool_bytes=std::env::var("RAMCONNECT_MAX_POOL_BYTES").ok().and_then(|v|v.parse().ok()).unwrap_or_else(||usize::try_from(default_pool).unwrap_or(usize::MAX));
 if max_pool_bytes==0{return Err("RAMCONNECT_MAX_POOL_BYTES must be greater than zero".into());}
 let port:u16=std::env::args().nth(1).and_then(|v|v.parse().ok()).unwrap_or(8765);
 let state=AppState{token_hash:Sha256::digest(token.as_bytes()).into(),max_pool_bytes,
 pool:Arc::new(Mutex::new(Pool{allocated_bytes:0,allocations:HashMap::new()}))};
 let app=Router::new().route("/v1/status",get(status)).route("/v1/allocations",post(allocate))
 .route("/v1/allocations/:id",delete(free)).route("/v1/allocations/:id/:offset",put(write).get(read))
 .layer(DefaultBodyLimit::max(MAX_TRANSFER_BYTES)).with_state(state);
 let address=SocketAddr::from(([127,0,0,1],port));
 let listener=tokio::net::TcpListener::bind(address).await?;
 println!("RAM Connect memory node listening on http://{} (loopback only)",address);
 println!("Pool quota: {} MiB (90% of available RAM at startup unless overridden); max allocation: pool size; max transfer: 1 MiB",max_pool_bytes/1024/1024);
 println!("Connect other PCs through SSH. Do not bind this service publicly.");
 axum::serve(listener,app).await?; Ok(())
}
