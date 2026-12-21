use reqwest::{Client, StatusCode};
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
pub struct RamMesh {
    nodes: Vec<RamClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshAllocation {
    pub node_index: usize,
    pub id: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshSegment {
    pub node_index: usize,
    pub id: String,
    pub offset: usize,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributedAllocation {
    pub size_bytes: usize,
    pub segments: Vec<MeshSegment>,
}

impl RamMesh {
    pub fn new(nodes: Vec<RamClient>) -> RamResult<Self> {
        if nodes.is_empty() {
            return Err("RamMesh requires at least one node.".into());
        }
        Ok(Self { nodes })
    }

    /// Distributes one logical memory region over all available nodes.
    /// Each segment is an ordinary allocation on exactly one node.
    pub async fn allocate_distributed(&self, size_bytes: usize) -> RamResult<DistributedAllocation> {
        if size_bytes == 0 {
            return Err("Distributed allocation size must be greater than zero.".into());
        }
        let mut candidates: Vec<(usize, usize, usize)> = Vec::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if let Ok(status) = node.status().await {
                let free = status.max_pool_bytes.saturating_sub(status.allocated_bytes);
                if status.accepting_allocations && free > 0 && status.max_allocation_bytes > 0 {
                    candidates.push((index, free, status.max_allocation_bytes));
                }
            }
        }
        candidates.sort_by(|a, b| b.1.cmp(&a.1));
        let mut remaining = size_bytes;
        let mut segments: Vec<MeshSegment> = Vec::new();
        for (node_index, mut free, max_single) in candidates {
            while remaining > 0 && free > 0 {
                let chunk = remaining.min(free).min(max_single);
                match self.nodes[node_index].allocate(chunk).await {
                    Ok(block) => {
                        let segment_offset = size_bytes - remaining;
                        segments.push(MeshSegment {
                            node_index,
                            id: block.id,
                            offset: segment_offset,
                            size_bytes: block.size_bytes,
                        });
                        remaining -= block.size_bytes;
                        free = free.saturating_sub(block.size_bytes);
                    }
                    Err(_) => break,
                }
            }
            if remaining == 0 { break; }
        }
        if remaining > 0 {
            for segment in &segments {
                let _ = self.nodes[segment.node_index].free(&segment.id).await;
            }
            return Err(format!("Insufficient connected RAM capacity; {} bytes could not be allocated.", remaining).into());
        }
        Ok(DistributedAllocation { size_bytes, segments })
    }

    pub async fn write_distributed(&self, allocation: &DistributedAllocation, offset: usize, data: &[u8]) -> RamResult<()> {
        let end = offset.checked_add(data.len()).ok_or("write range overflow")?;
        if end > allocation.size_bytes { return Err("write exceeds distributed allocation bounds".into()); }
        for segment in &allocation.segments {
            let seg_start = segment.offset;
            let seg_end = seg_start + segment.size_bytes;
            let overlap_start = offset.max(seg_start);
            let overlap_end = end.min(seg_end);
            if overlap_start < overlap_end {
                let source_start = overlap_start - offset;
                let source_end = overlap_end - offset;
                self.nodes[segment.node_index]
                    .write(&segment.id, overlap_start - seg_start, &data[source_start..source_end])
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn read_distributed(&self, allocation: &DistributedAllocation, offset: usize, length: usize) -> RamResult<Vec<u8>> {
        let end = offset.checked_add(length).ok_or("read range overflow")?;
        if length == 0 || end > allocation.size_bytes { return Err("read exceeds distributed allocation bounds".into()); }
        let mut output = vec![0u8; length];
        let mut copied = 0usize;
        for segment in &allocation.segments {
            let seg_start = segment.offset;
            let seg_end = seg_start + segment.size_bytes;
            let overlap_start = offset.max(seg_start);
            let overlap_end = end.min(seg_end);
            if overlap_start < overlap_end {
                let bytes = self.nodes[segment.node_index]
                    .read(&segment.id, overlap_start - seg_start, overlap_end - overlap_start)
                    .await?;
                let dest_start = overlap_start - offset;
                output[dest_start..dest_start + bytes.len()].copy_from_slice(&bytes);
                copied += bytes.len();
            }
        }
        if copied != length { return Err("distributed allocation contains a missing segment".into()); }
        Ok(output)
    }

    pub async fn free_distributed(&self, allocation: &DistributedAllocation) -> RamResult<()> {
        let mut first_error: Option<String> = None;
        for segment in &allocation.segments {
            if let Err(error) = self.nodes[segment.node_index].free(&segment.id).await {
                // A previous partial cleanup may already have released this segment.
                if !error.to_string().contains("HTTP 404") && first_error.is_none() {
                    first_error = Some(error.to_string());
                }
            }
        }
        if let Some(error) = first_error { return Err(error.into()); }
        Ok(())
    }

    /// Allocates one block on the node with the most available capacity.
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
                Ok(allocation) => return Ok(MeshAllocation { node_index, id: allocation.id, size_bytes: allocation.size_bytes }),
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
