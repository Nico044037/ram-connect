use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::error::Error;
pub type RamResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// HTTP SDK for RAM Connect's authenticated remote-memory API.
/// Use loopback HTTP through an SSH tunnel or HTTPS through a trusted private VPN.
#[derive(Clone)]
pub struct RamClient { base_url: String, token: String, http: Client }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Allocation { pub id: String, pub size_bytes: usize }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolStatus {
    pub allocated_bytes: usize, pub allocation_count: usize,
    pub max_pool_bytes: usize, pub max_allocation_bytes: usize,
}
impl RamClient {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> RamResult<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let token = token.into();
        if !base_url.starts_with("http://127.0.0.1:")
            && !base_url.starts_with("http://localhost:")
            && !base_url.starts_with("https://") {
            return Err("Use loopback HTTP through SSH, or HTTPS through a trusted private VPN.".into());
        }
        if token.len() < 32 { return Err("Token must contain at least 32 characters.".into()); }
        Ok(Self { base_url, token, http: Client::new() })
    }
    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, format!("{}{}", self.base_url, path)).bearer_auth(&self.token)
    }
    pub async fn status(&self) -> RamResult<PoolStatus> {
        let response = self.request(reqwest::Method::GET, "/v1/status").send().await?;
        Ok(check(response).await?.json().await?)
    }
    pub async fn allocate(&self, size_bytes: usize) -> RamResult<Allocation> {
        #[derive(Serialize)] struct Request { size_bytes: usize }
        let response = self.request(reqwest::Method::POST, "/v1/allocations")
            .json(&Request { size_bytes }).send().await?;
        Ok(check(response).await?.json().await?)
    }
    pub async fn write(&self, id: &str, offset: usize, data: &[u8]) -> RamResult<()> {
        let path = format!("/v1/allocations/{}/{}", id, offset);
        let response = self.request(reqwest::Method::PUT, &path)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(data.to_vec()).send().await?;
        check(response).await?; Ok(())
    }
    pub async fn read(&self, id: &str, offset: usize, length: usize) -> RamResult<Vec<u8>> {
        let path = format!("/v1/allocations/{}/{}?length={}", id, offset, length);
        let response = self.request(reqwest::Method::GET, &path).send().await?;
        Ok(check(response).await?.bytes().await?.to_vec())
    }
    pub async fn free(&self, id: &str) -> RamResult<()> {
        let response = self.request(reqwest::Method::DELETE, &format!("/v1/allocations/{}", id)).send().await?;
        check(response).await?; Ok(())
    }
}
async fn check(response: reqwest::Response) -> RamResult<reqwest::Response> {
    if response.status().is_success() { return Ok(response); }
    let status: StatusCode = response.status();
    let message = response.text().await.unwrap_or_default();
    Err(format!("RAM Connect returned HTTP {}: {}", status, message).into())
}

/// A logical pool spanning several RAM Connect nodes.
/// Each allocation lives on exactly one node; calls route through its index.
pub struct RamMesh { nodes: Vec<RamClient> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshAllocation {
    pub node_index: usize,
    pub id: String,
    pub size_bytes: usize,
}

impl RamMesh {
    pub fn new(nodes: Vec<RamClient>) -> RamResult<Self> {
        if nodes.is_empty() { return Err("RamMesh requires at least one node.".into()); }
        Ok(Self { nodes })
    }

    pub async fn allocate(&self, size_bytes: usize) -> RamResult<MeshAllocation> {
        let mut candidates: Vec<(usize, usize)> = Vec::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if let Ok(status) = node.status().await {
                let free = status.max_pool_bytes.saturating_sub(status.allocated_bytes);
                if free >= size_bytes { candidates.push((index, status.allocated_bytes)); }
            }
        }
        candidates.sort_by_key(|candidate| candidate.1);
        let mut last_error = String::from("No connected RAM node has enough free capacity.");
        for (node_index, _) in candidates {
            match self.nodes[node_index].allocate(size_bytes).await {
                Ok(allocation) => return Ok(MeshAllocation {
                    node_index, id: allocation.id, size_bytes: allocation.size_bytes,
                }),
                Err(error) => last_error = error.to_string(),
            }
        }
        Err(last_error.into())
    }

    pub async fn write(&self, allocation: &MeshAllocation, offset: usize, data: &[u8]) -> RamResult<()> {
        let node = self.nodes.get(allocation.node_index).ok_or("Invalid mesh node index")?;
        node.write(&allocation.id, offset, data).await
    }

    pub async fn read(&self, allocation: &MeshAllocation, offset: usize, length: usize) -> RamResult<Vec<u8>> {
        let node = self.nodes.get(allocation.node_index).ok_or("Invalid mesh node index")?;
        node.read(&allocation.id, offset, length).await
    }

    pub async fn free(&self, allocation: &MeshAllocation) -> RamResult<()> {
        let node = self.nodes.get(allocation.node_index).ok_or("Invalid mesh node index")?;
        node.free(&allocation.id).await
    }
}
