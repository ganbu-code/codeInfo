use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeDossier {
    pub schema_version: u32,
    pub repository: RepositoryRef,
    pub change: ChangeRef,
    /// 固定包含 10 个问题；没有证据的项 status=unknown。
    pub answers: Vec<DossierAnswer>,
    pub performance: PerformanceProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryRef {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeRef {
    /// commit / live / turn
    #[serde(default)]
    pub source: String,
    pub sha: String,
    pub short: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierAnswer {
    /// goal / what_changed / how_changed / why / impact / risk /
    /// reasonableness / resources / performance / visual
    pub id: String,
    /// answered / partial / unknown
    pub status: String,
    pub text: String,
    #[serde(default)]
    pub items: Vec<String>,
    #[serde(default)]
    pub evidence: Vec<DossierEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierEvidence {
    /// commit / source / diff / risk / test / coverage / metric
    pub kind: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub line: usize,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Complexity {
    pub class: String,
    /// inferred / unknown
    pub status: String,
    /// low / medium / high
    pub confidence: String,
    #[serde(default)]
    pub basis: Vec<String>,
    #[serde(skip)]
    pub rank: u8,
}

impl Complexity {
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            class: "unknown".to_string(),
            status: "unknown".to_string(),
            confidence: "low".to_string(),
            basis: vec![reason.into()],
            rank: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StaticMetrics {
    pub lines: usize,
    pub loops: usize,
    pub max_loop_depth: usize,
    pub branches: usize,
    pub allocation_sites: usize,
    pub allocations_in_loop: usize,
    pub collection_writes: usize,
    pub io_calls: usize,
    pub db_calls: usize,
    pub locks: usize,
    pub recursive_calls: usize,
    /// 方法级控制流图（CFG）交叉校验；0 表示未生成。
    #[serde(default)]
    pub cfg_nodes: usize,
    #[serde(default)]
    pub cfg_edges: usize,
    #[serde(default)]
    pub cfg_decisions: usize,
    #[serde(default)]
    pub cfg_loops: usize,
    #[serde(default)]
    pub cfg_cyclomatic: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodPerformance {
    pub name: String,
    pub file: String,
    pub change: String,
    pub start_line: usize,
    pub end_line: usize,
    pub time: Complexity,
    pub space: Complexity,
    pub metrics: StaticMetrics,
    #[serde(default)]
    pub evidence: Vec<DossierEvidence>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AggregatePerformance {
    pub time_complexity: String,
    pub space_complexity: String,
    pub confidence: String,
    pub changed_methods: usize,
    pub lines: usize,
    pub loops: usize,
    pub max_loop_depth: usize,
    pub allocations: usize,
    pub allocations_in_loop: usize,
    pub collection_writes: usize,
    pub io_calls: usize,
    pub db_calls: usize,
    pub locks: usize,
    pub recursive_calls: usize,
    #[serde(default)]
    pub cfg_nodes: usize,
    #[serde(default)]
    pub cfg_edges: usize,
    #[serde(default)]
    pub cfg_decisions: usize,
    #[serde(default)]
    pub cfg_loops: usize,
    #[serde(default)]
    pub cfg_cyclomatic: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeMeasurement {
    /// not_measured / measured / failed
    pub status: String,
    pub reason: String,
    #[serde(default)]
    pub metrics: Vec<RuntimeMetric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeMetric {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceProfile {
    /// changed_methods / unavailable
    pub scope: String,
    #[serde(default)]
    pub methods: Vec<MethodPerformance>,
    pub aggregate: AggregatePerformance,
    pub runtime: RuntimeMeasurement,
}
