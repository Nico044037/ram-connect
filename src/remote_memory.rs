use reqwest::{Client, StatusCode};
use crate::{compute::ComputeDevice, compute_jobs::VectorAddResponse};
use serde::{Deserialize, Serialize};
use std::{error::Error, net::IpAddr};

pub type RamResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// HTTP SDK for RAM Connect's private-LAN API. The LAN is the trust boundary.
#[derive(Clone)]
pub struct RamClient {
    base_url: String,
    http: Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Allocation {
    pub id: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolStatus {
    pub node_id: String,
    pub node_name: String,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub allocated_bytes: usize,
    pub allocation_count: usize,
    pub max_pool_bytes: usize,
    pub max_allocation_bytes: usize,
    pub accepting_allocations: bool,
    #[serde(default)]
    pub addresses: Vec<IpAddr>,
    #[serde(default)]
    pub api_port: u16,
}

impl RamClient {
    pub fn new(base_url: impl Into<String>, _unused_token: impl Into<String>) -> RamResult<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let authority = base_url
            .strip_prefix("http://")
            .ok_or("RAM Connect nodes must use HTTP on the private LAN")?
            .split('/')
            .next()
            .ok_or("Invalid node endpoint")?;
        let host = authority.rsplit_once(':').map(|(host, _)| host).unwrap_or(authority);
        let ip: IpAddr = host.parse().map_err(|_| "Node endpoint must use a private IP address")?;
        let allowed = match ip {
            IpAddr::V4(v4) => v4.is_private() || v4.is_loopback(),
            IpAddr::V6(v6) => v6.is_unique_local() || v6.is_loopback(),
        };
        if !allowed {
            return Err("Only private LAN and loopback addresses are allowed.".into());
        }
        Ok(Self { base_url, http: Client::builder().timeout(std::time::Duration::from_secs(5)).build()? })
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, format!("{}{}", self.base_url, path))
    }

    pub async fn vector_add(&self, a: &[f32], b: &[f32]) -> RamResult<VectorAddResponse> {
        #[derive(Serialize)]
        struct Request<'a> { a: &'a [f32], b: &'a [f32] }
        let response = self.request(reqwest::Method::POST, "/v1/compute/vector-add")
            .json(&Request { a, b }).send().await?;
        Ok(check(response).await?.json().await?)
    }

    pub async fn compute_devices(&self) -> RamResult<Vec<ComputeDevice>> {
        let response = self.request(reqwest::Method::GET, "/v1/compute/devices").send().await?;
        Ok(check(response).await?.json().await?)
    }

    pub async fn status(&self) -> RamResult<PoolStatus> {
        let response = self.request(reqwest::Method::GET, "/v1/status").send().await?;
        Ok(check(response).await?.json().await?)
    }

    pub async fn set_accepting(&self, accepting: bool) -> RamResult<()> {
        #[derive(Serialize)]
        struct Request {
            accepting: bool,
        }
        let response = self.request(reqwest::Method::POST, "/v1/node/accepting")
            .json(&Request { accepting })
            .send()
            .await?;
        check(response).await?;
        Ok(())
    }

    pub async fn allocate(&self, size_bytes: usize) -> RamResult<Allocation> {
        #[derive(Serialize)]
        struct Request {
            size_bytes: usize,
        }
        let response = self.request(reqwest::Method::POST, "/v1/allocations")
            .json(&Request { size_bytes })
            .send()
            .await?;
        Ok(check(response).await?.json().await?)
    }

    pub async fn write(&self, id: &str, offset: usize, data: &[u8]) -> RamResult<()> {
        let path = format!("/v1/allocations/{}/{}", id, offset);
        let response = self.request(reqwest::Method::PUT, &path)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(data.to_vec())
            .send()
            .await?;
        check(response).await?;
        Ok(())
    }

    pub async fn read(&self, id: &str, offset: usize, length: usize) -> RamResult<Vec<u8>> {
        let path = format!("/v1/allocations/{}/{}?length={}", id, offset, length);
        let response = self.request(reqwest::Method::GET, &path).send().await?;
        Ok(check(response).await?.bytes().await?.to_vec())
    }

    pub async fn free(&self, id: &str) -> RamResult<()> {
        let response = self.request(reqwest::Method::DELETE, &format!("/v1/allocations/{}", id))
            .send()
            .await?;
        check(response).await?;
        Ok(())
    }
}

async fn check(response: reqwest::Response) -> RamResult<reqwest::Response> {
    if response.status().is_success() {
        return Ok(response);
    }
    let status: StatusCode = response.status();
    let message = response.text().await.unwrap_or_default();
    Err(format!("RAM Connect returned HTTP {}: {}", status, message).into())
}

/// A logical pool spanning several RAM Connect nodes.
/// Each allocation lives on exactly one node; calls route through its index.
pub struct RamMesh {
    nodes: Vec<RamClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshAllocation {
    pub node_index: usize,
    pub id: String,
    pub size_bytes: usize,
}

impl RamMesh {
    pub fn new(nodes: Vec<RamClient>) -> RamResult<Self> {
        if nodes.is_empty() {
            return Err("RamMesh requires at least one node.".into());
        }
        Ok(Self { nodes })
    }

    /// Splits independent vector-add work across the configured nodes.
    pub async fn vector_add(&self, a: &[f32], b: &[f32]) -> RamResult<Vec<f32>> {
        if a.len() != b.len() || a.is_empty() { return Err("vector inputs must be non-empty and equal length".into()); }
        let chunk_size = (a.len() + self.nodes.len() - 1) / self.nodes.len();
        let mut output = Vec::with_capacity(a.len());
        for (index, node) in self.nodes.iter().enumerate() {
            let start = index * chunk_size;
            if start >= a.len() { break; }
            let end = (start + chunk_size).min(a.len());
            let response = node.vector_add(&a[start..end], &b[start..end]).await?;
            output.extend(response.result);
        }
        Ok(output)
    }

    pub async fn allocate(&self, size_bytes: usize) -> RamResult<MeshAllocation> {
        let mut candidates: Vec<(usize, usize)> = Vec::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if let Ok(status) = node.status().await {
                let free = status.max_pool_bytes.saturating_sub(status.allocated_bytes);
                if status.accepting_allocations && free >= size_bytes {
                    candidates.push((index, status.allocated_bytes));
                }
            }
        }
        candidates.sort_by_key(|candidate| candidate.1);
        let mut last_error = String::from("No enabled RAM node has enough free capacity.");
        for (node_index, _) in candidates {
            match self.nodes[node_index].allocate(size_bytes).await {
                Ok(allocation) => return Ok(MeshAllocation {
                    node_index,
                    id: allocation.id,
                    size_bytes: allocation.size_bytes,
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
