//! Bounded native CPU compute jobs. No arbitrary code execution.
use serde::{Deserialize, Serialize};
use std::thread;

pub const MAX_VECTOR_ELEMENTS: usize = 32_000;

#[derive(Debug, Deserialize, Serialize)]
pub struct VectorAddRequest {
    pub a: Vec<f32>,
    pub b: Vec<f32>,
}

#[derive(Debug, Serialize)]
pub struct VectorAddResponse {
    pub operation: &'static str,
    pub backend: &'static str,
    pub elements: usize,
    pub result: Vec<f32>,
}

pub fn vector_add(request: VectorAddRequest) -> Result<VectorAddResponse, &'static str> {
    if request.a.len() != request.b.len() {
        return Err("vector lengths must match");
    }
    let len = request.a.len();
    if len == 0 || len > MAX_VECTOR_ELEMENTS {
        return Err("vector length must be between 1 and 32000 elements");
    }
    let workers = thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(len);
    let chunk_size = (len + workers - 1) / workers;
    let mut result = vec![0.0f32; len];
    thread::scope(|scope| {
        for (index, output) in result.chunks_mut(chunk_size).enumerate() {
            let start = index * chunk_size;
            let end = start + output.len();
            let a = &request.a[start..end];
            let b = &request.b[start..end];
            scope.spawn(move || {
                for ((slot, left), right) in output.iter_mut().zip(a).zip(b) {
                    *slot = *left + *right;
                }
            });
        }
    });
    Ok(VectorAddResponse {
        operation: "vector_add",
        backend: if workers > 1 { "cpu_parallel" } else { "cpu" },
        elements: len,
        result,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_vectors() {
        let out = vector_add(VectorAddRequest { a: vec![1.0, 2.5, -1.0], b: vec![3.0, 0.5, 4.0] }).unwrap();
        assert_eq!(out.result, vec![4.0, 3.0, 3.0]);
    }
    #[test]
    fn rejects_mismatched_vectors() {
        assert!(vector_add(VectorAddRequest { a: vec![1.0], b: vec![] }).is_err());
    }
}
