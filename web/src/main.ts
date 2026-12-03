interface Repo {
  id: number;
  name: string;
  path: string;
  git?: unknown;
  watching: boolean;
  scanning: boolean;
  files: number;
  symbols: number;
  modules: number;
  last_indexed_at?: string | null;
}

interface GitMapRef {
  name: string;
  object: string;
  head: boolean;
  upstream?: string | null;
  remote: boolean;
}

interface GitFileChange {
  path: string;
  additions: number;
  deletions: number;
}

interface GitCommitInfo {
  hash: string;
  short: string;
  parents: string[];
  author: string;
  email: string;
  time: string;
  subject: string;
  refs: string[];
  is_head: boolean;
  is_today: boolean;
  additions: number;
  deletions: number;
  files: GitFileChange[];
}

interface GitMap {
  branch: string;
  head?: string | null;
  upstream?: string | null;
  remote?: string | null;
  ahead: number;
  behind: number;
  detached: boolean;
  clean: boolean;
  staged: number;
  unstaged: number;
  untracked: number;
  refs: GitMapRef[];
  commits: GitCommitInfo[];
  today: GitCommitInfo[];
  error?: string | null;
}

interface DiscoveredRepo {
  path: string;
  name: string;
  kind: string;
  markers: string[];
  git: boolean;
  already_registered: boolean;
}

interface Discovery {
  roots: string[];
  candidates: DiscoveredRepo[];
  truncated: boolean;
  scanned_dirs: number;
  duration_ms: number;
}

interface Entry {
  id: string;
  http_method: string;
  path: string;
  controller: string;
  controller_fqn: string;
  method: string;
  file: string;
  line: number;
  feature: string;
  business_goal?: string;
}

interface ModuleArtifacts {
  topics: string[];
  tables: string[];
  caches: string[];
  consumers: string[];
}

interface FeatureModule {
  id: string;
  name: string;
  technical_name: string;
  naming_source: string;
  category: string;
  entries: number;
  controllers: number;
  description?: string;
  sample_method?: string;
  sample_path?: string;
  primary_entry_id: string;
  artifacts: ModuleArtifacts;
}

interface FeatureCatalog {
  modules: FeatureModule[];
  entries: number;
  controllers: number;
}

interface ContractSchema {
  name: string;
  ty: string;
  required: boolean;
  notes: string;
  children: ContractSchema[];
}

interface ApiParam {
  name: string;
  location: string;
  ty: string;
  required: boolean;
  notes: string;
}

interface RequestContract {
  content_type: string;
  params: ApiParam[];
  body?: ContractSchema | null;
  note: string;
}

interface ResponseContract {
  raw_type: string;
  data_type: string;
  fields: ContractSchema[];
  note: string;
}

interface Technology {
  name: string;
  evidence: string;
}

interface ImplementationStep {
  kind: string;
  title: string;
  detail: string;
  evidence: string;
}

interface MainFlowChild {
  title: string;
  detail: string;
  file: string;
  line: number;
}

interface MainFlowStep {
  role: string;
  title: string;
  action: string;
  detail: string;
  input: string;
  output: string;
  file: string;
  line: number;
  evidence: string;
  children: MainFlowChild[];
}

interface MainFlow {
  summary: string;
  steps: MainFlowStep[];
}

interface ApiContract {
  entry: Entry;
  main_flow: MainFlow;
  request: RequestContract;
  response: ResponseContract;
  technologies: Technology[];
  implementation: ImplementationStep[];
  flow: ContractFlowGraph;
  flowchart: CfgGraph;
  feature_flow: CfgGraph;
  flowchart_methods: MethodRef[];
  tables: string[];
  side_effects: string[];
}

interface FeatureDetail {
  id: string;
  name: string;
  technical_name: string;
  entries: ApiContract[];
}

interface CfgNode {
  id: string;
  kind: string;
  label: string;
  detail: string;
  line: number;
  file?: string;
  owner?: string;
  depth?: number;
  calls?: { receiver?: string | null; method: string; line: number; args: number }[];
}

interface CfgEdge {
  from: string;
  to: string;
  label: string;
  kind: string;
}

interface CfgGraph {
  class: string;
  method: string;
  file: string;
  start_line: number;
  nodes: CfgNode[];
  edges: CfgEdge[];
  truncated?: boolean;
  max_depth?: number;
}

interface MethodRef {
  class_fqn: string;
  class: string;
  method: string;
  label: string;
  file: string;
  line: number;
}

interface ContractFlowNode {
  id: string;
  kind: string;
  label: string;
  detail: string;
  file: string;
  line: number;
  language: string;
  status: string;
  confidence: number;
  source_repo_id?: number;
  artifacts: Record<string, string>;
}

interface ContractFlowEdge {
  from: string;
  to: string;
  kind: string;
  evidence: string;
  confidence: number;
}

interface ContractFlowGraph {
  version: number;
  entry_id: string;
  language: string;
  nodes: ContractFlowNode[];
  edges: ContractFlowEdge[];
}

interface ChainNode {
  id: string;
  kind: string;
  label: string;
  detail: string;
  file: string;
  line: number;
  confidence: number;
  status: string;
}

interface ChainEdge {
  from: string;
  to: string;
  kind: string;
  evidence: string;
  confidence: number;
}

interface JvmInfo {
  signature: string;
  descriptor: string;
  class_file: string;
  line: number;
}

interface StoryBranch {
  kind: string;
  text: string;
  line: number;
}

interface StoryStage {
  index: number;
  params: string[];
  returns: string;
  branches: StoryBranch[];
  phase: string;
  kind: string;
  title: string;
  detail: string;
  evidence: string;
  confidence: number;
  risk: boolean;
}

interface Story {
  summary: {
    steps: number;
    read_tables: number;
    write_tables: number;
    caches: number;
    externals: number;
    unresolved: number;
  };
  stages: StoryStage[];
}

interface Chain {
  entry: Entry;
  nodes: ChainNode[];
  edges: ChainEdge[];
  tables: string[];
  side_effects: string[];
  unresolved: string[];
  jvm?: Record<string, JvmInfo>;
  jvm_classes: number;
  story?: Story;
}

interface ModuleSummary {
  id: number;
  name: string;
  evidence?: string;
  files: number;
  symbols: number;
}

interface JvmClassSummary {
  name: string;
  package: string;
  super_name?: string | null;
  interfaces: string[];
  class_file: string;
  is_interface: boolean;
  method_count: number;
  field_count: number;
  has_lines: boolean;
  is_test: boolean;
}

interface JvmOverview {
  classes: number;
  interface_count: number;
  method_count: number;
  call_count: number;
  line_count: number;
  total: number;
  page: number;
  page_size: number;
  items: JvmClassSummary[];
}

interface JvmCallDetail {
  owner: string;
  name: string;
  descriptor: string;
  line: number;
  opcode: string;
}

interface JvmMethodDetail {
  name: string;
  signature: string;
  descriptor: string;
  line: number;
  annotations?: AnnotationFact[];
  param_annotations?: AnnotationFact[][];
  calls: JvmCallDetail[];
}

interface JvmFieldDetail {
  name: string;
  descriptor: string;
  signature: string;
  annotations?: AnnotationFact[];
}

interface JvmClassDetail {
  name: string;
  package: string;
  super_name?: string | null;
  interfaces: string[];
  class_file: string;
  modified?: number | null;
  is_interface: boolean;
  is_test: boolean;
  source_file?: string | null;
  implementations: string[];
  annotations?: AnnotationFact[];
  fields: JvmFieldDetail[];
  methods: JvmMethodDetail[];
}


interface JvmTraceSlot {
  name: string;
  descriptor: string;
  slot: number;
  width: number;
}

interface JvmTraceFrame {
  id: string;
  node_id: string;
  class: string;
  method: string;
  signature: string;
  descriptor: string;
  file: string;
  line: number;
  depth: number;
  pushed_at: number;
  popped_at: number;
  is_static: boolean;
  max_stack: number;
  max_locals: number;
  slots: JvmTraceSlot[];
  allocations: string[];
}

interface JvmTraceObjectField {
  name: string;
  descriptor: string;
  signature: string;
}

interface JvmTraceObject {
  id: string;
  class: string;
  allocated_at: number;
  line: number;
  frame_id: string;
  fields: JvmTraceObjectField[];
}

interface JvmTraceClass {
  name: string;
  class_file: string;
  loaded_at: number;
  methods: number;
  fields: number;
  class_bytes: number;
}

interface JvmTraceStep {
  seq: number;
  kind: string;
  depth: number;
  method?: string | null;
  class_name?: string | null;
  detail: string;
  line: number;
  stack_depth: number;
  heap_count: number;
  metaspace_count: number;
  frame_id?: string | null;
  object_id?: string | null;
}

interface JvmTraceSummary {
  steps: number;
  max_depth: number;
  frames: number;
  heap_objects: number;
  metaspace_classes: number;
  class_bytes: number;
}

interface JvmTrace {
  entry: Entry;
  notes: string[];
  summary: JvmTraceSummary;
  steps: JvmTraceStep[];
  frames: JvmTraceFrame[];
  objects: JvmTraceObject[];
  metaspace: JvmTraceClass[];
  truncated: boolean;
}
interface JvmPackageGroup {
  name: string;
  label: string;
  classes: JvmClassSummary[];
}

interface JvmTree {
  classes: number;
  interface_count: number;
  method_count: number;
  call_count: number;
  line_count: number;
  total: number;
  packages: JvmPackageGroup[];
}

interface PackageTreeNode {
  segment: string;
  prefix: string;
  count: number;
  classes: JvmClassSummary[];
  children: PackageTreeNode[];
}


interface BriefSummary {
  classes: number;
  routes: number;
  controllers: number;
  services: number;
  mappers: number;
  entities: number;
  tables: number;
}

interface BriefDomainEntry {
  id: string;
  http_method: string;
  path: string;
  controller: string;
  method: string;
  file: string;
  line: number;
}

interface BriefDomain {
  feature: string;
  package: string;
  routes: number;
  controllers: string[];
  entries: BriefDomainEntry[];
}

interface BriefTable {
  name: string;
  entity: string;
  mapper?: string | null;
  module: string;
  file: string;
  line: number;
}

interface BriefPoint {
  label: string;
  detail: string;
  file: string;
  line: number;
}

interface BriefReading {
  label: string;
  detail: string;
  target: string;
}

interface Brief {
  summary: BriefSummary;
  domains: BriefDomain[];
  tables: BriefTable[];
  reading: BriefReading[];
  applications: BriefPoint[];
}

interface RuntimeSummary {
  apps: number;
  configurations: number;
  beans: number;
  scheduled: number;
  listeners: number;
  feign: number;
  config_files: number;
  config_keys: number;
}

interface RuntimePoint {
  label: string;
  detail: string;
  file: string;
  line: number;
}

interface RuntimeConfiguration {
  name: string;
  file: string;
  line: number;
  beans: number;
}

interface RuntimeBean {
  name: string;
  owner: string;
  detail: string;
  file: string;
  line: number;
}

interface RuntimeTrigger {
  label: string;
  detail: string;
  file: string;
  line: number;
}

interface RuntimeClient {
  name: string;
  target: string;
  file: string;
  line: number;
}

interface RuntimeConfigFile {
  path: string;
  profile: string;
  groups: string[];
}

interface RuntimeGroup {
  prefix: string;
  keys: string[];
  files: string[];
}

interface RuntimeEvidence {
  label: string;
  file: string;
  line: number;
}

interface RuntimeMiddleware {
  name: string;
  kind: string;
  status: string;
  usages: number;
  detail: string;
  evidence: RuntimeEvidence[];
}

interface RuntimeView {
  summary: RuntimeSummary;
  apps: RuntimePoint[];
  configurations: RuntimeConfiguration[];
  beans: RuntimeBean[];
  scheduled: RuntimeTrigger[];
  listeners: RuntimeTrigger[];
  feign: RuntimeClient[];
  middlewares: RuntimeMiddleware[];
  configs: RuntimeConfigFile[];
  groups: RuntimeGroup[];
}

interface TableColumn {
  name: string;
  java_name: string;
  java_type: string;
  primary_key: boolean;
  version: boolean;
  logic_delete: boolean;
  line: number;
}

interface TableRelation {
  kind: string;
  target_table: string;
  target_entity: string;
  field: string;
  confidence: number;
}

interface TableSchema {
  name: string;
  entity: string;
  entity_fqn: string;
  mapper?: string | null;
  module: string;
  file: string;
  line: number;
  columns: TableColumn[];
  relations: TableRelation[];
}

interface TableCatalog {
  total: number;
  tables: TableSchema[];
}

interface ImpactSummary {
  changed_files: number;
  tests: number;
  tables: number;
  unresolved: number;
}

interface ImpactChangedFile {
  path: string;
  module: string;
  kind: string;
  created_at: string;
  symbols: number;
}

interface ImpactTest {
  class: string;
  method: string;
  file: string;
  line: number;
  reason: string;
}

interface Impact {
  entry: Entry;
  summary: ImpactSummary;
  changed_files: ImpactChangedFile[];
  tests: ImpactTest[];
  tables: string[];
}

interface DshSymbolDelta {
  name: string;
  change: string;
}

interface DshTurnFile {
  path: string;
  added: number;
  deleted: number;
  language: string;
  module: string;
  symbols: DshSymbolDelta[];
}

interface AnnotationFact {
  name: string;
  values?: string[];
  raw?: string;
  from_bytecode?: boolean;
}

interface EntryPolicy {
  auth: "permit_all" | "guarded" | "unknown" | string;
  auth_evidence?: string[];
  permissions?: string[];
  transactional?: boolean;
  transaction_evidence?: string[];
  rollback_for?: string[];
  tenant_ignore?: boolean;
  bytecode_stale?: boolean;
  bytecode_note?: string | null;
  annotations?: AnnotationFact[];
}

interface CoverageLevels {
  symbols: string;
  call_graph: string;
  annotations: string;
  parameter_bindings: string;
  literals: string;
  column_usage: string;
  config: string;
  worktree: string;
  runtime: string;
}

interface Coverage {
  schema_version?: number;
  analysis_version?: string;
  scope?: string;
  indexed_at?: string | null;
  levels: CoverageLevels;
  symbols_files?: number | null;
  symbols_with_symbols?: number | null;
  not_covered?: string[];
  unresolved_meaning?: string;
  notes?: string[];
}

interface DshTurnEntrypoint {
  id: string;
  http_method: string;
  route: string;
  controller: string;
  method?: string;
  feature: string;
  business_goal: string;
  file: string;
  reason: string;
  relation?: "direct" | "indirect" | "module";
  impact_confidence?: "symbol" | "file" | "graph" | "module";
  impact_evidence?: string;
  matched_steps?: number[];
  policy?: EntryPolicy;
}

interface DshTestAssertion {
  line: number;
  expression: string;
}

interface DshTurnTest {
  class: string;
  method: string;
  case: string;
  file: string;
  line: number;
  assertions: DshTestAssertion[];
  result: string;
  result_detail: string;
  command: string;
  reason: string;
}

interface DshTurnCommand {
  command: string;
  verification: boolean;
  ok: boolean | null;
}

interface DshTurnOperation {
  kind: string;
  tool: string;
  path: string;
  summary: string;
  ok: boolean | null;
  created_at: string;
}

interface DshThought {
  id: number;
  step: number;
  kind: string;
  text: string;
  created_at: string;
}

interface DshTurnSummary {
  files: number;
  added: number;
  deleted: number;
  symbols: number;
  entrypoints: number;
  tests: number;
  commands: number;
  operations: number;
  thoughts: number;
  verified: boolean;
}

interface DshTurn {
  session_id: string;
  turn: number;
  source: string;
  status: string;
  started_at: string;
  ended_at: string;
  summary: DshTurnSummary;
  files: DshTurnFile[];
  entrypoints: DshTurnEntrypoint[];
  tests: DshTurnTest[];
  commands: DshTurnCommand[];
  operations: DshTurnOperation[];
  thoughts: DshThought[];
  notes: string[];
}

interface DshTurns {
  turns: DshTurn[];
  last_event_at: string | null;
}

interface ReviewSession {
  id: number;
  session_id: string;
  turn: number;
  agent: string;
  status: string;
  started_at: string;
  ended_at: string | null;
  base_ref: string;
  baseline_complete: boolean;
  error: string;
}

interface ReviewSummary {
  files: number;
  added: number;
  deleted: number;
  agent_files: number;
  preexisting_files: number;
  external_files: number;
  entrypoints: number;
  tests: number;
  symbols: number;
  unresolved_files?: number;
  related_entries?: number;
  other_entries?: number;
  verified: boolean;
  truncated: boolean;
}

interface ReviewFile {
  path: string;
  old_path?: string;
  change_kind: string;
  attribution: string;
  preexisting: boolean;
  added: number;
  deleted: number;
  binary: boolean;
  truncated: boolean;
  module: string;
  language: string;
  symbols: DshSymbolDelta[];
  change_symbols?: ReviewChangeSymbol[];
  unresolved_ranges?: ReviewLineRange[];
}

interface ReviewChangeSymbol {
  name: string;
  kind: string;
  change: string;
  file: string;
  line: number;
  start_line: number;
  end_line: number;
  old_line?: number;
  evidence: string;
}

interface ReviewLineRange {
  old_start: number;
  old_end: number;
  new_start: number;
  new_end: number;
}

interface ReviewFileDetail {
  path: string;
  old_text: string;
  new_text: string;
  patch: string;
  binary: boolean;
  truncated: boolean;
}

interface SourceSnippet {
  path: string;
  line: number;
  total_lines: number;
  excerpt: string;
}

type DiffLayout = "single" | "columns" | "rows" | "grid";

interface DiffInfo {
  title: string;
  lines: Array<{ label: string; value: string }>;
  note?: string;
  source?: { path: string; line: number };
  filePath?: string;
}

interface DiffPane {
  key: string;
  path: string;
  context: string;
  turnKey: string | null;
  detail: ReviewFileDetail | null;
  error: string;
  loading: boolean;
  info?: DiffInfo;
  scrollTop?: number;
}

interface ReviewCodeLine {
  line: number;
  text: string;
}

interface ReviewSignal {
  kind: string;
  label: string;
  detail: string;
}

interface ReviewFlowStep {
  phase: string;
  kind: string;
  title: string;
  detail: string;
  evidence: string;
  risk: boolean;
  code?: ReviewCodeLine[];
  signals?: ReviewSignal[];
  node_id?: string;
  certainty?: "confirmed" | "inferred" | "unresolved";
}

interface ReviewFlowBranch {
  id: string;
  kind: "http" | "agent" | "other";
  title: string;
  summary: string;
  steps: ReviewFlowStep[];
}

interface ReviewFlowHandoff {
  id: string;
  kind: string;
  title: string;
  detail: string;
  from_branch: string;
  to_branch: string;
  from_node: string;
  to_node: string;
  certainty: "confirmed" | "inferred" | "unresolved";
  status?: "unchanged" | "added" | "removed" | "modified";
  code_changed?: boolean;
  evidence_changed?: boolean;
  certainty_changed?: boolean;
  file: string;
  line: number;
  evidence: string;
}

interface ReviewFlow {
  entry_id: string;
  feature: string;
  http_method: string;
  route: string;
  summary: string;
  steps: ReviewFlowStep[];
  before_steps: ReviewFlowStep[];
  branches?: ReviewFlowBranch[];
  handoffs?: ReviewFlowHandoff[];
  before_status?: "new_entry" | "missing_snapshot" | "removed_entry" | "";
  graph?: ReviewGraph;
  before_graph?: ReviewGraph;
  chart?: ReviewGraph;
  before_chart?: ReviewGraph;
  relation?: "direct" | "indirect" | "";
  impact_evidence?: string;
  unresolved: number;
  risk: boolean;
}

interface ReviewGraphNode {
  id: string;
  kind: string;
  title: string;
  detail: string;
  file: string;
  line: number;
  evidence: string;
  confidence: number;
  certainty: "confirmed" | "inferred" | "unresolved";
  status: "unchanged" | "added" | "removed" | "modified" | "unresolved";
  code_changed?: boolean;
  evidence_changed?: boolean;
  certainty_changed?: boolean;
  symbol: string;
  business?: string;
  reason?: string;
  outcome?: string;
  code?: ReviewCodeLine[];
  signals?: ReviewSignal[];
  artifacts: Record<string, string>;
}

interface ReviewGraphEdge {
  id: string;
  from: string;
  to: string;
  kind: string;
  title: string;
  file: string;
  line: number;
  evidence: string;
  confidence: number;
  certainty: "confirmed" | "inferred" | "unresolved";
  status: "unchanged" | "added" | "removed" | "modified";
  code_changed?: boolean;
  evidence_changed?: boolean;
  certainty_changed?: boolean;
}

interface ReviewGraph {
  nodes: ReviewGraphNode[];
  edges: ReviewGraphEdge[];
  truncated: boolean;
  incomplete?: boolean;
  missing?: string[];
}

interface ReviewOtherEntry {
  kind: string;
  title: string;
  file: string;
  line: number;
  evidence: string;
  topic?: string;
  relation?: string;
}

interface ReviewRisk {
  level: string;
  title: string;
  detail: string;
}

interface ReviewCommit {
  hash: string;
  short: string;
  subject: string;
  author: string;
  email: string;
  time: string;
  parents: string[];
  additions: number;
  deletions: number;
}

interface ReviewReport {
  session: ReviewSession | null;
  commit?: ReviewCommit | null;
  summary: ReviewSummary;
  files: ReviewFile[];
  entrypoints: DshTurnEntrypoint[];
  related_entrypoints?: DshTurnEntrypoint[];
  other_entries?: ReviewOtherEntry[];
  flows: ReviewFlow[];
  risks: ReviewRisk[];
  tests: DshTurnTest[];
  notes: string[];
  verified: boolean;
  impact_coverage?: string;
  impact_coverage_reasons?: string[];
}

interface DossierComplexity {
  class: string;
  status: string;
  confidence: string;
  basis?: string[];
}

interface DossierEvidence {
  kind: string;
  path: string;
  line: number;
  detail: string;
}

interface DossierMethodPerformance {
  name: string;
  file: string;
  change: string;
  start_line: number;
  end_line: number;
  time: DossierComplexity;
  space: DossierComplexity;
  evidence: DossierEvidence[];
  metrics: {
    lines: number;
    loops: number;
    max_loop_depth: number;
    branches: number;
    allocation_sites: number;
    allocations_in_loop: number;
    collection_writes: number;
    io_calls: number;
    db_calls: number;
    locks: number;
    recursive_calls: number;
    cfg_nodes: number;
    cfg_edges: number;
    cfg_decisions: number;
    cfg_loops: number;
    cfg_cyclomatic: number;
  };
}

interface DossierPerformanceProfile {
  scope: string;
  methods: DossierMethodPerformance[];
  aggregate: {
    time_complexity: string;
    space_complexity: string;
    confidence: string;
    changed_methods: number;
    lines: number;
    loops: number;
    max_loop_depth: number;
    allocations: number;
    allocations_in_loop: number;
    collection_writes: number;
    io_calls: number;
    db_calls: number;
    locks: number;
    recursive_calls: number;
    cfg_nodes: number;
    cfg_edges: number;
    cfg_decisions: number;
    cfg_loops: number;
    cfg_cyclomatic: number;
  };
}

interface DossierAnswer {
  id: string;
  status: string;
  text: string;
  items: string[];
  evidence: DossierEvidence[];
}

interface ChangeDossier {
  schema_version: number;
  repository: { id: number; name: string };
  change: { source: string; sha: string; short: string; subject: string };
  answers: DossierAnswer[];
  performance: DossierPerformanceProfile;
}

interface DossierSummary {
  sha: string;
  short: string;
  subject: string;
  cached: boolean;
  time_complexity: string;
  space_complexity: string;
  confidence: string;
  changed_methods: number;
  high_risks: number;
  medium_risks: number;
  tests: number;
  coverage: string;
}

interface JvmModelStats {
  classes: number;
  methods: number;
  fields: number;
  calls: number;
  allocations: number;
  annotations: number;
  bytecode_annotations: number;
}

interface JvmCacheStats {
  entries: number;
  max_entries: number;
  bytes: number;
  max_bytes: number;
  hits: number;
  misses: number;
  scans: number;
  evictions: number;
  model: JvmModelStats;
}

interface AnalyzerMetrics {
  repo_id: number;
  scan: {
    id: number;
    kind: string;
    files: number;
    lines: number;
    changed_files: number;
    duration_ms: number;
    scanned_at: string;
  } | null;
  files: number;
  lines: number;
  symbols: number;
  java_files: number;
  engine: { projects: number; hits: number; misses: number };
  jvm: JvmCacheStats;
}

interface DshRepoStatus {
  id: number;
  name: string;
  path: string;
  events: number;
  last_event_at: string | null;
}

interface DshStatus {
  events: number;
  last_event_at: string | null;
  repositories: DshRepoStatus[];
}

interface AgentSetupItem {
  id: "dsh" | "claude" | "codex";
  name: string;
  description: string;
  detected: boolean;
  configured: boolean;
  version: string;
  path: string;
  config_path: string;
  hint: string;
}

interface AgentSetupProbe {
  endpoint: string;
  agents: AgentSetupItem[];
  connected: number;
}

interface AgentSetupResult {
  ok: boolean;
  message: string;
  needs_restart: boolean;
  probe: AgentSetupProbe;
}

type ReviewSource = "live" | "commit" | "turn";

interface AppState {
  repos: Repo[];
  activeRepoId: number | null;
  overview: any;
  gitMap: GitMap | null;
  gitBranchFilter: string[] | null;
  branchFilterKey: string;
  commitDetail: string | null;
  commitSummaries: Record<string, DossierSummary>;
  commitSummariesRepo: number | null;
  brief: Brief | null;
  catalog: FeatureCatalog | null;
  catalogDetail: FeatureDetail | null;
  activeFeature: string | null;
  catalogLoading: boolean;
  catalogPromise: Promise<void> | null;
  moduleArtifacts: Record<string, ModuleArtifacts>;
  artifactLoading: Set<string>;
  runtime: RuntimeView | null;
  tables: TableCatalog | null;
  tableDetail: string | null;
  impact: Impact | null;
  impactLoading: boolean;
  dshTurns: DshTurn[];
  dshLastAt: string | null;
  review: ReviewReport | null;
  coverage: Coverage | null;
  reviewSource: ReviewSource;
  reviewCommitSha: string | null;
  reviewCommitLoading: boolean;
  reviewCommitError: string;
  reviewCommitSeq: number;
  reviewDossier: ChangeDossier | null;
  reviewDossierLoading: boolean;
  reviewDossierError: string;
  reviewDossierKey: string;
  analyzerMetrics: AnalyzerMetrics | null;
  analyzerMetricsLoading: boolean;
  analyzerMetricsError: string;
  reviewTurnSessionId: string | null;
  reviewTurnNumber: number | null;
  reviewTurnLoading: boolean;
  reviewTurnError: string;
  reviewTurnSeq: number;
  reviewAutoFallback: boolean;
  reviewDetail: ReviewFileDetail | null;
  reviewPanes: DiffPane[];
  reviewActivePane: string | null;
  reviewLayout: DiffLayout;
  reviewRelatedEntries: string[];
  reviewDockWidth: number | null;
  reviewActivePath: string | null;
  reviewTargetLine: number | null;
  reviewOpenEntry: string | null;
  reviewGraphMode: "changes" | "full";
  reviewGraphFlowId: string | null;
  reviewGraphNodeId: string | null;
  reviewChartZoom: number;
  reviewFlowExpanded: boolean;
  reviewFlowHeight: number;
  dshStatus: DshStatus | null;
  modules: ModuleSummary[];
  entries: Entry[];
  activeEntryId: string | null;
  chain: Chain | null;
  chainLoading: boolean;
  chainView: "business" | "module" | "data";
  chainSelectedNodeId: string | null;
  chainZoom: number;
  chainPanX: number;
  chainPanY: number;
  chainDownstreamDepth: number;
  chainUpstreamAll: boolean;
  chainShowUnresolved: boolean;
  chainRailCollapsed: boolean;
  activeModuleId: number | null;
  detail: any;
  detailTab: string;
  symbolPage: number;
  changes: any[];
  ws: WebSocket | null;
  liveConnected: boolean;
  lastLiveAt: number | null;
  reviewSeq: number;
  reviewImpactPending: boolean;
  refreshTimer: number | null;
  scanning: boolean;
  discovery: Discovery | null;
  discoveryLoading: boolean;
  discoveryStarted: boolean;
  toastTimer: number | null;
  jvm: JvmOverview | null;
  jvmDetail: JvmClassDetail | null;
  jvmClass: string | null;
  jvmSearchTimer: number | null;
  jvmView: "classes" | "execution";
  jvmMode: "tree" | "list";
  jvmTree: JvmTree | null;
  jvmExpanded: Set<string>;
  jvmTrace: JvmTrace | null;
  jvmTraceStep: number;
  jvmTraceEntry: string | null;
  jvmTraceLoading: boolean;
}

const $ = (selector: string): any => document.querySelector(selector);
const $$ = (selector: string): any[] => Array.from(document.querySelectorAll(selector));

const state: AppState = {
  repos: [],
  activeRepoId: null,
  overview: null,
  gitMap: null,
  gitBranchFilter: null,
  branchFilterKey: "",
  commitDetail: null,
  commitSummaries: {},
  commitSummariesRepo: null,
  brief: null,
  catalog: null,
  catalogDetail: null,
  activeFeature: null,
  catalogLoading: false,
  catalogPromise: null,
  moduleArtifacts: {},
  artifactLoading: new Set(),
  runtime: null,
  tables: null,
  tableDetail: null,
  impact: null,
  impactLoading: false,
  dshTurns: [],
  dshLastAt: null,
  review: null,
  coverage: null,
  reviewSource: "live",
  reviewCommitSha: null,
  reviewCommitLoading: false,
  reviewCommitError: "",
  reviewCommitSeq: 0,
  reviewDossier: null,
  reviewDossierLoading: false,
  reviewDossierError: "",
  reviewDossierKey: "",
  analyzerMetrics: null,
  analyzerMetricsLoading: false,
  analyzerMetricsError: "",
  reviewTurnSessionId: null,
  reviewTurnNumber: null,
  reviewTurnLoading: false,
  reviewTurnError: "",
  reviewTurnSeq: 0,
  reviewAutoFallback: false,
  reviewDetail: null,
  reviewPanes: [],
  reviewActivePane: null,
  reviewLayout: "single",
  reviewRelatedEntries: [],
  reviewDockWidth: null,
  reviewActivePath: null,
  reviewTargetLine: null,
  reviewOpenEntry: null,
  reviewGraphMode: "changes",
  reviewGraphFlowId: null,
  reviewGraphNodeId: null,
  reviewChartZoom: 1,
  reviewFlowExpanded: false,
  reviewFlowHeight: 72,
  dshStatus: null,
  modules: [],
  entries: [],
  activeEntryId: null,
  chain: null,
  chainLoading: false,
  chainView: "business",
  chainSelectedNodeId: null,
  chainZoom: 1,
  chainPanX: 0,
  chainPanY: 0,
  chainDownstreamDepth: 3,
  chainUpstreamAll: false,
  chainShowUnresolved: false,
  chainRailCollapsed: true,
  activeModuleId: null,
  detail: null,
  detailTab: "files",
  symbolPage: 1,
  changes: [],
  ws: null,
  liveConnected: false,
  lastLiveAt: null,
  reviewSeq: 0,
  reviewImpactPending: false,
  refreshTimer: null,
  scanning: false,
  discovery: null,
  discoveryLoading: false,
  discoveryStarted: false,
  toastTimer: null,
  jvm: null,
  jvmDetail: null,
  jvmClass: null,
  jvmSearchTimer: null,
  jvmView: "classes",
  jvmMode: "tree",
  jvmTree: null,
  jvmExpanded: new Set<string>(),
  jvmTrace: null,
  jvmTraceStep: 1,
  jvmTraceEntry: null,
  jvmTraceLoading: false,
};

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string | number | null,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

function fmtClock(ms: number | null): string {
  if (!ms) return "";
  return new Date(ms).toLocaleTimeString("zh-CN", { hour12: false });
}

function fmt(value: number | string | null | undefined): string {
  return Number(value || 0).toLocaleString("zh-CN");
}

function fmtTime(value?: string | null): string {
  if (!value) return "—";
  const normalized = value.includes("T") ? value : value.replace(" ", "T") + "Z";
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function fmtDuration(ms?: number | null): string {
  const value = Number(ms || 0);
  if (value < 1000) return `${value} ms`;
  return `${(value / 1000).toFixed(value < 10000 ? 1 : 0)} s`;
}

async function api<T = any>(path: string, options: RequestInit = {}): Promise<T> {
  const response = await fetch(path, {
    headers: { "content-type": "application/json" },
    cache: "no-store",
    ...options,
  });
  const data = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new Error(data.error || `请求失败（${response.status}）`);
  }
  return data as T;
}

function toast(message: string, isError = false) {
  const node = $("#toast");
  node.textContent = message;
  node.classList.toggle("error", Boolean(isError));
  node.classList.add("show");
  clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => node.classList.remove("show"), 3200);
}

function setLive(online: boolean, _text: string) {
  state.liveConnected = Boolean(online);
}

function badge(text: string | number, tone = ""): HTMLElement {
  return el("span", `badge ${tone}`.trim(), text);
}

function setScanStatus(text: string) {
  const node = $("#scan-status");
  if (node) node.textContent = text;
}

function setScanning(value: boolean) {
  state.scanning = Boolean(value);
  const button = $("#rescan-btn");
  if (button) button.disabled = state.scanning;
}

/* ---------- repositories ---------- */

async function loadRepos() {
  const box = $("#repo-list");
  try {
    const repos = await api("/api/repositories");
    state.repos = repos;
    $("#repo-count").textContent = repos.length ? `${repos.length} 个仓库` : "";
    box.replaceChildren();
    if (!repos.length) {
      box.append(el("div", "empty", "还没有登记仓库。下方会自动发现本机工程目录。"));
    } else {
      for (const repo of repos) box.append(repoCard(repo));
    }
  } catch (error: any) {
    box.replaceChildren(el("div", "error-box", `无法连接本地服务：${error.message}`));
  } finally {
    if (!state.discoveryStarted) void discoverRepos();
  }
}

async function discoverRepos(force = false) {
  if (state.discoveryLoading) return;
  if (state.discovery && !force) {
    renderDiscovery();
    return;
  }
  state.discoveryLoading = true;
  state.discoveryStarted = true;
  const summary = $("#discover-summary");
  const heroBadge = $("#discover-hero-badge");
  const refresh = $("#discover-refresh");
  if (summary) summary.textContent = "正在扫描常见开发目录…";
  if (heroBadge) heroBadge.textContent = "扫描中";
  if (refresh) refresh.disabled = true;
  if (!state.discovery) {
    $("#discover-list").replaceChildren(el("div", "loading", "正在扫描当前目录、常见开发目录和已登记仓库的父目录…"));
  }
  try {
    const data = await api<Discovery>("/api/repositories/discover");
    state.discovery = data;
    renderDiscovery();
  } catch (error: any) {
    if (summary) summary.textContent = `扫描失败：${error.message}`;
    $("#discover-list").replaceChildren(el("div", "error-box", `自动发现失败：${error.message}`));
    if (heroBadge) heroBadge.textContent = "扫描失败";
  } finally {
    state.discoveryLoading = false;
    if (refresh) refresh.disabled = false;
  }
}

function renderDiscovery() {
  const data = state.discovery;
  if (!data) return;
  const summary = $("#discover-summary");
  const heroBadge = $("#discover-hero-badge");
  const box = $("#discover-list");
  if (summary) {
    const suffix = data.truncated ? " · 已达扫描上限" : "";
    summary.textContent = `发现 ${data.candidates.length} 个工程 · 扫描 ${data.scanned_dirs} 个目录 · ${data.duration_ms}ms${suffix}`;
  }
  if (heroBadge) heroBadge.textContent = data.candidates.length ? `${data.candidates.length} 个候选` : "未发现仓库";
  box.replaceChildren();
  if (!data.candidates.length) {
    const empty = el("div", "empty");
    empty.append(
      el("b", "", "没有发现工程目录"),
      el("p", "", "把仓库放到常见开发目录，或通过 CODEINFO_DISCOVER_ROOTS 指定扫描根目录后点“重新扫描”。"),
    );
    box.append(empty, discoveryRoots(data.roots));
    return;
  }
  const list = el("div", "discover-items");
  for (const candidate of data.candidates) list.append(discoveryCard(candidate));
  box.append(list, discoveryRoots(data.roots));
}

function discoveryRoots(roots: string[]): HTMLElement {
  const line = el("div", "discover-roots");
  line.append(el("span", "", "扫描范围："));
  line.append(document.createTextNode(roots.length ? roots.join("  ·  ") : "未找到可访问的目录"));
  return line;
}

function discoveryKindTone(kind: string): string {
  if (kind === "Java" || kind === "Kotlin") return "blue";
  if (kind === "Node" || kind === "Go") return "green";
  if (kind === "Python" || kind === "PHP" || kind === "Ruby") return "amber";
  if (kind === "Rust" || kind === ".NET") return "red";
  return "";
}

function discoveryCard(candidate: DiscoveredRepo): HTMLElement {
  const card = el("article", "discover-item");
  const head = el("div", "discover-item-head");
  const identity = el("div", "discover-item-identity");
  identity.append(
    el("div", "discover-item-name", candidate.name),
    el("div", "discover-item-path", candidate.path),
  );
  const badges = el("div", "badges");
  badges.append(badge(candidate.kind, discoveryKindTone(candidate.kind)));
  if (candidate.git) badges.append(badge("Git", "blue"));
  if (candidate.already_registered) badges.append(badge("已登记", "green"));
  head.append(identity, badges);

  const tags = el("div", "discover-tags");
  for (const marker of candidate.markers.filter((marker) => marker !== ".git")) {
    tags.append(el("span", "discover-tag", marker));
  }

  const actions = el("div", "discover-actions");
  const button = el("button", "btn btn-primary", candidate.already_registered ? "打开" : "添加并打开");
  button.onclick = async () => {
    button.disabled = true;
    button.textContent = candidate.already_registered ? "打开中…" : "登记中…";
    try {
      const existing = state.repos.find((repo) => repo.path.replace(/\/$/, "") === candidate.path.replace(/\/$/, ""));
      if (existing) {
        await openRepo(existing.id);
        return;
      }
      const repo = await api<Repo>("/api/repositories", {
        method: "POST",
        body: JSON.stringify({ path: candidate.path }),
      });
      candidate.already_registered = true;
      toast("仓库已登记，正在建立索引");
      await loadRepos();
      renderDiscovery();
      await openRepo(repo.id);
    } catch (error: any) {
      toast(error.message, true);
      button.disabled = false;
      button.textContent = candidate.already_registered ? "打开" : "添加并打开";
    }
  };
  actions.append(button);
  card.append(head, tags, actions);
  return card;
}

function repoCard(repo: Repo): HTMLElement {
  const card = el("div", "repo-card");
  const head = el("div", "repo-card-head");
  const identity = el("div", "");
  identity.append(
    el("div", "repo-card-name", repo.name),
    el("div", "repo-card-path", repo.path)
  );

  const badges = el("div", "badges");
  if (repo.git) badges.append(badge("Git", "blue"));
  if (repo.watching) badges.append(badge("监听中", "green"));
  if (repo.scanning) badges.append(badge("索引中", "amber"));
  if (!repo.git) badges.append(badge("普通目录"));
  head.append(identity, badges);

  const stats = el("div", "repo-card-stats");
  const stat = (label, value) => {
    const item = el("span", "");
    item.append(el("b", "", fmt(value)), document.createTextNode(` ${label}`));
    return item;
  };
  stats.append(stat("文件", repo.files), stat("符号", repo.symbols), stat("代码模块", repo.modules));

  const meta = el("div", "repo-card-path",
    repo.last_indexed_at ? `索引于 ${fmtTime(repo.last_indexed_at)}` : "尚未完成索引");

  const actions = el("div", "repo-card-actions");
  const open = el("button", "btn btn-primary", "打开");
  open.onclick = () => openRepo(repo.id);
  const scan = el("button", "btn", repo.scanning ? "索引中…" : "重扫");
  scan.disabled = Boolean(repo.scanning);
  scan.onclick = async () => {
    scan.disabled = true;
    try {
      await api(`/api/repositories/${repo.id}/scan`, { method: "POST" });
      toast("已启动扫描");
      setTimeout(loadRepos, 700);
    } catch (error) {
      toast(error.message, true);
      scan.disabled = false;
    }
  };
  actions.append(open, scan);

  card.append(head, stats, meta, actions);
  return card;
}

async function openRepo(id: number) {
  state.activeRepoId = id;
  state.activeModuleId = null;
  state.entries = [];
  state.activeEntryId = null;
  state.chain = null;
  state.chainView = "business";
  state.chainSelectedNodeId = null;
  state.chainZoom = 1;
  state.chainPanX = 0;
  state.chainPanY = 0;
  state.chainDownstreamDepth = 3;
  state.chainUpstreamAll = false;
  state.chainShowUnresolved = false;
  state.chainRailCollapsed = true;
  syncFlowRail();
  state.review = null;
  state.coverage = null;
  state.reviewSource = "live";
  setReviewTabs("live");
  state.reviewCommitSha = null;
  state.reviewCommitLoading = false;
  state.reviewCommitError = "";
  state.reviewCommitSeq = 0;
  state.reviewDossier = null;
  state.reviewDossierLoading = false;
  state.reviewDossierError = "";
  state.reviewDossierKey = "";
  state.commitSummaries = {};
  state.commitSummariesRepo = null;
  state.analyzerMetrics = null;
  state.analyzerMetricsLoading = false;
  state.analyzerMetricsError = "";
  state.reviewTurnSessionId = null;
  state.reviewTurnNumber = null;
  state.reviewTurnLoading = false;
  state.reviewTurnError = "";
  state.reviewTurnSeq = 0;
  state.reviewAutoFallback = false;
  const turnTab = document.getElementById("review-source-turn");
  if (turnTab) turnTab.hidden = true;
  state.reviewImpactPending = false;
  state.reviewDetail = null;
  state.reviewPanes = [];
  state.reviewActivePane = null;
  state.reviewActivePath = null;
  state.reviewOpenEntry = null;
  state.reviewRelatedEntries = [];
  document.querySelectorAll<HTMLElement>("[data-review-source]").forEach((button) => {
    const active = button.dataset.reviewSource === "live";
    button.classList.toggle("active", active);
    button.setAttribute("aria-selected", String(active));
  });
  const commitPicker = $("#review-commit-picker");
  if (commitPicker) commitPicker.hidden = true;
  state.gitMap = null;
  state.gitBranchFilter = null;
  state.branchFilterKey = "";
  state.commitDetail = null;
  state.reviewOpenEntry = null;
  state.detail = null;
  state.detailTab = "files";
  state.brief = null;
  state.catalog = null;
  state.catalogDetail = null;
  state.activeFeature = null;
  state.catalogLoading = false;
  state.catalogPromise = null;
  state.moduleArtifacts = {};
  state.artifactLoading = new Set();
  state.runtime = null;
  state.tables = null;
  state.tableDetail = null;
  state.impact = null;
  state.impactLoading = false;
  state.dshTurns = [];
  state.dshLastAt = null;
  state.lastLiveAt = null;
  state.reviewImpactPending = false;
  state.jvm = null;
  state.jvmDetail = null;
  state.jvmClass = null;
  state.jvmMode = "tree";
  state.jvmTree = null;
  state.jvmExpanded = new Set<string>();
  state.jvmView = "classes";
  state.jvmTrace = null;
  state.jvmTraceStep = 1;
  state.jvmTraceEntry = null;
  state.jvmTraceLoading = false;
  localStorage.setItem("codeinfo.activeRepo", String(id));
  const openingView = location.hash.replace("#", "");

  const repo = state.repos.find((item) => item.id === id);
  $("#crumb").textContent = repo ? repo.name : "工程总览";
  $("#results").hidden = false;
  connectWS();
  $("#repo-name").textContent = repo ? repo.name : "加载中…";
  $("#repo-path").textContent = repo ? repo.path : "";
  $("#repo-badges").replaceChildren();
  $("#scan-status").textContent = "正在加载索引…";
  $("#module-detail").hidden = true;
  $("#module-grid").replaceChildren(el("div", "loading", "正在加载代码模块…"));
  $("#entry-list").replaceChildren(el("div", "loading", "正在解析 Java/Spring 入口…"));
  $("#chain-view").replaceChildren(el("div", "loading", "正在准备功能链路工作台…"));
  $("#jvm-search").value = "";
  $("#jvm-count").textContent = "";
  $("#jvm-summary").replaceChildren();
  $("#jvm-class-list").replaceChildren(el("div", "loading", "正在加载 JVM class…"));
  $("#jvm-class-detail").replaceChildren(el("div", "empty", "选择左侧 class，查看它的层级、字段和方法。"));
  $("#jvm-more").hidden = true;
  $("#brief-count").textContent = "";
  $("#brief-summary").replaceChildren();
  $("#brief-domains").replaceChildren(el("div", "loading", "正在归纳业务域…"));
  $("#brief-tables").replaceChildren(el("div", "loading", "正在扫描实体和表名…"));
  $("#brief-reading").replaceChildren();
  $("#catalog-count").textContent = "";
  $("#catalog-search").value = "";
  $("#catalog-list").replaceChildren(el("div", "loading", "正在归纳功能模块…"));
  $("#catalog-detail").replaceChildren(el("div", "catalog-empty", "选择左侧功能模块，查看接口契约。"));
  $("#runtime-count").textContent = "";
  $("#runtime-summary").replaceChildren();
  $("#runtime-middleware").replaceChildren();
  $("#runtime-apps").replaceChildren(el("div", "loading", "正在识别启动类…"));
  $("#runtime-assembly").replaceChildren();
  $("#runtime-files").replaceChildren();
  $("#runtime-groups").replaceChildren();
  $("#dsh-status").textContent = "等待 Hook";
  $("#dsh-status").className = "badge";
  $("#dsh-events").replaceChildren(el("div", "empty", "等待 DSH Hook：工具调用和每轮文件变化会出现在这里。事件按 DSH 会话 cwd 归属已登记仓库；未登记时不会显示。"));
  $("#jvm-tree-count").textContent = "";
  $("#jvm-view-tree").classList.add("active");
  $("#jvm-view-list").classList.remove("active");
  $("#jvm-trace-status").textContent = "";
  $("#jvm-trace-view").replaceChildren(el("div", "empty", "选择入口后开始推演。"));
  $("#jvm-trace-entry").replaceChildren(new Option("加载入口中…", ""));
  $("#jvm-tab-classes").classList.add("active");
  $("#jvm-tab-execution").classList.remove("active");
  $("#jvm-classes-view").hidden = false;
  $("#jvm-execution-view").hidden = true;

  // 从仓库列表点“打开”时不要停留在列表页；只有明确深链到其他工作区时才保留。
  const validView = Boolean(openingView && VIEW_PARENT[openingView]);
  const defaultView = validView ? openingView : "project-map";
  // 先切到工作区并显示骨架，入口/拓扑在后台继续加载。
  showView(defaultView);
  try {
    const requestedParams = new URLSearchParams(location.search);
    const requestedEntry = requestedParams.get("entry");
    await refreshOverview(
      defaultView === "chains" && !requestedEntry && !requestedParams.get("feature"),
    );
    if (defaultView === "chains" && !requestedEntry && !state.activeEntryId && state.entries.length) {
      await selectEntry(state.entries[0].id);
    }
    if (defaultView === "chains" && !state.entries.length) {
      renderChainEmpty("当前仓库没有发现 Java/Spring HTTP 入口。");
    }
    showView(defaultView);
    if (defaultView === "chains") requestAnimationFrame(() => $("#flow-canvas")?.focus({ preventScroll: true }));
  } catch (error) {
    setScanStatus(`加载失败：${error.message}`);
    toast(error.message, true);
  }
  $("#results").scrollIntoView({ behavior: "smooth", block: "start" });
  connectWS();
}

async function refreshOverview(preferChain = false) {
  const id = state.activeRepoId;
  if (!id) return;
  const data = await api(`/api/repositories/${id}/overview`);
  if (state.activeRepoId !== id) return;
  state.overview = data;
  state.modules = data.modules || [];
  renderRepoHead(data);
  renderMetrics(data);
  renderLanguages(data.languages || {});
  renderConfigs(data.configs || [], data.dirs || []);
  renderModules();
  renderGit(data);
  renderMapHeader(data);

  // 入口解析需要首次构建 Java AST，可能十几秒；先让概览和指标可见，
  // 其余面板并行加载，不再让整个页面等入口列表。
  const gitMap = loadGitMap();
  const entries = loadEntries();
  const changes = loadChanges();
  const dsh = loadDshFeed();
  const review = loadReview();
  const coverage = loadCapabilities();
  const jvm = state.jvm ? Promise.resolve() : loadJvm();
  const brief = loadBrief();
  const catalog = loadCatalog();
  const runtime = loadRuntime();
  const tables = loadTables();
  await Promise.all([gitMap, changes, dsh, review, coverage, jvm, brief, catalog, runtime, tables]);
  if (preferChain) {
    await entries;
    if (!state.activeEntryId && state.entries.length) {
      await selectEntry(state.entries[0].id);
    }
  }
  if (state.activeModuleId && !$("#module-detail").hidden) {
    await openModule(state.activeModuleId, true);
  }
}

function renderRepoHead(data: any) {
  $("#repo-name").textContent = data.repo.name;
  $("#repo-path").textContent = data.repo.path;
  const badges = $("#repo-badges");
  badges.replaceChildren();
  badges.append(badge(data.git ? "Git 仓库" : "普通目录", data.git ? "blue" : ""));
  badges.append(badge(data.watching ? "文件监听中" : "未监听", data.watching ? "green" : ""));
  if (data.scanning) badges.append(badge("索引中", "amber"));
  if (data.indexed_at) badges.append(badge(`索引 ${fmtTime(data.indexed_at)}`));

  setScanning(Boolean(data.scanning));
  if (data.scanning) {
    setScanStatus(Number(data.files || 0) === 0 ? "正在建立首次索引，完成后自动显示内容…" : "正在增量更新索引…");
  } else if (data.last_scan) {
    const kind = data.last_scan.kind === "incremental" ? "增量" : "全量";
    setScanStatus(
      `上次${kind}扫描：${fmt(data.last_scan.files)} 文件 · ${fmt(data.last_scan.lines)} 行` +
      ` · ${fmtDuration(data.last_scan.duration_ms)} · ${fmtTime(data.last_scan.scanned_at)}`
    );
  } else {
    setScanStatus("尚未完成首次扫描；登记后会自动开始。");
  }
  // 概览数据回来得比 Review 空状态晚时，补一次渲染，让“文件监听已连接”及时出现。
  if (state.review && !state.review.session) renderReview();
}

function renderMetrics(data: any) {
  const box = $("#metrics");
  box.replaceChildren();
  const symbolTotal = Number(data.symbols || 0);
  const entries = [
    ["文件数", data.files, `${Object.keys(data.languages || {}).length} 种语言`],
    ["代码行", data.lines, data.git ? "Git 仓库" : "普通目录"],
    ["代码模块", (data.modules || []).length, "按文件路径聚合，不是业务功能"],
    ["业务功能", state.catalog && Array.isArray(state.catalog.modules) ? state.catalog.modules.filter((module) => module.category === "business").length : "—", "核心业务入口分组"],
    ["符号定义", symbolTotal, "类 / 接口 / 函数"],
  ];
  for (const [label, value, sub] of entries) {
    const card = el("div", "metric");
    card.append(
      el("div", "metric-label", label),
      el("div", "metric-value", fmt(value)),
      el("div", "metric-sub", sub)
    );
    box.append(card);
  }
}

function renderLanguages(languages: Record<string, number>) {
  const box = $("#languages");
  box.replaceChildren();
  const entries = Object.entries(languages).sort((left, right) => right[1] - left[1]);
  const count = $("#language-count");
  if (count) count.textContent = entries.length ? `${entries.length} 种` : "";
  if (!entries.length) {
    box.append(el("div", "muted", "没有可识别的文本文件"));
    return;
  }
  const max = Math.max(1, ...entries.map((entry) => entry[1]));
  const bars = el("div", "bars");
  for (const [name, count] of entries) {
    const wrap = el("div", "");
    const label = el("div", "bar-label");
    label.append(el("span", "", name), el("span", "muted", `${fmt(count)} 个文件`));
    const track = el("div", "bar-track");
    const bar = el("div", "bar");
    bar.style.width = `${(count / max) * 100}%`;
    track.append(bar);
    wrap.append(label, track);
    bars.append(wrap);
  }
  box.append(bars);
}

function renderConfigs(configs: string[], dirs: string[]) {
  const configCount = $("#config-count");
  if (configCount) configCount.textContent = configs.length ? `${configs.length} 项` : "";
  const dirCount = $("#dir-count");
  if (dirCount) dirCount.textContent = dirs.length ? `${dirs.length} 个` : "";
  const configBox = $("#configs");
  configBox.replaceChildren();
  if (!configs.length) {
    configBox.append(el("div", "muted", "未发现常见构建配置"));
  } else {
    const chips = el("div", "chips");
    for (const config of configs) chips.append(el("span", "chip", config));
    configBox.append(chips);
  }

  const dirBox = $("#dirs");
  dirBox.replaceChildren();
  if (!dirs.length) {
    dirBox.append(el("div", "muted", "未发现子目录"));
    return;
  }
  const list = el("ul", "dir-list");
  for (const dir of dirs) list.append(el("li", "", dir));
  dirBox.append(list);
}

/* ---------- chains ---------- */

const CHAIN_KIND = {
  entry: "入口",
  method: "方法",
  mapper: "Mapper",
  repository: "Repository",
  mq: "消息生产",
  consumer: "消费者",
  consumer_gap: "消费者未解析",
  table: "数据表",
  cache: "缓存",
  external: "外部",
  unresolved: "未解析",
};

const CHAIN_EDGE = {
  ENTRY: "进入",
  CALL: "调用",
  CALL_IMPL: "接口实现",
  READS: "读取",
  WRITES: "写入",
  CACHES: "缓存",
  PUBLISHES: "发布消息",
  CONSUMES: "消费",
  EXTERNAL: "外部",
  UNRESOLVED: "未解析",
};

type FlowViewMode = "business" | "module" | "data";
type EdgeCertainty = "confirmed" | "inferred" | "unconfirmed";
const FLOW_DATA_KINDS = new Set(["table", "cache", "external"]);
const FLOW_DATA_VIEW_KINDS = FLOW_DATA_KINDS;
const FLOW_CERTAINTY_LABEL: Record<EdgeCertainty, string> = {
  confirmed: "已确认",
  inferred: "规则推断",
  unconfirmed: "待确认",
};

interface FlowEdge extends ChainEdge {
  key: string;
  certainty: EdgeCertainty;
}

interface FlowNodeMeta {
  symbol: string;
  typeLabel: string;
  basis: string;
  moduleKey: string;
  moduleLabel: string;
}

interface FlowBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

interface FlowColumn {
  x: number;
  label: string;
  width: number;
}

interface FlowGraph {
  chain: Chain;
  nodes: Map<string, ChainNode>;
  edges: FlowEdge[];
  incoming: Map<string, FlowEdge[]>;
  outgoing: Map<string, FlowEdge[]>;
  depths: Map<string, number>;
  meta: Map<string, FlowNodeMeta>;
  visible: Set<string>;
}

interface FlowLayout {
  width: number;
  height: number;
  boxes: Map<string, FlowBox>;
  columns: FlowColumn[];
}

let flowGraph: FlowGraph | null = null;
let flowLayout: FlowLayout | null = null;
let flowVisibleOrder: string[] = [];
let flowDrag: { x: number; y: number; panX: number; panY: number; pointerId: number } | null = null;

function flowShort(value: string, max = 44): string {
  const text = (value || "").replace(/\s+/g, " ").trim();
  return text.length > max ? `${text.slice(0, Math.max(1, max - 1))}…` : text;
}

function flowHttpBadge(method: string): HTMLElement {
  return el("span", `http-method method-${(method || "get").toLowerCase()}`, method || "HTTP");
}

function flowSourceLink(file: string, line: number, label?: string): HTMLButtonElement {
  const button = el("button", "flow-src-link", label || `${file.split("/").pop()}:${line}`);
  button.type = "button";
  button.title = `${file}:${line}`;
  button.onclick = (event) => {
    event.stopPropagation();
    openSource(file, line);
  };
  return button;
}

function flowNodeMeta(node: ChainNode, chain: Chain): FlowNodeMeta {
  const classFromDetail = node.detail.includes(".")
    ? node.detail.split(".").filter(Boolean).pop() || ""
    : "";
  const classFromLabel = node.label.includes(".")
    ? node.label.split(".")[0]
    : "";
  const className = classFromDetail || classFromLabel || "调用组件";
  let symbol = node.label;
  let typeLabel = CHAIN_KIND[node.kind] || node.kind;
  let moduleKey = `class:${className}`;
  let moduleLabel = className;
  let basis = "静态解析出的调用关系；证据行见下方关系。";

  if (node.kind === "entry") {
    symbol = `${chain.entry.controller_fqn}#${chain.entry.method}`;
    typeLabel = "HTTP 入口";
    moduleKey = "entry";
    moduleLabel = "入口";
    basis = "HTTP 路由 + Controller 方法签名（静态解析）。";
  } else if (node.kind === "method") {
    const method = node.label.includes(".")
      ? node.label.slice(node.label.indexOf(".") + 1)
      : node.label;
    symbol = node.detail.includes(".") ? `${node.detail}#${method}` : node.label;
    basis = "调用表达式 + 类型解析；每条关系保留源码证据行。";
  } else if (node.kind === "mapper" || node.kind === "repository") {
    const method = node.label.includes(".")
      ? node.label.slice(node.label.indexOf(".") + 1)
      : node.label;
    symbol = node.detail.includes(".") ? `${node.detail}#${method}` : node.label;
    basis = "注入字段类型 + Mapper/Repository 方法名（静态解析）。";
  } else if (node.kind === "mq") {
    symbol = node.detail || node.label;
    typeLabel = "消息生产";
    moduleKey = "mq";
    moduleLabel = "消息队列";
    basis = "MQ 生产者调用 + topic 常量解析；topic 解析不到时明确标为未解析。";
  } else if (node.kind === "consumer") {
    symbol = node.detail || node.label;
    typeLabel = "消费者";
    moduleKey = "consumer";
    moduleLabel = "消费者";
    basis = "MQ 监听注解中的 topic/consumerGroup 常量解析，与生产端 topic 静态匹配。";
  } else if (node.kind === "consumer_gap") {
    symbol = node.detail || node.label;
    typeLabel = "消费者未解析";
    moduleKey = "consumer_gap";
    moduleLabel = "消费者缺口";
    basis = "生产端 topic 已确认，但当前仓库没有匹配的监听注解；这是缺口，不是已消费。";
  } else if (node.kind === "table") {
    symbol = `table:${node.label}`;
    typeLabel = "数据表";
    moduleKey = "table";
    moduleLabel = "数据表";
    basis = "实体/表名的静态映射；字段定义见数据模型。";
  } else if (node.kind === "cache") {
    symbol = node.detail || node.label;
    typeLabel = "缓存操作";
    moduleKey = "cache";
    moduleLabel = "缓存";
    basis = "RedisTemplate 调用点；缓存键与生命周期以源码为准。";
  } else if (node.kind === "external") {
    symbol = node.detail || node.label;
    typeLabel = "外部系统";
    moduleKey = "external";
    moduleLabel = "外部系统";
    basis = "外部客户端调用点；远端系统不参与静态调用解析。";
  } else if (node.kind === "unresolved") {
    symbol = node.detail || node.label;
    typeLabel = "未解析";
    moduleKey = "unresolved";
    moduleLabel = "未解析";
    basis = "目标未能静态解析，不能当作已确认调用。";
  }

  return { symbol, typeLabel, basis, moduleKey, moduleLabel };
}

function flowEdgeCertainty(edge: ChainEdge, nodes: Map<string, ChainNode>): EdgeCertainty {
  const from = nodes.get(edge.from);
  const to = nodes.get(edge.to);
  if (
    edge.kind === "UNRESOLVED" ||
    !from ||
    !to ||
    from.status !== "resolved" ||
    to.status !== "resolved"
  ) {
    return "unconfirmed";
  }
  if (edge.confidence >= 0.9) return "confirmed";
  if (edge.confidence >= 0.6) return "inferred";
  return "unconfirmed";
}

function buildFlowGraph(chain: Chain): FlowGraph {
  const nodes = new Map(chain.nodes.map((node) => [node.id, node]));
  const edges: FlowEdge[] = [];
  for (const [index, edge] of chain.edges.entries()) {
    if (!nodes.has(edge.from) || !nodes.has(edge.to)) continue;
    edges.push({
      ...edge,
      key: `${index}:${edge.from}->${edge.to}`,
      certainty: flowEdgeCertainty(edge, nodes),
    });
  }
  const outgoing = new Map<string, FlowEdge[]>();
  const incoming = new Map<string, FlowEdge[]>();
  for (const edge of edges) {
    if (!outgoing.has(edge.from)) outgoing.set(edge.from, []);
    if (!incoming.has(edge.to)) incoming.set(edge.to, []);
    outgoing.get(edge.from)!.push(edge);
    incoming.get(edge.to)!.push(edge);
  }
  const depths = new Map<string, number>();
  if (nodes.has("entry")) {
    depths.set("entry", 0);
    const queue: string[] = ["entry"];
    while (queue.length) {
      const current = queue.shift()!;
      const nextDepth = (depths.get(current) || 0) + 1;
      for (const edge of outgoing.get(current) || []) {
        if (depths.has(edge.to)) continue;
        depths.set(edge.to, nextDepth);
        queue.push(edge.to);
      }
    }
  }
  const meta = new Map<string, FlowNodeMeta>();
  for (const node of nodes.values()) meta.set(node.id, flowNodeMeta(node, chain));
  return { chain, nodes, edges, incoming, outgoing, depths, meta, visible: new Set<string>() };
}

function flowIsUnresolvedEdge(edge: FlowEdge, graph: FlowGraph): boolean {
  // “消费者未解析”是流程缺口，不是普通未解析调用；默认保留这条虚线，
  // 否则用户会误以为生产端之后已经完整结束。
  if (edge.kind === "CONSUMES" && graph.nodes.get(edge.to)?.kind === "consumer_gap") {
    return false;
  }
  return edge.kind === "UNRESOLVED" ||
    edge.certainty === "unconfirmed" ||
    graph.nodes.get(edge.from)?.status !== "resolved" ||
    graph.nodes.get(edge.to)?.status !== "resolved";
}

function computeFlowVisible(graph: FlowGraph): Set<string> {
  const visible = new Set<string>();
  const allow = (id: string | null | undefined) => {
    if (!id) return;
    const node = graph.nodes.get(id);
    if (!node) return;
    if (!state.chainShowUnresolved && (
      node.kind === "unresolved" ||
      (node.status !== "resolved" && node.kind !== "consumer_gap")
    )) return;
    visible.add(id);
  };
  allow("entry");
  allow(state.chainSelectedNodeId);

  if (state.chainView === "data") {
    for (const node of graph.nodes.values()) {
      if (FLOW_DATA_VIEW_KINDS.has(node.kind)) allow(node.id);
    }
  } else {
    const limit = state.chainDownstreamDepth;
    for (const node of graph.nodes.values()) {
      if ((graph.depths.get(node.id) ?? Number.POSITIVE_INFINITY) <= limit) allow(node.id);
      if (FLOW_DATA_KINDS.has(node.kind)) allow(node.id);
    }
    for (const node of graph.nodes.values()) {
      if (!FLOW_DATA_KINDS.has(node.kind)) continue;
      for (const edge of graph.incoming.get(node.id) || []) allow(edge.from);
    }
  }

  // MQ 节点通常在第 4 层以后；默认范围不应把“消息生产/消费”截断。
  // 只为 MQ 及其祖先路径破例，其他层仍受“展开到第 N 层”控制。
  const revealPath = (id: string) => {
    let current: string | undefined = id;
    while (current) {
      allow(current);
      const parentEdge = (graph.incoming.get(current) || [])[0];
      current = parentEdge?.from;
    }
  };
  for (const node of graph.nodes.values()) {
    if (node.kind === "mq" || node.kind === "consumer" || node.kind === "consumer_gap") {
      revealPath(node.id);
    }
  }

  if (state.chainUpstreamAll && state.chainSelectedNodeId) {
    const seen = new Set<string>([state.chainSelectedNodeId]);
    const queue = [state.chainSelectedNodeId];
    while (queue.length) {
      const current = queue.shift()!;
      for (const edge of graph.incoming.get(current) || []) {
        if (seen.has(edge.from)) continue;
        seen.add(edge.from);
        allow(edge.from);
        queue.push(edge.from);
      }
    }
  }

  if (state.chainShowUnresolved) {
    for (const node of graph.nodes.values()) {
      if (node.kind === "unresolved" || node.status !== "resolved") visible.add(node.id);
    }
  }
  return visible;
}

function flowEdgeCounts(graph: FlowGraph): Record<EdgeCertainty, number> {
  const counts: Record<EdgeCertainty, number> = { confirmed: 0, inferred: 0, unconfirmed: 0 };
  for (const edge of graph.edges) {
    if (!graph.visible.has(edge.from) || !graph.visible.has(edge.to)) continue;
    if (flowIsUnresolvedEdge(edge, graph) && !state.chainShowUnresolved) continue;
    counts[edge.certainty] += 1;
  }
  return counts;
}

function flowNodeOrder(node: ChainNode): number {
  return {
    entry: 0,
    method: 10,
    mq: 12,
    consumer: 14,
    mapper: 20,
    repository: 21,
    table: 30,
    cache: 31,
    external: 32,
    consumer_gap: 90,
    unresolved: 90,
  }[node.kind] ?? 50;
}

function flowSortNodes(nodes: ChainNode[]): ChainNode[] {
  return [...nodes].sort((left, right) =>
    flowNodeOrder(left) - flowNodeOrder(right) || left.label.localeCompare(right.label, "zh-CN"));
}

function flowNodeSize(node: ChainNode): { w: number; h: number } {
  if (node.kind === "entry") return { w: 260, h: 86 };
  if (node.kind === "mq" || node.kind === "consumer") return { w: 252, h: 78 };
  if (node.kind === "consumer_gap") return { w: 224, h: 68 };
  if (node.kind === "table") return { w: 194, h: 58 };
  if (node.kind === "cache" || node.kind === "external" || node.kind === "unresolved") return { w: 214, h: 62 };
  return { w: 222, h: 66 };
}

function flowModuleRank(key: string): number {
  if (key === "entry") return 0;
  if (key === "mq") return 20;
  if (key === "consumer") return 21;
  if (key === "consumer_gap") return 99;
  if (key === "table" || key === "data-table") return 80;
  if (key === "data-cache") return 81;
  if (key === "data-external") return 82;
  if (key === "cache") return 81;
  if (key === "external") return 82;
  if (key === "unresolved") return 99;
  return 10;
}

function layoutFlow(graph: FlowGraph): FlowLayout {
  const boxes = new Map<string, FlowBox>();
  const columns: FlowColumn[] = [];
  const dataView = state.chainView === "data";
  const columnWidth = dataView ? 250 : 280;
  const gap = dataView ? 64 : 82;
  const pad = dataView ? 24 : 28;
  const top = dataView ? 44 : 50;
  const rowGap = dataView ? 14 : 18;
  let height = 300;
  let width = 620;

  const placeColumn = (nodes: ChainNode[], x: number, label: string) => {
    let y = top;
    for (const node of flowSortNodes(nodes)) {
      const size = flowNodeSize(node);
      boxes.set(node.id, { x: x + (columnWidth - size.w) / 2, y, w: size.w, h: size.h });
      y += size.h + rowGap;
    }
    columns.push({ x, label, width: columnWidth });
    height = Math.max(height, y + pad - rowGap);
    width = Math.max(width, x + columnWidth + pad);
  };
  const placeGroup = (nodes: ChainNode[], x: number, label: string) => {
    const sorted = flowSortNodes(nodes);
    const rowsPerColumn = 7;
    const chunks = Math.ceil(sorted.length / rowsPerColumn) || 1;
    let cursor = x;
    for (let index = 0; index < chunks; index += 1) {
      const chunk = sorted.slice(index * rowsPerColumn, (index + 1) * rowsPerColumn);
      const suffix = chunks > 1 ? ` · ${index + 1}/${chunks}` : "";
      placeColumn(chunk, cursor, `${label}${suffix}`);
      cursor += columnWidth + gap;
    }
    return cursor;
  };

  const visibleNodes = [...graph.visible]
    .map((id) => graph.nodes.get(id))
    .filter((node): node is ChainNode => Boolean(node));

  if (state.chainView === "business") {
    const pathNodes = visibleNodes.filter((node) => !FLOW_DATA_KINDS.has(node.kind));
    const dataNodes = visibleNodes.filter((node) => FLOW_DATA_KINDS.has(node.kind));
    const layers = new Map<number, ChainNode[]>();
    for (const node of pathNodes) {
      const depth = graph.depths.get(node.id) ?? 0;
      if (!layers.has(depth)) layers.set(depth, []);
      layers.get(depth)!.push(node);
    }
    const depths = [...layers.keys()].sort((left, right) => left - right);
    let x = pad;
    for (const depth of depths) {
      const label = depth === 0 ? "当前入口" : depth === 1 ? "业务路径" : `调用层 ${depth}`;
      x = placeGroup(layers.get(depth)!, x, label);
    }
    if (dataNodes.length) {
      placeGroup(dataNodes, x, `数据访问 · ${dataNodes.length}`);
    }
  } else {
    const groups = new Map<string, { label: string; nodes: ChainNode[] }>();
    const category = (node: ChainNode) => {
      if (state.chainView !== "data") return null;
      if (node.kind === "table") return { key: "data-table", label: "数据表" };
      if (node.kind === "cache") return { key: "data-cache", label: "缓存" };
      if (node.kind === "external") return { key: "data-external", label: "外部系统" };
      return null;
    };
    for (const node of visibleNodes) {
      const meta = graph.meta.get(node.id)!;
      const group = category(node);
      const key = group?.key || meta.moduleKey;
      const label = group?.label || meta.moduleLabel;
      if (!groups.has(key)) groups.set(key, { label, nodes: [] });
      groups.get(key)!.nodes.push(node);
    }
    const ordered = [...groups.entries()].sort((left, right) =>
      flowModuleRank(left[0]) - flowModuleRank(right[0]) || left[1].label.localeCompare(right[1].label, "zh-CN"));
    let x = pad;
    for (const [, group] of ordered) {
      x = placeGroup(group.nodes, x, `${group.label} · ${group.nodes.length}`);
    }
    if (!ordered.length) {
      columns.push({ x: pad, label: "当前范围", width: columnWidth });
      width = 620;
      height = 300;
    }
  }

  const order = [...boxes.entries()]
    .sort((left, right) => left[1].x - right[1].x || left[1].y - right[1].y)
    .map(([id]) => id);
  flowVisibleOrder = order;
  return { width: Math.max(width, pad * 2 + columnWidth), height, boxes, columns };
}

async function loadEntries() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const entries = await api(`/api/repositories/${repoId}/entrypoints?limit=2000`);
    if (state.activeRepoId !== repoId) return;
    state.entries = entries;
    renderFeatureOptions();
    renderEntries();
    renderJvmTraceEntries();
    if (state.activeEntryId && !entries.some((entry) => entry.id === state.activeEntryId)) {
      state.activeEntryId = null;
      state.chain = null;
      renderChainEmpty("入口已随代码变更失效，请重新选择。");
    } else if (state.activeEntryId && state.chain) {
      await loadChain(state.activeEntryId, true);
    } else if (document.body.dataset.view === "chains" && !state.activeEntryId && entries.length) {
      await selectEntry(entries[0].id);
    }
  } catch (error) {
    const box = $("#entry-list");
    box.replaceChildren(el("div", "error-box", `无法解析入口：${error.message}`));
    $("#entries-count").textContent = "";
  }
}

function renderFeatureOptions() {
  const select = $("#entry-feature");
  if (!select) return;
  const previous = select.value;
  const features = [...new Set(state.entries.map((entry) => entry.feature))]
    .filter(Boolean)
    .sort((left, right) => left.localeCompare(right, "zh-CN"));
  select.replaceChildren(new Option("全部功能", ""));
  for (const feature of features) {
    select.append(new Option(feature, feature));
  }
  select.value = features.includes(previous) ? previous : "";
}

function renderEntries() {
  const box = $("#entry-list");
  const query = $("#entry-search").value.trim().toLowerCase();
  const feature = $("#entry-feature").value;
  const filtered = state.entries.filter((entry) => {
    if (feature && entry.feature !== feature) return false;
    const haystack = `${entry.http_method} ${entry.path} ${entry.feature} ${entry.business_goal || ""} ${entry.controller} ${entry.method}`.toLowerCase();
    return haystack.includes(query);
  });
  const visible = filtered.slice(0, 80);
  $("#entries-count").textContent = state.entries.length
    ? `${visible.length} / ${filtered.length} 显示 · 共 ${state.entries.length} 个入口`
    : "0 个入口";
  box.replaceChildren();
  if (!filtered.length) {
    box.append(el("div", "empty", state.entries.length
      ? "没有匹配的入口"
      : "当前仓库未发现 Java/Spring HTTP 入口。P1 先支持 Spring Controller。"));
    return;
  }
  if (filtered.length > visible.length) {
    box.append(el("div", "entry-more", `只显示前 ${visible.length} 个入口；用搜索或功能过滤缩小范围。`));
  }
  for (const entry of visible) {
    const item = el("button", "entry-item");
    item.type = "button";
    if (entry.id === state.activeEntryId) item.classList.add("active");
    item.append(el("span", `http-method method-${entry.http_method.toLowerCase()}`, entry.http_method));
    const main = el("div", "entry-main");
    const goal = el("div", "entry-goal",
      [entry.feature, entry.business_goal].filter(Boolean).join(" · ") || entry.method);
    goal.title = `${entry.feature} · ${entry.controller}.${entry.method}`;
    main.append(
      goal,
      el("div", "entry-path", entry.path),
      el("div", "entry-meta", `${entry.controller}.${entry.method}`)
    );
    item.append(main);
    item.title = `${entry.http_method} ${entry.path}\n${entry.file}:${entry.line}`;
    item.onclick = () => selectEntry(entry.id);
    box.append(item);
  }
}

async function selectEntry(entryId: string) {
  state.activeEntryId = entryId;
  state.chainView = "business";
  state.chainSelectedNodeId = null;
  state.chainZoom = 1;
  state.chainPanX = 0;
  state.chainPanY = 0;
  state.chainDownstreamDepth = 3;
  state.chainUpstreamAll = false;
  state.chainShowUnresolved = false;
  if (!state.chainRailCollapsed) {
    state.chainRailCollapsed = true;
    syncFlowRail();
  }
  renderEntries();
  const params = new URLSearchParams(location.search);
  params.set("repo", String(state.activeRepoId));
  params.set("entry", entryId);
  history.replaceState(null, "", `?${params.toString()}${location.hash}`);
  await loadChain(entryId);
  state.impact = null;
  if (document.querySelector("#impact.view-panel.active")) await loadImpact();
}

async function loadChain(entryId: string, silent = false) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  if (!silent) {
    $("#chain-view").replaceChildren(el("div", "loading", "正在沿调用链解析到数据表和副作用…"));
  }
  try {
    const data = await api(
      `/api/repositories/${repoId}/chains?entry=${encodeURIComponent(entryId)}`
    );
    if (state.activeRepoId !== repoId || state.activeEntryId !== entryId) return;
    state.chain = data;
    if (!state.chainSelectedNodeId || !data.nodes.some((node) => node.id === state.chainSelectedNodeId)) {
      state.chainSelectedNodeId = data.nodes.some((node) => node.id === "entry") ? "entry" : data.nodes[0]?.id || null;
    }
    renderChain();
  } catch (error) {
    $("#chain-view").replaceChildren(el("div", "error-box", error.message));
  }
}

function ensureChainWorkspace() {
  if (!state.activeRepoId) return;
  if (!state.entries.length) {
    renderChainEmpty("正在加载功能入口；稍候如果没有变化，请重新扫描仓库。");
    return;
  }
  if (!state.activeEntryId) {
    void selectEntry(state.entries[0].id);
    return;
  }
  if (!state.chain) {
    void loadChain(state.activeEntryId);
    return;
  }
  if (!$("#chain-view")?.querySelector(".flow-workspace")) renderChain();
}

function renderChainEmpty(message: string) {
  const box = $("#chain-view");
  const empty = el("div", "flow-empty");
  empty.append(el("div", "flow-empty-title", message));
  empty.append(el("div", "flow-empty-text",
    "入口来自已登记的本地仓库；不会推断仓库里不存在的调用链。"));
  const actions = el("div", "flow-empty-actions");
  const pick = el("button", "flow-inline-action", "选择功能入口");
  pick.type = "button";
  pick.onclick = () => {
    if (state.chainRailCollapsed) toggleEntryRail();
    else $("#entry-search")?.focus({ preventScroll: true });
  };
  const overview = el("button", "flow-inline-action", "查看工程总览");
  overview.type = "button";
  overview.onclick = () => showView("overview");
  actions.append(pick, overview);
  empty.append(actions);
  box.replaceChildren(empty);
}

function renderChain() {
  const box = $("#chain-view");
  const chain = state.chain;
  if (!chain) {
    renderChainEmpty("选择一个功能入口，查看它到数据表的链路。");
    return;
  }
  const graph = buildFlowGraph(chain);
  if (!state.chainSelectedNodeId || !graph.nodes.has(state.chainSelectedNodeId)) {
    state.chainSelectedNodeId = graph.nodes.has("entry") ? "entry" : chain.nodes[0]?.id || null;
  }
  graph.visible = computeFlowVisible(graph);
  flowGraph = graph;
  flowLayout = layoutFlow(graph);
  box.replaceChildren();
  box.append(renderFlowContext(chain));
  const workspace = el("div", "flow-workspace");
  workspace.append(renderFlowToolbar(graph));
  const grid = el("div", "flow-stage-grid");
  const canvas = renderFlowCanvas(graph);
  const detail = el("aside", "flow-detail");
  detail.id = "flow-detail";
  detail.setAttribute("aria-live", "polite");
  grid.append(canvas, detail);
  workspace.append(grid);
  box.append(workspace);
  updateFlowSelection();
  requestAnimationFrame(() => {
    const canvas = $("#flow-canvas");
    if (state.chainView === "data" && canvas && canvas.clientWidth >= 700) {
      fitFlowCanvas(30);
    } else {
      focusFlowCanvas(state.chainSelectedNodeId || "entry");
    }
    canvas?.focus({ preventScroll: true });
  });
}

function flowContextCard(title: string): { card: HTMLElement; body: HTMLElement } {
  const card = el("article", "flow-context-card");
  const body = el("div", "flow-context-body");
  const head = el("div", "flow-context-head");
  head.append(el("span", "flow-context-title", title));
  card.append(head, body);
  return { card, body };
}

function renderFlowContext(chain: Chain): HTMLElement {
  const strip = el("div", "flow-context");
  const entry = flowContextCard("当前入口");
  const route = el("div", "flow-entry-route");
  route.append(flowHttpBadge(chain.entry.http_method), el("code", "flow-entry-path", chain.entry.path));
  entry.body.append(route);
  entry.body.append(el("div", "flow-entry-sub",
    `${chain.entry.feature || "未命名功能"} · ${chain.entry.controller}.${chain.entry.method}`));
  const goal = el("div", "flow-entry-goal",
    chain.entry.business_goal || "该入口没有额外的业务目标描述。");
  entry.body.append(goal);
  entry.body.append(flowSourceLink(chain.entry.file, chain.entry.line, `${chain.entry.file.split("/").pop()}:${chain.entry.line}`));
  strip.append(entry.card);

  const business = flowContextCard("业务路径");
  const stages = chain.story?.stages || [];
  if (stages.length) {
    const trail = el("div", "flow-path-trail");
    for (const stage of stages.slice(0, 3)) {
      const stageLabel = stage.title.split("·")[0].trim();
      const step = el("span", "flow-path-step", flowShort(stageLabel, 18));
      step.title = `${STORY_PHASE[stage.phase] || stage.phase} · ${stage.detail}`;
      trail.append(step);
      trail.append(el("span", "flow-path-arrow", "›"));
    }
    if (stages.length > 3) trail.append(el("span", "flow-path-more", `+${stages.length - 3}`));
    business.body.append(trail);
    business.body.append(el("div", "flow-context-note",
      `${stages.length} 个业务步骤；下方画布展示静态关系与证据。`));
  } else {
    business.body.append(el("div", "flow-context-empty",
      "该入口没有归纳出业务步骤；仍可在画布中逐节点核对调用关系。"));
  }
  const mqNode = chain.nodes.find((node) => node.kind === "mq");
  if (mqNode) {
    const consumer = chain.nodes.find((node) => node.kind === "consumer");
    const gap = chain.nodes.find((node) => node.kind === "consumer_gap");
    const topic = mqNode.detail.match(/topic\s*[:：]\s*([^·]+)/)?.[1]?.trim() || "未解析";
    const mqBox = el("div", "flow-mq-summary");
    mqBox.append(
      el("div", "flow-mq-topic", `MQ · ${topic}`),
      el("div", "flow-mq-note", consumer
        ? `消费者 ${consumer.detail.match(/group\s*[:：]\s*([^·]+)/)?.[1]?.trim() || "已匹配"}`
        : gap
          ? "消费者未解析：当前仓库只有生产端，消费逻辑在外部服务。"
          : "生产端已识别，未找到可匹配的消费者注解。"),
    );
    const locate = el("button", "flow-inline-action", consumer || gap ? "定位消息链路" : "定位消息节点");
    locate.type = "button";
    locate.onclick = () => focusFlowCanvas((consumer || gap || mqNode).id);
    mqBox.append(locate);
    business.body.append(mqBox);
  }
  strip.append(business.card);

  const data = flowContextCard("数据访问");
  if (chain.tables.length) {
    const chips = el("div", "flow-chip-row");
    for (const table of chain.tables.slice(0, 3)) chips.append(el("span", "flow-data-chip", table));
    if (chain.tables.length > 3) chips.append(el("span", "flow-data-chip muted", `+${chain.tables.length - 3}`));
    data.body.append(chips);
  }
  const dataKinds = new Set(chain.nodes.filter((node) => FLOW_DATA_KINDS.has(node.kind)).map((node) => node.kind));
  const sideCount = chain.side_effects.length;
  data.body.append(el("div", "flow-context-note",
    dataKinds.size || sideCount
      ? `${chain.tables.length} 张表 · ${chain.nodes.filter((node) => node.kind === "cache").length} 个缓存点 · ${chain.nodes.filter((node) => node.kind === "external").length} 个外部系统`
      : "未静态解析到数据表、缓存或外部系统。"));
  if (!chain.tables.length && !sideCount) {
    data.body.append(el("div", "flow-context-empty", "可切回业务路径，继续核对调用节点。"));
  }
  const impact = el("button", "flow-inline-action", "变更影响与测试");
  impact.type = "button";
  impact.onclick = () => {
    showView("impact");
    void loadImpact();
  };
  data.body.append(impact);
  strip.append(data.card);
  return strip;
}

function flowToolbarButton(label: string, title: string, onClick: () => void): HTMLButtonElement {
  const button = el("button", "flow-tool-btn", label);
  button.type = "button";
  button.title = title;
  button.onclick = onClick;
  return button;
}

function renderFlowToolbar(graph: FlowGraph): HTMLElement {
  const bar = el("div", "flow-toolbar");
  const tabs = el("div", "flow-tabs");
  tabs.setAttribute("role", "tablist");
  const views: Array<[FlowViewMode, string]> = [
    ["business", "业务路径"],
    ["module", "按模块"],
    ["data", "数据访问"],
  ];
  for (const [mode, label] of views) {
    const tab = el("button", "flow-tab", label);
    tab.type = "button";
    tab.dataset.flowView = mode;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", String(state.chainView === mode));
    tab.classList.toggle("is-active", state.chainView === mode);
    tab.onclick = () => setFlowView(mode);
    tabs.append(tab);
  }
  bar.append(tabs);

  const actions = el("div", "flow-toolbar-actions");
  const upstream = flowToolbarButton(
    "展开上游",
    "显示当前选中节点的所有上游祖先；不会推断不存在的调用",
    () => toggleFlowUpstream(graph),
  );
  upstream.id = "flow-upstream";
  upstream.setAttribute("aria-pressed", String(state.chainUpstreamAll));
  upstream.classList.toggle("is-active", state.chainUpstreamAll);
  actions.append(upstream);

  const atMax = !Number.isFinite(state.chainDownstreamDepth);
  const downstream = flowToolbarButton(
    atMax ? "已展开全部" : "展开下游",
    atMax ? "当前功能的下游节点已全部显示" : "逐层增加下游方法节点，避免一次展开整条调用链",
    () => expandFlowDownstream(),
  );
  downstream.id = "flow-downstream";
  downstream.disabled = atMax;
  actions.append(downstream);

  const unresolvedCount = graph.chain.unresolved.length ||
    graph.edges.filter((edge) => flowIsUnresolvedEdge(edge, graph)).length;
  const unresolved = flowToolbarButton(
    state.chainShowUnresolved ? "隐藏未解析" : "显示未解析关系",
    unresolvedCount ? "虚线点线表示未解析关系；不会标记为已确认" : "当前功能没有未解析关系",
    () => toggleFlowUnresolved(graph, unresolvedCount),
  );
  unresolved.id = "flow-unresolved";
  unresolved.setAttribute("aria-pressed", String(state.chainShowUnresolved));
  unresolved.classList.toggle("is-active", state.chainShowUnresolved);
  unresolved.disabled = unresolvedCount === 0 && !state.chainShowUnresolved;
  actions.append(unresolved);

  const reset = flowToolbarButton("重置范围", "恢复默认下游范围并隐藏未解析关系", resetFlowRange);
  reset.id = "flow-reset";
  actions.append(reset);
  bar.append(actions);

  const hidden = graph.nodes.size - graph.visible.size;
  const range = el("div", "flow-range");
  range.append(el("span", "flow-range-note", hidden ? `还有 ${hidden} 个节点在范围外` : "当前功能范围已完整"));
  const counts = flowEdgeCounts(graph);
  range.append(el("span", "flow-edge-counts",
    `已确认 ${counts.confirmed} · 推断 ${counts.inferred} · 待确认 ${counts.unconfirmed}`));
  bar.append(range);

  const legend = el("div", "flow-legend");
  legend.append(
    el("span", "flow-legend-item certainty-confirmed", "已确认"),
    el("span", "flow-legend-item certainty-inferred", "规则推断（虚线）"),
    el("span", "flow-legend-item certainty-unconfirmed", "待确认（点线）"),
  );
  bar.append(legend);
  return bar;
}

function setFlowView(mode: FlowViewMode) {
  if (state.chainView === mode) return;
  state.chainView = mode;
  renderChain();
}

function expandFlowDownstream() {
  const limits = [3, 5, 8, Number.POSITIVE_INFINITY];
  const index = limits.findIndex((limit) => limit > state.chainDownstreamDepth);
  if (index < 0) {
    toast("当前功能的下游节点已全部展开");
    return;
  }
  state.chainDownstreamDepth = limits[index];
  renderChain();
  toast(Number.isFinite(state.chainDownstreamDepth)
    ? `已展开到第 ${state.chainDownstreamDepth} 层`
    : "已展开全部下游节点");
}

function toggleFlowUpstream(graph: FlowGraph) {
  if (!state.chainUpstreamAll) {
    const selected = state.chainSelectedNodeId;
    const hasUpstream = Boolean(selected && (graph.incoming.get(selected)?.length || 0));
    if (!hasUpstream) {
      toast("当前选中节点没有更早的上游节点");
      return;
    }
  }
  state.chainUpstreamAll = !state.chainUpstreamAll;
  renderChain();
}

function toggleFlowUnresolved(graph: FlowGraph, unresolvedCount: number) {
  if (!state.chainShowUnresolved && unresolvedCount === 0) {
    toast("当前功能没有未解析关系");
    return;
  }
  state.chainShowUnresolved = !state.chainShowUnresolved;
  void graph;
  renderChain();
}

function resetFlowRange() {
  state.chainDownstreamDepth = 3;
  state.chainUpstreamAll = false;
  state.chainShowUnresolved = false;
  renderChain();
  toast("已恢复默认节点范围");
}

function svgEl<K extends keyof SVGElementTagNameMap>(tag: K, className?: string): SVGElementTagNameMap[K] {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  if (className) node.setAttribute("class", className);
  return node;
}

function flowMarker(id: string, color: string): SVGMarkerElement {
  const marker = svgEl("marker");
  marker.setAttribute("id", id);
  marker.setAttribute("markerWidth", "9");
  marker.setAttribute("markerHeight", "9");
  marker.setAttribute("refX", "8");
  marker.setAttribute("refY", "4.5");
  marker.setAttribute("orient", "auto");
  marker.setAttribute("markerUnits", "strokeWidth");
  const arrow = svgEl("path");
  arrow.setAttribute("d", "M0,0 L9,4.5 L0,9 z");
  arrow.setAttribute("fill", color);
  marker.append(arrow);
  return marker;
}

const FLOW_MINIMAP = { width: 158, height: 62, pad: 6 };

function flowMinimapColor(node: ChainNode): string {
  if (node.kind === "entry") return "#123c35";
  if (node.kind === "table") return "#6f94b5";
  if (node.kind === "cache") return "#c79a4a";
  if (node.kind === "external") return "#8b98b2";
  if (node.kind === "unresolved") return "#c86b62";
  return "#91b8ad";
}

function renderFlowMinimap(graph: FlowGraph, layout: FlowLayout): HTMLElement {
  const wrap = el("div", "flow-minimap");
  wrap.title = "全链路缩略图；点击定位画布";
  wrap.setAttribute("aria-label", "全链路缩略图");
  const head = el("div", "flow-minimap-head");
  head.append(
    el("span", "flow-minimap-title", "全链路"),
    el("span", "flow-minimap-count", `${graph.visible.size} 节点`),
  );
  const svg = svgEl("svg", "flow-minimap-canvas");
  svg.setAttribute("viewBox", `0 0 ${FLOW_MINIMAP.width} ${FLOW_MINIMAP.height}`);
  svg.setAttribute("aria-hidden", "true");
  const scale = Math.min(
    (FLOW_MINIMAP.width - FLOW_MINIMAP.pad * 2) / Math.max(1, layout.width),
    (FLOW_MINIMAP.height - FLOW_MINIMAP.pad * 2) / Math.max(1, layout.height),
  );
  const offsetX = (FLOW_MINIMAP.width - layout.width * scale) / 2;
  const offsetY = (FLOW_MINIMAP.height - layout.height * scale) / 2;
  const point = (x: number, y: number) => ({
    x: offsetX + x * scale,
    y: offsetY + y * scale,
  });
  for (const edge of graph.edges) {
    if (!graph.visible.has(edge.from) || !graph.visible.has(edge.to)) continue;
    const from = layout.boxes.get(edge.from);
    const to = layout.boxes.get(edge.to);
    if (!from || !to) continue;
    const line = svgEl("line", "flow-minimap-edge");
    const start = point(from.x + from.w, from.y + from.h / 2);
    const end = point(to.x, to.y + to.h / 2);
    line.setAttribute("x1", String(start.x));
    line.setAttribute("y1", String(start.y));
    line.setAttribute("x2", String(end.x));
    line.setAttribute("y2", String(end.y));
    svg.append(line);
  }
  for (const node of graph.nodes.values()) {
    if (!graph.visible.has(node.id)) continue;
    const box = layout.boxes.get(node.id);
    if (!box) continue;
    const rect = svgEl("rect", "flow-minimap-node");
    const start = point(box.x, box.y);
    rect.setAttribute("x", String(start.x));
    rect.setAttribute("y", String(start.y));
    rect.setAttribute("width", String(Math.max(2.5, box.w * scale)));
    rect.setAttribute("height", String(Math.max(2, box.h * scale)));
    rect.setAttribute("rx", "1.2");
    rect.setAttribute("fill", flowMinimapColor(node));
    svg.append(rect);
  }
  const viewport = svgEl("rect", "flow-minimap-viewport");
  viewport.id = "flow-minimap-viewport";
  svg.append(viewport);
  wrap.append(head, svg);
  wrap.addEventListener("pointerdown", (event) => event.stopPropagation());
  svg.addEventListener("click", (event) => {
    const canvas = $("#flow-canvas");
    if (!canvas) return;
    const rect = svg.getBoundingClientRect();
    const x = ((event.clientX - rect.left) / rect.width) * FLOW_MINIMAP.width;
    const y = ((event.clientY - rect.top) / rect.height) * FLOW_MINIMAP.height;
    const stageX = (x - offsetX) / scale;
    const stageY = (y - offsetY) / scale;
    state.chainPanX = canvas.clientWidth / 2 - stageX * state.chainZoom;
    state.chainPanY = canvas.clientHeight / 2 - stageY * state.chainZoom;
    applyFlowTransform();
  });
  return wrap;
}

function updateFlowMinimapViewport() {
  const viewport = document.querySelector<SVGRectElement>("#flow-minimap-viewport");
  const canvas = document.getElementById("flow-canvas");
  if (!viewport || !canvas || !flowLayout) return;
  const scale = Math.min(
    (FLOW_MINIMAP.width - FLOW_MINIMAP.pad * 2) / Math.max(1, flowLayout.width),
    (FLOW_MINIMAP.height - FLOW_MINIMAP.pad * 2) / Math.max(1, flowLayout.height),
  );
  const offsetX = (FLOW_MINIMAP.width - flowLayout.width * scale) / 2;
  const offsetY = (FLOW_MINIMAP.height - flowLayout.height * scale) / 2;
  const left = Math.max(0, Math.min(flowLayout.width, -state.chainPanX / state.chainZoom));
  const top = Math.max(0, Math.min(flowLayout.height, -state.chainPanY / state.chainZoom));
  const width = Math.min(flowLayout.width - left, canvas.clientWidth / state.chainZoom);
  const height = Math.min(flowLayout.height - top, canvas.clientHeight / state.chainZoom);
  viewport.setAttribute("x", String(offsetX + left * scale));
  viewport.setAttribute("y", String(offsetY + top * scale));
  viewport.setAttribute("width", String(Math.max(3, width * scale)));
  viewport.setAttribute("height", String(Math.max(3, height * scale)));
}

function renderFlowCanvas(graph: FlowGraph): HTMLElement {
  const layout = flowLayout!;
  const canvas = el("div", "flow-canvas");
  canvas.id = "flow-canvas";
  canvas.tabIndex = 0;
  canvas.setAttribute("role", "application");
  canvas.setAttribute("aria-label", "功能链路拓扑画布；滚轮缩放，拖拽平移，方向键移动");
  canvas.append(el("div", "flow-canvas-hint", "滚轮缩放 · 拖拽平移 · ←↑↓→ 平移 · F 适应"));

  const stage = el("div", "topo-stage");
  stage.id = "topo-stage";
  stage.style.width = `${layout.width}px`;
  stage.style.height = `${layout.height}px`;

  const svg = svgEl("svg", "topo-edges");
  svg.setAttribute("width", String(layout.width));
  svg.setAttribute("height", String(layout.height));
  svg.setAttribute("viewBox", `0 0 ${layout.width} ${layout.height}`);
  svg.setAttribute("aria-hidden", "true");
  const defs = svgEl("defs");
  defs.append(
    flowMarker("flow-arrow-confirmed", "#0f766e"),
    flowMarker("flow-arrow-inferred", "#b45309"),
    flowMarker("flow-arrow-unconfirmed", "#b42318"),
  );
  svg.append(defs);

  for (const column of layout.columns) {
    const label = el("div", "topo-column-label", column.label);
    label.style.left = `${column.x}px`;
    label.style.width = `${column.width}px`;
    label.title = column.label;
    stage.append(label);
  }

  for (const edge of graph.edges) {
    if (!graph.visible.has(edge.from) || !graph.visible.has(edge.to)) continue;
    if (flowIsUnresolvedEdge(edge, graph) && !state.chainShowUnresolved) continue;
    const from = layout.boxes.get(edge.from);
    const to = layout.boxes.get(edge.to);
    if (!from || !to) continue;
    const x1 = from.x + from.w;
    const y1 = from.y + from.h / 2;
    const x2 = to.x;
    const y2 = to.y + to.h / 2;
    const forward = x2 >= x1;
    const curve = Math.max(forward ? 56 : 92, Math.abs(x2 - x1) * 0.42);
    const pathData = forward
      ? `M ${x1} ${y1} C ${x1 + curve} ${y1}, ${x2 - curve} ${y2}, ${x2} ${y2}`
      : `M ${x1} ${y1} C ${x1 + 72} ${y1 - 54}, ${x2 - 72} ${y2 + 54}, ${x2} ${y2}`;
    const path = svgEl("path", `topo-edge certainty-${edge.certainty}`);
    path.setAttribute("d", pathData);
    path.setAttribute("data-edge-key", edge.key);
    path.setAttribute("data-from", edge.from);
    path.setAttribute("data-to", edge.to);
    path.setAttribute("marker-end", `url(#flow-arrow-${edge.certainty})`);
    const title = svgEl("title");
    title.textContent = `${CHAIN_EDGE[edge.kind] || edge.kind} · ${FLOW_CERTAINTY_LABEL[edge.certainty]} ${Math.round(edge.confidence * 100)}% · ${edge.evidence}`;
    path.append(title);
    svg.append(path);

    if (edge.certainty !== "confirmed") {
      const midX = (x1 + x2) / 2;
      const midY = (y1 + y2) / 2 - 5;
      const word = edge.certainty === "inferred" ? "规则推断" : "待确认";
      const group = svgEl("g", `topo-edge-label certainty-${edge.certainty}`);
      group.setAttribute("transform", `translate(${midX}, ${midY})`);
      const rect = svgEl("rect");
      rect.setAttribute("x", String(-(word.length * 6.2 + 8)));
      rect.setAttribute("y", "-8");
      rect.setAttribute("width", String(word.length * 12.4 + 16));
      rect.setAttribute("height", "15");
      rect.setAttribute("rx", "4");
      const text = svgEl("text");
      text.setAttribute("x", "0");
      text.setAttribute("y", "3.5");
      text.setAttribute("text-anchor", "middle");
      text.textContent = word;
      group.append(rect, text);
      svg.append(group);
    }
  }
  stage.append(svg);

  for (const [index, id] of flowVisibleOrder.entries()) {
    const node = graph.nodes.get(id);
    const box = layout.boxes.get(id);
    if (!node || !box) continue;
    const meta = graph.meta.get(id)!;
    const button = el("button", `topo-node kind-${node.kind}`);
    button.type = "button";
    button.id = `flow-node-${index}`;
    button.dataset.nodeId = node.id;
    button.dataset.kind = node.kind;
    button.style.left = `${box.x}px`;
    button.style.top = `${box.y}px`;
    button.style.width = `${box.w}px`;
    button.style.height = `${box.h}px`;
    button.setAttribute("aria-label",
      `${meta.typeLabel} ${node.label}，置信度 ${Math.round(node.confidence * 100)}%`);
    button.setAttribute("aria-pressed", String(state.chainSelectedNodeId === id));
    if (node.status !== "resolved" || node.kind === "unresolved" || node.kind === "consumer_gap") {
      button.classList.add("is-unresolved");
    }
    const head = el("span", "topo-node-head");
    head.append(
      el("span", "topo-node-kind", meta.typeLabel),
      el("span", "topo-node-confidence", `${Math.round(node.confidence * 100)}%`),
    );
    const label = el("span", "topo-node-label", node.kind === "entry"
      ? `${node.label}`
      : node.label);
    const detail = el("span", "topo-node-detail", node.kind === "entry"
      ? `${graph.chain.entry.feature || "功能"} · ${graph.chain.entry.controller}.${graph.chain.entry.method}`
      : flowShort(node.detail || meta.symbol, 50));
    button.append(head, label, detail);
    button.title = `${meta.symbol}\n${node.file}:${node.line}\n置信度 ${Math.round(node.confidence * 100)}%`;
    button.onclick = () => selectFlowNode(id);
    button.addEventListener("keydown", (event) => {
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
      event.preventDefault();
      selectAdjacentFlowNode(event.key);
    });
    stage.append(button);
  }

  if (!layout.boxes.size) {
    const empty = el("div", "flow-canvas-empty");
    empty.append(
      el("b", "", "当前视图没有可展示节点"),
      el("span", "", "返回业务路径，或放宽节点范围后重试。"),
    );
    stage.append(empty);
  }

  if (state.chainView === "data") {
    const note = el("div", "flow-canvas-viewnote",
      "数据访问视图只渲染表、缓存和外部系统；Mapper 关系可在右侧“上游关系”核对。");
    canvas.append(note);
  }
  if (state.chainShowUnresolved && graph.chain.unresolved.length) {
    const note = el("div", "flow-unresolved-note");
    note.append(el("b", "", "未解析线索"));
    for (const item of graph.chain.unresolved.slice(0, 3)) {
      note.append(el("span", "", flowShort(item, 70)));
    }
    if (graph.chain.unresolved.length > 3) {
      note.append(el("span", "", `另有 ${graph.chain.unresolved.length - 3} 条，见后端链路报告。`));
    }
    canvas.append(note);
  }

  canvas.append(renderFlowMinimap(graph, layout));

  const controls = el("div", "flow-canvas-controls");
  const zoomOut = flowCanvasControl("−", "缩小", () => zoomFlow(0.86));
  zoomOut.id = "flow-zoom-out";
  const zoomIn = flowCanvasControl("+", "放大", () => zoomFlow(1.16));
  zoomIn.id = "flow-zoom-in";
  const zoomLabel = el("span", "flow-zoom-label", "100%");
  zoomLabel.id = "flow-zoom-label";
  const fit = flowCanvasControl("适应", "适应窗口（F）", fitFlowCanvas);
  fit.id = "flow-fit";
  controls.append(zoomOut, zoomLabel, zoomIn, fit);
  canvas.append(stage, controls);

  if (state.chainView === "data" && !graph.nodes.size) {
    // keep the empty state inside the canvas; no synthetic data nodes
  }
  if (state.chainView === "data" &&
      ![...graph.visible].some((id) => FLOW_DATA_KINDS.has(graph.nodes.get(id)?.kind || ""))) {
    const note = el("div", "flow-canvas-note");
    note.append(
      el("b", "", "当前功能没有静态解析到数据访问"),
      el("span", "", "可切回“业务路径”继续核对调用节点。"),
    );
    const back = el("button", "flow-inline-action", "切回业务路径");
    back.type = "button";
    back.onclick = () => setFlowView("business");
    note.append(back);
    canvas.append(note);
  }

  bindFlowCanvas(canvas);
  return canvas;
}

function flowCanvasControl(label: string, title: string, onClick: () => void): HTMLButtonElement {
  const button = el("button", "flow-canvas-control", label);
  button.type = "button";
  button.title = title;
  button.setAttribute("aria-label", title);
  button.onclick = onClick;
  return button;
}

function bindFlowCanvas(canvas: HTMLElement) {
  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    const rect = canvas.getBoundingClientRect();
    zoomFlow(event.deltaY < 0 ? 1.12 : 0.89, event.clientX - rect.left, event.clientY - rect.top);
  }, { passive: false });

  canvas.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const target = event.target as Element;
    if (target.closest(".topo-node") || target.closest(".flow-canvas-controls") ||
        target.closest(".flow-canvas-note") || target.closest(".flow-minimap")) return;
    flowDrag = {
      x: event.clientX,
      y: event.clientY,
      panX: state.chainPanX,
      panY: state.chainPanY,
      pointerId: event.pointerId,
    };
    canvas.classList.add("is-panning");
    canvas.setPointerCapture(event.pointerId);
    event.preventDefault();
  });

  canvas.addEventListener("pointermove", (event) => {
    if (!flowDrag || flowDrag.pointerId !== event.pointerId) return;
    state.chainPanX = flowDrag.panX + event.clientX - flowDrag.x;
    state.chainPanY = flowDrag.panY + event.clientY - flowDrag.y;
    applyFlowTransform();
  });

  const endDrag = (event: PointerEvent) => {
    if (!flowDrag || flowDrag.pointerId !== event.pointerId) return;
    flowDrag = null;
    canvas.classList.remove("is-panning");
    if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  };
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);

  canvas.addEventListener("keydown", (event) => {
    if (event.target !== canvas) return;
    const step = 56;
    if (event.key === "ArrowLeft") { event.preventDefault(); state.chainPanX -= step; applyFlowTransform(); }
    if (event.key === "ArrowRight") { event.preventDefault(); state.chainPanX += step; applyFlowTransform(); }
    if (event.key === "ArrowUp") { event.preventDefault(); state.chainPanY -= step; applyFlowTransform(); }
    if (event.key === "ArrowDown") { event.preventDefault(); state.chainPanY += step; applyFlowTransform(); }
    if (event.key === "+" || event.key === "=") { event.preventDefault(); zoomFlow(1.16); }
    if (event.key === "-" || event.key === "_") { event.preventDefault(); zoomFlow(0.86); }
    if (event.key === "0" || event.key === "f" || event.key === "F") { event.preventDefault(); fitFlowCanvas(); }
  });

  canvas.addEventListener("dblclick", (event) => {
    if ((event.target as Element).closest(".topo-node")) return;
    fitFlowCanvas();
  });
}

function applyFlowTransform() {
  const stage = $("#topo-stage");
  if (!stage) return;
  stage.style.transform = `translate(${state.chainPanX}px, ${state.chainPanY}px) scale(${state.chainZoom})`;
  const label = $("#flow-zoom-label");
  if (label) label.textContent = `${Math.round(state.chainZoom * 100)}%`;
  updateFlowMinimapViewport();
}

function fitFlowCanvas(padding = 54) {
  const canvas = $("#flow-canvas");
  const stage = $("#topo-stage");
  if (!canvas || !stage || !flowLayout) return;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (!width || !height) return;
  const scale = Math.min(
    (width - padding * 2) / flowLayout.width,
    (height - padding * 2) / flowLayout.height,
    1.08,
  );
  state.chainZoom = Math.max(0.32, Math.min(1.08, scale));
  state.chainPanX = (width - flowLayout.width * state.chainZoom) / 2;
  state.chainPanY = (height - flowLayout.height * state.chainZoom) / 2;
  applyFlowTransform();
}

function focusFlowCanvas(nodeId: string) {
  const canvas = $("#flow-canvas");
  if (!canvas || !flowLayout) return;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (!width || !height) return;
  const box = flowLayout.boxes.get(nodeId) || flowLayout.boxes.get("entry");
  state.chainZoom = Math.max(0.74, Math.min(0.9, (width - 64) / 900));
  state.chainPanX = 28 - (box?.x || 0) * state.chainZoom;
  state.chainPanY = 44 - (box?.y || 0) * state.chainZoom;
  applyFlowTransform();
}

function zoomFlow(factor: number, anchorX?: number, anchorY?: number) {
  const canvas = $("#flow-canvas");
  if (!canvas) return;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const x = anchorX ?? width / 2;
  const y = anchorY ?? height / 2;
  const previous = state.chainZoom;
  const next = Math.max(0.3, Math.min(2.4, previous * factor));
  if (next === previous) return;
  state.chainPanX = x - (x - state.chainPanX) * (next / previous);
  state.chainPanY = y - (y - state.chainPanY) * (next / previous);
  state.chainZoom = next;
  applyFlowTransform();
}

function selectAdjacentFlowNode(key: string) {
  const buttons = [...document.querySelectorAll<HTMLElement>(".topo-node")];
  if (!buttons.length) return;
  const currentButton = buttons.find((item) => item.dataset.nodeId === state.chainSelectedNodeId);
  if (!currentButton) {
    const first = buttons[0].dataset.nodeId;
    if (first) selectFlowNode(first);
    return;
  }
  const current = currentButton.getBoundingClientRect();
  const currentX = current.left + current.width / 2;
  const currentY = current.top + current.height / 2;
  const horizontal = key === "ArrowLeft" || key === "ArrowRight";
  const positive = key === "ArrowRight" || key === "ArrowDown";
  const candidates = buttons
    .filter((item) => item !== currentButton)
    .map((item) => {
      const rect = item.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      const primary = horizontal ? x - currentX : y - currentY;
      const secondary = horizontal ? Math.abs(y - currentY) : Math.abs(x - currentX);
      return { item, primary, secondary, score: Math.abs(primary) + secondary * 1.7 };
    })
    .filter((candidate) => positive ? candidate.primary > 4 : candidate.primary < -4)
    .sort((left, right) => left.score - right.score);
  const next = candidates[0]?.item || buttons[(buttons.indexOf(currentButton) + 1) % buttons.length];
  const nextId = next.dataset.nodeId;
  if (!nextId) return;
  selectFlowNode(nextId);
  requestAnimationFrame(() => next.focus({ preventScroll: true }));
}

function flowPath(graph: FlowGraph, targetId: string | null): { nodes: Set<string>; edges: Set<string> } {
  const nodes = new Set<string>();
  const edges = new Set<string>();
  if (!targetId || !graph.nodes.has(targetId)) return { nodes, edges };
  if (targetId === "entry") {
    nodes.add("entry");
    return { nodes, edges };
  }
  const parentNode = new Map<string, string>();
  const parentEdge = new Map<string, FlowEdge>();
  const queue = ["entry"];
  const seen = new Set<string>(["entry"]);
  while (queue.length) {
    const current = queue.shift()!;
    for (const edge of graph.outgoing.get(current) || []) {
      if (seen.has(edge.to)) continue;
      seen.add(edge.to);
      parentNode.set(edge.to, current);
      parentEdge.set(edge.to, edge);
      queue.push(edge.to);
    }
  }
  if (!parentNode.has(targetId)) {
    nodes.add(targetId);
    return { nodes, edges };
  }
  let current = targetId;
  nodes.add(current);
  while (current !== "entry") {
    const edge = parentEdge.get(current);
    const parent = parentNode.get(current);
    if (!edge || !parent) break;
    edges.add(edge.key);
    nodes.add(parent);
    current = parent;
  }
  return { nodes, edges };
}

function selectFlowNode(id: string) {
  if (!flowGraph?.nodes.has(id)) return;
  state.chainSelectedNodeId = id;
  if (!flowGraph.visible.has(id)) {
    renderChain();
    return;
  }
  updateFlowSelection();
}

function updateFlowSelection() {
  const graph = flowGraph;
  if (!graph) return;
  const selected = state.chainSelectedNodeId;
  const path = flowPath(graph, selected);
  const hasSelection = Boolean(selected && selected !== "entry" && path.nodes.size);
  document.querySelectorAll<HTMLElement>(".topo-node").forEach((button) => {
    const id = button.dataset.nodeId || "";
    const isSelected = id === selected;
    const onPath = path.nodes.has(id);
    button.classList.toggle("is-selected", isSelected);
    button.classList.toggle("is-dimmed", hasSelection && !onPath);
    button.setAttribute("aria-pressed", String(isSelected));
  });
  document.querySelectorAll<SVGPathElement>(".topo-edge").forEach((edge) => {
    const key = edge.getAttribute("data-edge-key") || "";
    edge.classList.toggle("is-path", path.edges.has(key));
    edge.classList.toggle("is-dimmed", hasSelection && !path.edges.has(key));
  });
  renderFlowDetail(graph);
}

function flowDetailSection(title: string, hint?: string): HTMLElement {
  const section = el("section", "flow-detail-section");
  const head = el("div", "flow-detail-section-head");
  head.append(el("span", "flow-detail-label", title));
  if (hint) head.append(el("span", "flow-detail-hint", hint));
  section.append(head);
  return section;
}

function flowCertaintyBadge(certainty: EdgeCertainty): HTMLElement {
  return el("span", `flow-certainty certainty-${certainty}`, FLOW_CERTAINTY_LABEL[certainty]);
}

function flowRelationSection(
  graph: FlowGraph,
  title: string,
  hint: string,
  edges: FlowEdge[],
  side: "incoming" | "outgoing",
): HTMLElement {
  const section = flowDetailSection(title, edges.length ? `${edges.length} 条` : undefined);
  if (!edges.length) {
    section.append(el("div", "flow-detail-empty", hint));
    return section;
  }
  const list = el("div", "flow-rel-list");
  for (const edge of edges.slice(0, 12)) {
    const otherId = side === "incoming" ? edge.from : edge.to;
    const other = graph.nodes.get(otherId);
    const meta = graph.meta.get(otherId);
    if (!other || !meta) continue;
    const row = el("div", `flow-rel-row certainty-${edge.certainty}`);
    row.tabIndex = 0;
    row.title = `${FLOW_CERTAINTY_LABEL[edge.certainty]} · ${Math.round(edge.confidence * 100)}% · ${edge.evidence}`;
    const arrow = el("span", "flow-rel-arrow", side === "incoming" ? "←" : "→");
    const main = el("span", "flow-rel-main");
    main.append(
      el("span", "flow-rel-name", other.label),
      el("span", "flow-rel-kind", CHAIN_EDGE[edge.kind] || edge.kind),
    );
    const tail = el("span", "flow-rel-tail");
    tail.append(flowCertaintyBadge(edge.certainty));
    tail.append(el("span", "flow-rel-confidence", `${Math.round(edge.confidence * 100)}%`));
    row.append(arrow, main, tail);
    const location = storyLocation(edge.evidence);
    if (location) {
      row.append(flowSourceLink(location.file, location.line, `${location.file.split("/").pop()}:${location.line}`));
    } else {
      row.append(el("span", "flow-rel-evidence", flowShort(edge.evidence, 44)));
    }
    row.onclick = () => selectFlowNode(otherId);
    row.onkeydown = (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        selectFlowNode(otherId);
      }
    };
    list.append(row);
  }
  if (edges.length > 12) {
    list.append(el("div", "flow-detail-more", `只展示前 12 条；另有 ${edges.length - 12} 条关系。`));
  }
  section.append(list);
  return section;
}

function renderFlowDetail(graph: FlowGraph) {
  const panel = $("#flow-detail");
  if (!panel) return;
  const id = state.chainSelectedNodeId;
  const node = id ? graph.nodes.get(id) : null;
  const meta = id ? graph.meta.get(id) : null;
  if (!node || !meta) {
    panel.replaceChildren(el("div", "flow-detail-placeholder",
      "选择画布中的节点，查看完整符号、证据和上下游关系。"));
    return;
  }
  panel.classList.remove("detail-enter");
  void panel.offsetWidth;
  panel.classList.add("detail-enter");
  panel.replaceChildren();

  const head = el("div", "flow-detail-head");
  head.append(el("div", "flow-detail-kicker", "节点详情"));
  head.append(el("div", "flow-detail-title", node.label));
  const badges = el("div", "flow-detail-badges");
  badges.append(el("span", `flow-type-pill kind-${node.kind}`, meta.typeLabel));
  badges.append(el("span", `flow-status ${node.status === "resolved" ? "is-ok" : "is-warn"}`,
    node.status === "resolved" ? "已解析" : "未解析"));
  badges.append(el("span", "flow-confidence-pill", `置信 ${Math.round(node.confidence * 100)}%`));
  head.append(badges);
  panel.append(head);

  const symbol = flowDetailSection("完整符号名");
  symbol.append(el("code", "flow-symbol", meta.symbol));
  panel.append(symbol);

  const identity = flowDetailSection("位置与类型");
  const grid = el("div", "flow-detail-grid");
  const addCell = (label: string, value: string | HTMLElement) => {
    const cell = el("div", "flow-detail-cell");
    cell.append(el("span", "flow-detail-key", label));
    if (typeof value === "string") cell.append(el("span", "flow-detail-value", value));
    else cell.append(value);
    grid.append(cell);
  };
  addCell("节点类型", meta.typeLabel);
  addCell("分析状态", node.status === "resolved" ? "已解析" : "未解析");
  addCell("行号", String(node.line));
  addCell("置信度", `${Math.round(node.confidence * 100)}%`);
  identity.append(grid);
  const fileRow = el("div", "flow-file-row");
  fileRow.append(el("span", "flow-detail-key", "文件"));
  fileRow.append(flowSourceLink(node.file, node.line, node.file));
  identity.append(fileRow);
  panel.append(identity);

  const basis = flowDetailSection("分析依据");
  basis.append(el("p", "flow-basis", meta.basis));
  const meter = el("div", "flow-confidence-meter");
  const fill = el("span", "flow-confidence-fill");
  fill.style.width = `${Math.max(4, Math.min(100, node.confidence * 100))}%`;
  meter.append(fill);
  basis.append(meter);
  if (node.detail) basis.append(el("div", "flow-node-evidence", node.detail));
  panel.append(basis);

  panel.append(flowRelationSection(graph, "上游关系", "没有静态解析到上游调用。",
    graph.incoming.get(id) || [], "incoming"));
  panel.append(flowRelationSection(graph, "下游调用", "没有静态解析到下游关系。",
    graph.outgoing.get(id) || [], "outgoing"));

  const footer = el("div", "flow-detail-footnote");
  footer.textContent = "实线为静态已确认；虚线/点线分别为规则推断、待确认。关系证据可打开源码核对，不会把推断伪装成已调用。";
  panel.append(footer);
}

function renderChainEvidence(chain: Chain, nodes: Map<string, ChainNode>): HTMLElement {
  const details = el("details", "chain-evidence");
  details.open = false;
  details.append(el("summary", "chain-evidence-summary",
    `调用明细 · ${fmt(chain.edges.length)} 条边（证据视图，不是业务步骤）`));
  details.append(el("div", "chain-evidence-hint",
    "按解析顺序列出 from → to；每行保留 file:line，用来核对故事，不再渲染嵌套树。"));
  const list = el("div", "chain-evidence-list");
  for (const edge of chain.edges) {
    const from = nodes.get(edge.from);
    const to = nodes.get(edge.to);
    if (!from || !to) continue;
    const row = el("div", "chain-evidence-row");
    const kind = el("span", "chain-evidence-kind", CHAIN_EDGE[edge.kind] || edge.kind);
    const path = el("span", "chain-evidence-path", `${from.label} → ${to.label}`);
    const location = storyLocation(edge.evidence);
    const source = location
      ? sourceButton(location.file, location.line, `${location.file.split("/").pop()}:${location.line}`)
      : el("span", "chain-evidence-file", edge.evidence);
    row.append(kind, path, source);
    if (edge.confidence < 0.8) row.append(badge(`${Math.round(edge.confidence * 100)}%`, "amber"));
    list.append(row);
  }
  details.append(list);
  return details;
}

const STORY_PHASE: Record<string, string> = {
  request: "请求",
  process: "处理",
  data: "数据",
  effect: "副作用",
  risk: "风险",
  response: "返回",
};

function storyLocation(evidence: string): { file: string; line: number } | null {
  const location = evidence.split(" · ")[0] || "";
  const split = location.lastIndexOf(":");
  if (split <= 0) return null;
  const line = Number(location.slice(split + 1));
  return Number.isFinite(line) ? { file: location.slice(0, split), line } : null;
}

function renderChainStory(story: Story): HTMLElement {
  const box = el("section", "story");
  const head = el("div", "story-head");
  const title = el("div", "");
  title.append(el("div", "story-title", "业务故事"));
  const summary = el("div", "story-summary");
  summary.append(
    badge(`${story.summary.steps} 步`, "blue"),
    badge(`读 ${story.summary.read_tables} 表`, story.summary.read_tables ? "green" : ""),
    badge(`写 ${story.summary.write_tables} 表`, story.summary.write_tables ? "amber" : ""),
    badge(`缓存 ${story.summary.caches}`, story.summary.caches ? "blue" : ""),
    badge(`外部 ${story.summary.externals}`, story.summary.externals ? "amber" : ""),
  );
  if (story.summary.unresolved) summary.append(badge(`${story.summary.unresolved} 风险`, "red"));
  head.append(title, summary);
  box.append(head);

  const list = el("div", "story-stages");
  for (const stage of story.stages) {
    const row = el("div", `story-stage phase-${stage.phase}${stage.risk ? " is-risk" : ""}`);
    const index = el("div", "story-index", String(stage.index).padStart(2, "0"));
    const body = el("div", "story-body");
    const top = el("div", "story-stage-top");
    top.append(
      el("span", "story-phase", STORY_PHASE[stage.phase] || stage.phase),
      el("strong", "story-stage-title", stage.title),
    );
    body.append(top);
    body.append(el("div", "story-stage-detail", stage.detail));
    if (stage.params?.length || stage.returns) {
      body.append(el("div", "story-signature",
        `(${stage.params?.join(", ") || ""})${stage.returns ? ` → ${stage.returns}` : ""}`));
    }
    if (stage.branches?.length) {
      const branches = el("div", "story-branches");
      for (const branch of stage.branches.slice(0, 6)) {
        const row = el("button", "story-branch");
        row.type = "button";
        row.title = `第 ${branch.line} 行`;
        row.append(
          el("span", `story-branch-kind branch-${branch.kind}`, branch.kind),
          el("span", "story-branch-text", branch.text),
        );
        const location = storyLocation(stage.evidence);
        if (location) row.onclick = () => openSource(location.file, branch.line);
        branches.append(row);
      }
      body.append(branches);
    }
    const foot = el("div", "story-stage-foot");
    const location = storyLocation(stage.evidence);
    if (location) {
      const link = el("button", "story-src", `${location.file.split("/").pop()}:${location.line}`);
      link.type = "button";
      link.title = stage.evidence;
      link.onclick = () => openSource(location.file, location.line);
      foot.append(link);
    }
    if (stage.risk) foot.append(badge("未解析", "red"));
    else if (stage.confidence < 0.8) foot.append(badge(`置信 ${Math.round(stage.confidence * 100)}%`, "amber"));
    body.append(foot);
    row.append(index, body);
    list.append(row);
  }
  box.append(list);
  return box;
}

/* ---------- codebase brief ---------- */

async function loadBrief() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const brief = await api<Brief>(`/api/repositories/${repoId}/brief`);
    if (state.activeRepoId !== repoId) return;
    state.brief = brief;
    renderBrief();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#brief-domains").replaceChildren(el("div", "error-box", `工程导读加载失败：${error.message}`));
    $("#brief-count").textContent = "";
  }
}


async function loadCatalog(force = false) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  if (state.catalog && !force) {
    renderCatalog();
    return;
  }
  if (state.catalogPromise) return state.catalogPromise;
  state.catalogLoading = true;
  // 实时刷新时保留当前列表，避免每次文件变化都闪成 loading 像整页刷新。
  if (!state.catalog) {
    $("#catalog-list").replaceChildren(el("div", "loading", "正在从入口注解归纳功能模块…"));
  }
  state.catalogPromise = (async () => {
    try {
      const data = await api<FeatureCatalog>(`/api/repositories/${repoId}/features`);
      if (state.activeRepoId !== repoId) return;
      state.catalog = data;
      renderCatalog();
      renderMapModules();
      if (state.overview) renderMetrics(state.overview);
    } catch (error: any) {
      if (state.activeRepoId !== repoId) return;
      $("#catalog-list").replaceChildren(el("div", "error-box", `功能模块加载失败：${error.message}`));
      $("#catalog-count").textContent = "";
    } finally {
      state.catalogLoading = false;
      state.catalogPromise = null;
    }
  })();
  return state.catalogPromise;
}

let catalogObserver: IntersectionObserver | null = null;

function renderCatalog() {
  const catalog = state.catalog;
  const list = $("#catalog-list");
  if (!catalog || !list) {
    if (list) list.replaceChildren(el("div", "loading", "正在加载业务功能…"));
    return;
  }
  const query = ($("#catalog-search").value || "").trim().toLowerCase();
  const modules = catalog.modules.filter((module) => {
    if (!query) return true;
    return `${module.name} ${module.technical_name || ""} ${module.description || ""} ${module.sample_path || ""}`
      .toLowerCase()
      .includes(query);
  });
  const categoryCount = (category: string) => catalog.modules.filter((module) => module.category === category).length;
  $("#catalog-count").textContent = `${catalog.modules.length} 个功能分组 · ${catalog.entries} 个接口`;
  $("#catalog-count").title = `业务功能 ${categoryCount("business")} · 后台管理 ${categoryCount("admin")} · 技术入口 ${categoryCount("technical")}；代码模块不是这个数字。`;
  list.replaceChildren();
  if (!modules.length) {
    list.append(el("div", "empty", query ? "没有匹配的业务功能。" : "这个仓库没有识别到 HTTP 入口。"));
    return;
  }
  catalogObserver?.disconnect();
  catalogObserver = null;
  if ("IntersectionObserver" in window) {
    catalogObserver = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        const card = entry.target as HTMLElement;
        catalogObserver?.unobserve(card);
        const id = card.dataset.featureId;
        if (id) void loadModuleArtifacts(id, card);
      }
    }, { root: list.parentElement, rootMargin: "160px" });
  }
  let lastCategory = "";
  const categoryLabel: Record<string, string> = { business: "业务功能", admin: "后台管理", technical: "技术入口" };
  const categoryHint: Record<string, string> = {
    business: "能对上业务动作的入口",
    admin: "后台 CRUD 与系统配置",
    technical: "暂未确认业务名，保留 Controller 名",
  };
  for (const module of modules) {
    if (module.category !== lastCategory) {
      lastCategory = module.category;
      const sectionCount = modules.filter((item) => item.category === module.category).length;
      const header = el("div", `catalog-section-head ${module.category}`);
      header.append(
        el("b", "", categoryLabel[module.category] || "其他入口"),
        el("span", "", `${sectionCount} 个 · ${categoryHint[module.category] || ""}`),
      );
      list.append(header);
    }
    const card = el("article", "catalog-module");
    card.dataset.featureId = module.id;
    card.tabIndex = 0;
    card.classList.toggle("active", module.id === state.activeFeature);
    card.setAttribute("aria-label", `${module.name}，${module.entries} 个接口`);
    const top = el("div", "catalog-module-top");
    const name = el("span", "catalog-module-name", module.name);
    const actions = el("span", "catalog-module-actions");
    actions.append(el("span", "catalog-module-count", `${module.entries} 接口`));
    const rename = el("button", "catalog-rename", "重命名");
    rename.type = "button";
    rename.title = "给这个业务功能起一个团队能理解的名字";
    rename.addEventListener("click", (event) => {
      event.stopPropagation();
      void renameFeature(module);
    });
    actions.append(rename);
    top.append(name, actions);
    card.append(top);
    if (module.technical_name && module.technical_name !== module.name) {
      card.append(el("div", "catalog-module-technical", module.technical_name));
    }
    if (module.description) card.append(el("div", "catalog-module-goal", module.description));
    const entry = el("div", "catalog-module-entry");
    entry.append(
      el("span", `http-method method-${(module.sample_method || "get").toLowerCase()}`, module.sample_method || "HTTP"),
      el("code", "catalog-module-path", module.sample_path || ""),
    );
    card.append(entry);
    const artifacts = el("div", "catalog-artifacts");
    const known = state.moduleArtifacts[module.id]
      || (module.artifacts && (module.artifacts.topics.length || module.artifacts.tables.length || module.artifacts.caches.length || module.artifacts.consumers.length)
        ? module.artifacts
        : undefined);
    artifacts.append(renderArtifactChips(known));
    card.append(artifacts);
    card.addEventListener("click", () => void openFeature(module.id));
    card.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        void openFeature(module.id);
      }
    });
    list.append(card);
    catalogObserver?.observe(card);
  }
  const eager = Array.from(list.querySelectorAll(".catalog-module")).slice(0, 8) as HTMLElement[];
  setTimeout(() => {
    for (const card of eager) {
      const id = card.dataset.featureId;
      if (id) void loadModuleArtifacts(id, card);
    }
    const active = list.querySelector(".catalog-module.active") as HTMLElement | null;
    const activeId = active?.dataset.featureId;
    if (active && activeId) void loadModuleArtifacts(activeId, active);
  }, 30);
}

function renderArtifactChips(artifacts: ModuleArtifacts | undefined): HTMLElement {
  const box = el("div", "artifact-chips");
  if (!artifacts) {
    box.append(el("span", "artifact-empty", "正在识别 MQ / 表 / 缓存…"));
    return box;
  }
  const add = (label: string, values: string[], tone: string) => {
    for (const value of values.slice(0, 2)) {
      const chip = el("span", `artifact-chip ${tone}`, `${label} ${value}`);
      chip.title = value;
      box.append(chip);
    }
  };
  add("MQ", artifacts.topics, "artifact-mq");
  add("表", artifacts.tables, "artifact-db");
  add("缓存", artifacts.caches, "artifact-cache");
  add("消费者", artifacts.consumers, "artifact-consumer");
  if (!box.childElementCount) box.append(el("span", "artifact-empty", "未识别到 MQ / 表 / 缓存"));
  return box;
}

async function loadModuleArtifacts(id: string, card: HTMLElement) {
  if (state.moduleArtifacts[id] || state.artifactLoading.has(id) || !state.activeRepoId) return;
  state.artifactLoading.add(id);
  try {
    const artifacts = await api<ModuleArtifacts>(
      `/api/repositories/${state.activeRepoId}/features/artifacts?name=${encodeURIComponent(id)}`,
    );
    state.moduleArtifacts[id] = artifacts;
    const host = card.querySelector(".catalog-artifacts");
    if (host && card.isConnected) host.replaceChildren(renderArtifactChips(artifacts));
  } catch {
    const host = card.querySelector(".catalog-artifacts");
    if (host) host.replaceChildren(el("span", "artifact-empty", "摘要暂不可用"));
  } finally {
    state.artifactLoading.delete(id);
  }
}

async function renameFeature(module: FeatureModule) {
  if (!state.activeRepoId) return;
  const next = window.prompt("业务功能名称（会写入本地数据库）", module.name)?.trim();
  if (!next || next === module.name) return;
  try {
    await api(`/api/repositories/${state.activeRepoId}/features/alias`, {
      method: "PUT",
      body: JSON.stringify({ key: module.id, name: next }),
    });
    module.name = next;
    module.naming_source = "alias";
    if (state.catalogDetail?.id === module.id) {
      state.catalogDetail.name = next;
      renderCatalogDetail();
    }
    renderCatalog();
    toast(`已重命名为「${next}」`);
  } catch (error: any) {
    toast(error.message || "重命名失败", true);
  }
}

async function openFeature(requested: string) {
  if (!state.activeRepoId) return;
  if (!state.catalog) await loadCatalog();
  const module = state.catalog?.modules.find((item) => {
    const technical = (item.technical_name || "").split(" · ");
    return item.id === requested || item.name === requested || technical.includes(requested);
  });
  const id = module?.id || requested;
  state.activeFeature = id;
  state.catalogDetail = null;
  const params = new URLSearchParams(location.search);
  params.set("repo", String(state.activeRepoId));
  params.set("feature", id);
  params.delete("entry");
  history.replaceState(null, "", `?${params.toString()}${location.hash}`);
  renderCatalog();
  showView("catalog");
  await loadFeature(id);
}

async function loadFeature(name: string, silent = false) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  state.catalogLoading = true;
  $("#catalog-detail").classList.remove("catalog-empty");
  if (!silent) {
    $("#catalog-detail").replaceChildren(el("div", "loading", `正在读取「${name}」的接口契约…`));
  }
  try {
    const data = await api<FeatureDetail>(
      `/api/repositories/${repoId}/feature?name=${encodeURIComponent(name)}`,
    );
    if (state.activeRepoId !== repoId || state.activeFeature !== name) return;
    state.catalogDetail = data;
    renderCatalogDetail();
  } catch (error) {
    if (state.activeRepoId !== repoId || state.activeFeature !== name) return;
    $("#catalog-detail").replaceChildren(el("div", "error-box", `接口契约加载失败：${error.message}`));
  } finally {
    state.catalogLoading = false;
  }
}

function renderCatalogDetail() {
  const host = $("#catalog-detail");
  if (!host) return;
  if (!state.activeFeature) {
    host.classList.add("catalog-empty");
    host.replaceChildren(
      el("div", "catalog-empty-mark", "❖"),
      el("b", "", "选择左侧功能模块"),
      el("p", "", "先读一条从请求入口到数据库/缓存的主流程；需要追代码时再展开方法与拓扑。"),
    );
    return;
  }
  const detail = state.catalogDetail;
  if (!detail || detail.id !== state.activeFeature) {
    host.replaceChildren(el("div", "loading", "正在读取接口契约…"));
    return;
  }
  host.classList.remove("catalog-empty");
  host.replaceChildren();
  const head = el("div", "catalog-detail-head");
  const identity = el("div", "catalog-detail-identity");
  identity.append(
    el("h3", "catalog-detail-title", detail.name),
    el("div", "catalog-detail-meta", `${detail.technical_name} · ${detail.entries.length} 个接口 · 点击接口可跳到完整调用链`),
  );
  head.append(identity);
  host.append(head);
  if (!detail.entries.length) {
    host.append(el("div", "empty", "这个模块没有可展示的接口。"));
    return;
  }
  const list = el("div", "api-list");
  const primary = detail.entries.find((contract) =>
    contract.main_flow?.steps?.some((step) => step.role === "mq"),
  ) || detail.entries.find((contract) => ["POST", "PUT", "PATCH", "DELETE"].includes(contract.entry.http_method))
    || detail.entries[0];
  const rest = detail.entries.filter((contract) => contract !== primary);
  const primaryWrap = el("div", "primary-api");
  primaryWrap.append(el("div", "primary-api-label", "主入口 · 默认流程"), renderApiContract(primary));
  list.append(primaryWrap);
  if (rest.length) {
    const more = el("details", "api-rest");
    const summary = el("summary", "api-rest-summary");
    const text = el("span", "");
    text.append(el("b", "", `其他 ${rest.length} 个接口`), el("span", "api-rest-hint", "按需展开，避免一次铺满主流程"));
    summary.append(text, el("span", "api-rest-toggle", "展开"));
    const restList = el("div", "api-list api-list-rest");
    restList.append(el("div", "loading", "展开后加载其余接口的流程与证据…"));
    let restRendered = false;
    more.append(summary, restList);
    more.addEventListener("toggle", () => {
      const toggle = summary.querySelector(".api-rest-toggle");
      if (toggle) toggle.textContent = more.open ? "收起" : "展开";
      if (more.open && !restRendered) {
        restRendered = true;
        restList.replaceChildren();
        rest.forEach((contract) => restList.append(renderApiContract(contract)));
      }
    });
    list.append(more);
  }
  host.append(list);
}

const CONTRACT_FLOW_KIND: Record<string, string> = {
  http_entry: "请求入口",
  business: "业务层",
  data_access: "数据访问",
  table: "MySQL 表",
  cache: "Redis",
  external: "外部系统",
  mq_producer: "消息生产",
  mq_consumer: "消费者",
  consumer_gap: "消费者未解析",
  unresolved: "未解析",
};

const CONTRACT_FLOW_ORDER: Record<string, number> = {
  http_entry: 0,
  business: 10,
  mq_producer: 20,
  mq_consumer: 21,
  data_access: 30,
  table: 40,
  cache: 41,
  external: 42,
  consumer_gap: 90,
  unresolved: 91,
};

interface ContractFlowBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

function contractFlowLabel(node: ContractFlowNode): string {
  return CONTRACT_FLOW_KIND[node.kind] || node.kind;
}

function layoutContractFlow(flow: ContractFlowGraph): {
  boxes: Map<string, ContractFlowBox>;
  width: number;
  height: number;
  depths: Map<string, number>;
} {
  const nodes = new Map(flow.nodes.map((node) => [node.id, node]));
  const outgoing = new Map<string, ContractFlowEdge[]>();
  const incoming = new Map<string, ContractFlowEdge[]>();
  for (const edge of flow.edges) {
    if (!nodes.has(edge.from) || !nodes.has(edge.to)) continue;
    if (!outgoing.has(edge.from)) outgoing.set(edge.from, []);
    if (!incoming.has(edge.to)) incoming.set(edge.to, []);
    outgoing.get(edge.from)!.push(edge);
    incoming.get(edge.to)!.push(edge);
  }
  const depths = new Map<string, number>();
  const root = flow.nodes.find((node) => node.kind === "http_entry") ||
    flow.nodes.find((node) => !(incoming.get(node.id)?.length)) ||
    flow.nodes[0];
  if (root) {
    depths.set(root.id, 0);
    const queue = [root.id];
    while (queue.length) {
      const current = queue.shift()!;
      const next = (depths.get(current) || 0) + 1;
      for (const edge of outgoing.get(current) || []) {
        if (depths.has(edge.to)) continue;
        depths.set(edge.to, next);
        queue.push(edge.to);
      }
    }
  }
  for (const node of flow.nodes) {
    if (!depths.has(node.id)) depths.set(node.id, 0);
  }
  const groups = new Map<number, ContractFlowNode[]>();
  for (const node of flow.nodes) {
    const depth = depths.get(node.id) || 0;
    if (!groups.has(depth)) groups.set(depth, []);
    groups.get(depth)!.push(node);
  }
  for (const group of groups.values()) {
    group.sort((left, right) =>
      (CONTRACT_FLOW_ORDER[left.kind] ?? 50) - (CONTRACT_FLOW_ORDER[right.kind] ?? 50) ||
      left.label.localeCompare(right.label, "zh-CN"));
  }
  const nodeW = 174;
  const nodeH = 42;
  const gapX = 34;
  const gapY = 8;
  const pad = 12;
  const boxes = new Map<string, ContractFlowBox>();
  let width = pad * 2 + nodeW;
  let height = pad * 2 + nodeH;
  for (const [depth, group] of [...groups.entries()].sort((left, right) => left[0] - right[0])) {
    const x = pad + depth * (nodeW + gapX);
    let y = pad;
    for (const node of group) {
      boxes.set(node.id, { x, y, w: nodeW, h: nodeH });
      y += nodeH + gapY;
    }
    width = Math.max(width, x + nodeW + pad);
    height = Math.max(height, y + pad - gapY);
  }
  return { boxes, width, height, depths };
}

const CFG_KIND_LABEL: Record<string, string> = {
  start: "开始",
  end: "结束",
  decision: "判断",
  loop: "循环",
  switch: "分支",
  process: "处理",
  call: "调用",
  return: "返回",
  throw: "异常",
  join: "汇合",
  break: "break",
  continue: "continue",
  mapper: "Mapper",
  table: "表",
  external: "外部",
};

const CFG_KIND_ORDER: Record<string, number> = {
  start: 0,
  process: 10,
  call: 11,
  decision: 20,
  loop: 21,
  switch: 22,
  return: 30,
  throw: 31,
  mapper: 40,
  table: 41,
  external: 42,
  join: 90,
};

function cfgShape(kind: string): string {
  if (kind === "start" || kind === "end") return "start";
  if (kind === "decision" || kind === "loop" || kind === "switch") return "decision";
  if (kind === "join") return "join";
  if (kind === "return" || kind === "throw") return "return";
  if (kind === "mapper") return "mapper";
  if (kind === "table") return "table";
  if (kind === "external") return "external";
  return "process";
}

function layoutCfg(cfg: CfgGraph): {
  boxes: Map<string, { x: number; y: number; w: number; h: number }>;
  width: number;
  height: number;
  ranks: Map<string, number>;
} {
  const ids = new Set(cfg.nodes.map((node) => node.id));
  const start = cfg.nodes.find((node) => node.kind === "start") || cfg.nodes[0];
  const ranks = new Map<string, number>();
  if (start) ranks.set(start.id, 0);
  for (let pass = 0; pass < cfg.nodes.length; pass += 1) {
    for (const edge of cfg.edges) {
      if (edge.kind === "loop" || edge.kind === "continue") continue;
      if (!ids.has(edge.from) || !ids.has(edge.to)) continue;
      if (!ranks.has(edge.from)) continue;
      const next = (ranks.get(edge.from) || 0) + 1;
      if (!ranks.has(edge.to) || (ranks.get(edge.to) || 0) < next) {
        ranks.set(edge.to, next);
      }
    }
  }
  for (const node of cfg.nodes) {
    if (!ranks.has(node.id)) ranks.set(node.id, 0);
  }
  const groups = new Map<number, CfgNode[]>();
  for (const node of cfg.nodes) {
    const rank = ranks.get(node.id) || 0;
    if (!groups.has(rank)) groups.set(rank, []);
    groups.get(rank)!.push(node);
  }
  for (const group of groups.values()) {
    group.sort((left, right) =>
      (CFG_KIND_ORDER[left.kind] ?? 50) - (CFG_KIND_ORDER[right.kind] ?? 50) ||
      left.id.localeCompare(right.id));
  }
  const gapX = 24;
  const gapY = 34;
  const pad = 14;
  const size = (node: CfgNode) => {
    switch (cfgShape(node.kind)) {
      case "start": return { w: 152, h: 36 };
      case "decision": return { w: 178, h: 72 };
      case "join": return { w: 112, h: 30 };
      case "return": return { w: 174, h: 38 };
      case "mapper": return { w: 196, h: 44 };
      case "table": return { w: 136, h: 38 };
      case "external": return { w: 190, h: 42 };
      default: return { w: 182, h: 44 };
    }
  };
  let maxWidth = 0;
  const rowWidth = new Map<number, number>();
  for (const [rank, group] of groups) {
    const width = group.reduce((total, node) => total + size(node).w, 0) + gapX * Math.max(0, group.length - 1);
    rowWidth.set(rank, width);
    maxWidth = Math.max(maxWidth, width);
  }
  const boxes = new Map<string, { x: number; y: number; w: number; h: number }>();
  let y = pad;
  for (const rank of [...groups.keys()].sort((a, b) => a - b)) {
    const group = groups.get(rank)!;
    let rowHeight = 0;
    for (const node of group) rowHeight = Math.max(rowHeight, size(node).h);
    let x = pad + (maxWidth - (rowWidth.get(rank) || 0)) / 2;
    for (const node of group) {
      const nodeSize = size(node);
      boxes.set(node.id, { x, y: y + (rowHeight - nodeSize.h) / 2, ...nodeSize });
      x += nodeSize.w + gapX;
    }
    y += rowHeight + gapY;
  }
  return { boxes, width: maxWidth + pad * 2, height: y + pad - gapY, ranks };
}

let cfgGraphSeq = 0;

function renderCfgBody(cfg: CfgGraph): HTMLElement {
  const layout = layoutCfg(cfg);
  const shell = el("div", "contract-cfg-shell");
  const zoomBar = el("div", "contract-cfg-zoom");
  const body = el("div", "contract-cfg-viewport");
  const stage = el("div", "contract-cfg-stage");
  stage.style.width = `${layout.width}px`;
  stage.style.height = `${layout.height}px`;
  let scale = 1;
  const zoomLabel = el("span", "contract-cfg-zoom-label", "100%");
  const applyZoom = () => {
    scale = Math.min(1.6, Math.max(0.2, scale));
    stage.style.setProperty("zoom", String(scale));
    zoomLabel.textContent = `${Math.round(scale * 100)}%`;
  };
  const zoomOut = el("button", "contract-cfg-zoom-btn", "−");
  const zoomIn = el("button", "contract-cfg-zoom-btn", "+");
  const fit = el("button", "contract-cfg-zoom-btn wide", "适配");
  const reset = el("button", "contract-cfg-zoom-btn wide", "1:1");
  for (const button of [zoomOut, zoomIn, fit, reset]) button.type = "button";
  zoomOut.title = "缩小";
  zoomIn.title = "放大";
  fit.title = "缩放到画布宽度";
  reset.title = "恢复 100%";
  zoomOut.onclick = () => { scale -= 0.1; applyZoom(); };
  zoomIn.onclick = () => { scale += 0.1; applyZoom(); };
  fit.onclick = () => {
    const available = Math.max(160, body.clientWidth - 4);
    scale = Math.min(1, available / layout.width);
    applyZoom();
  };
  reset.onclick = () => { scale = 1; applyZoom(); };
  zoomBar.append(zoomOut, zoomLabel, zoomIn, fit, reset);
  shell.append(zoomBar, body);
  const seq = ++cfgGraphSeq;
  const svg = svgEl("svg", "contract-cfg-edges");
  svg.setAttribute("width", String(layout.width));
  svg.setAttribute("height", String(layout.height));
  svg.setAttribute("viewBox", `0 0 ${layout.width} ${layout.height}`);
  svg.setAttribute("aria-hidden", "true");
  const defs = svgEl("defs");
  const marker = svgEl("marker");
  marker.id = `cfg-arrow-${seq}`;
  marker.setAttribute("markerWidth", "7");
  marker.setAttribute("markerHeight", "7");
  marker.setAttribute("refX", "6");
  marker.setAttribute("refY", "3.5");
  marker.setAttribute("orient", "auto");
  const arrow = svgEl("path");
  arrow.setAttribute("d", "M0,0 L7,3.5 L0,7 z");
  arrow.setAttribute("fill", "#9fb5ab");
  marker.append(arrow);
  defs.append(marker);
  svg.append(defs);

  for (const edge of cfg.edges) {
    const from = layout.boxes.get(edge.from);
    const to = layout.boxes.get(edge.to);
    if (!from || !to) continue;
    const isBack = edge.kind === "loop" || edge.kind === "continue" || to.y <= from.y;
    let path: SVGPathElement;
    if (isBack) {
      const x1 = from.x + from.w;
      const y1 = from.y + from.h / 2;
      const x2 = to.x + to.w;
      const y2 = to.y + to.h / 2;
      const right = Math.max(x1, x2) + 28;
      path = svgEl("path", `contract-cfg-edge kind-${edge.kind}`);
      path.setAttribute("d", `M ${x1} ${y1} C ${right} ${y1}, ${right} ${y2}, ${x2} ${y2}`);
    } else {
      const x1 = from.x + from.w / 2;
      const y1 = from.y + from.h;
      const x2 = to.x + to.w / 2;
      const y2 = to.y;
      path = svgEl("path", `contract-cfg-edge kind-${edge.kind}`);
      if (Math.abs(x1 - x2) < 2) {
        path.setAttribute("d", `M ${x1} ${y1} L ${x2} ${y2}`);
      } else {
        const mid = y1 + (y2 - y1) / 2;
        path.setAttribute("d", `M ${x1} ${y1} C ${x1} ${mid}, ${x2} ${mid}, ${x2} ${y2}`);
      }
    }
    path.setAttribute("marker-end", `url(#cfg-arrow-${seq})`);
    const tip = svgEl("title");
    tip.textContent = edge.kind;
    path.append(tip);
    svg.append(path);
    if (edge.label) {
      const label = svgEl("text", `contract-cfg-edge-label kind-${edge.kind}`);
      label.setAttribute("x", String((from.x + from.w / 2 + to.x + to.w / 2) / 2 + 4));
      label.setAttribute("y", String((from.y + from.h / 2 + to.y + to.h / 2) / 2));
      label.textContent = edge.label;
      svg.append(label);
    }
  }
  stage.append(svg);

  for (const node of cfg.nodes) {
    const box = layout.boxes.get(node.id);
    if (!box) continue;
    const depth = Math.min(node.depth || 0, 3);
    const button = el(
      "button",
      `contract-cfg-node shape-${cfgShape(node.kind)} kind-${node.kind} depth-${depth}`,
    );
    button.type = "button";
    button.style.left = `${box.x}px`;
    button.style.top = `${box.y}px`;
    button.style.width = `${box.w}px`;
    button.style.height = `${box.h}px`;
    const owner = node.owner || `${cfg.class}#${cfg.method}`;
    const sourceFile = node.file || cfg.file;
    button.title = `${CFG_KIND_LABEL[node.kind] || node.kind} · ${node.label}\n${owner}\n${node.detail || ""}\n${sourceFile}:${node.line}`;
    button.append(
      el("span", "contract-cfg-kind", CFG_KIND_LABEL[node.kind] || node.kind),
      el("span", "contract-cfg-label", node.label || "—"),
    );
    if (node.kind !== "start" && node.kind !== "end" && node.kind !== "join") {
      button.onclick = () => {
        if (sourceFile) void openSource(sourceFile, node.line, state.activeRepoId);
      };
    } else {
      button.disabled = true;
    }
    stage.append(button);
  }
  body.append(stage);
  return shell;
}

function cfgStats(cfg: CfgGraph): string {
  const decisions = cfg.nodes.filter((node) => node.kind === "decision").length;
  const loops = cfg.nodes.filter((node) => node.kind === "loop").length;
  const owners = new Set(cfg.nodes.map((node) => node.owner).filter(Boolean)).size;
  const parts = [`${cfg.nodes.length} 节点`, `${decisions} 判断`, `${loops} 循环`];
  if (owners > 1) parts.unshift(`${owners} 个方法`);
  if (cfg.truncated) parts.push("深层调用保留");
  return parts.join(" · ");
}

function renderContractCfg(contract: ApiContract): HTMLElement {
  const section = el("section", "contract-cfg");
  const feature = contract.feature_flow;
  let method = contract.flowchart;
  let mode: "feature" | "method" = feature.nodes.length ? "feature" : "method";

  const head = el("div", "contract-cfg-head");
  const title = el("div", "contract-cfg-title");
  const heading = el("h4", "", "功能流程图");
  const meta = el("span", "", "");
  title.append(heading, meta);

  const controls = el("div", "contract-cfg-controls");
  const tabs = el("div", "contract-cfg-tabs");
  const featureTab = el("button", "contract-cfg-tab", "功能大图");
  const methodTab = el("button", "contract-cfg-tab", "单方法");
  featureTab.type = "button";
  methodTab.type = "button";
  featureTab.title = "从 Controller 入口展开 Service、Mapper";
  methodTab.title = "查看单个方法的控制流";
  tabs.append(featureTab, methodTab);

  const select = el("select", "contract-cfg-method");
  select.setAttribute("aria-label", "选择要查看控制流的方法");
  for (const item of contract.flowchart_methods) {
    const option = el("option", "", `${item.label} · L${item.line}`);
    option.value = `${item.class_fqn}\u0000${item.method}`;
    if (item.class_fqn === method.class && item.method === method.method) option.selected = true;
    select.append(option);
  }
  controls.append(tabs, select);
  head.append(title, controls);
  section.append(head);

  const body = el("div", "contract-cfg-body");
  section.append(body);
  const legend = el("div", "contract-cfg-legend");
  legend.append(
    el("span", "contract-cfg-legend-item shape-decision", "菱形：判断 / 循环"),
    el("span", "contract-cfg-legend-item shape-process", "矩形：处理 / 调用"),
    el("span", "contract-cfg-legend-item shape-start", "圆角：开始 / 进入 / 返回"),
    el("span", "contract-cfg-legend-item shape-mapper", "Mapper"),
    el("span", "contract-cfg-legend-item shape-table", "数据库表"),
  );
  section.append(legend);

  const activeCfg = () => (mode === "feature" ? feature : method);

  const paint = () => {
    const cfg = activeCfg();
    const isFeature = mode === "feature";
    heading.textContent = isFeature ? "功能流程图" : "方法控制流";
    featureTab.classList.toggle("active", isFeature);
    methodTab.classList.toggle("active", !isFeature);
    featureTab.disabled = !feature.nodes.length;
    select.hidden = isFeature || !contract.flowchart_methods.length;
    if (isFeature) {
      meta.textContent = `Controller→Service→Mapper · ${cfg.class.split(".").pop()}.${cfg.method} 入口 · ${cfgStats(cfg)}`;
    } else {
      meta.textContent = `${cfg.class}.${cfg.method} · ${cfgStats(cfg)}`;
      const selected = `${cfg.class}\u0000${cfg.method}`;
      if ([...select.options].some((option) => option.value === selected)) select.value = selected;
    }
    body.replaceChildren();
    if (!cfg.nodes.length) {
      body.append(el("div", "contract-empty", "没有生成控制流。"));
      return;
    }
    body.append(renderCfgBody(cfg));
    if (cfg.truncated) {
      body.append(
        el("div", "contract-cfg-note", "较深的 Service 调用保留为调用节点，避免节点爆炸；可切到“单方法”继续查看。"),
      );
    }
  };

  featureTab.onclick = () => {
    mode = "feature";
    paint();
  };
  methodTab.onclick = () => {
    mode = "method";
    paint();
  };
  select.onchange = async () => {
    const [className, methodName] = select.value.split("\u0000");
    const query = new URLSearchParams({ class: className, method: methodName });
    select.disabled = true;
    try {
      const next = await api<CfgGraph>(`/api/repositories/${state.activeRepoId}/cfg?${query}`);
      contract.flowchart = next;
      method = next;
      methodTab.click();
    } catch (error) {
      toast(error instanceof Error ? error.message : "控制流读取失败", true);
    } finally {
      select.disabled = false;
    }
  };

  paint();
  return section;
}

function renderContractFlow(contract: ApiContract): HTMLElement {
  const flow = contract.flow;
  const section = el("section", "contract-flow");
  const head = el("div", "contract-flow-head");
  const title = el("div", "contract-flow-title");
  title.append(
    el("h4", "", "调用关系图"),
    el("span", "", `接口/方法拓扑 · ${flow.nodes.length} 个节点 · ${flow.edges.length} 条关系；判断与循环见上方控制流`),
  );
  const openFull = el("button", "btn btn-small", "在链路页打开");
  openFull.type = "button";
  openFull.onclick = () => {
    void selectEntry(contract.entry.id).then(() => showView("chains"));
  };
  head.append(title, openFull);
  section.append(head);

  if (!flow.nodes.length) {
    section.append(el("div", "contract-empty", "没有生成可绘制的流程图。"));
    return section;
  }
  const layout = layoutContractFlow(flow);
  const viewport = el("div", "contract-flow-viewport");
  const stage = el("div", "contract-flow-stage");
  stage.style.width = `${layout.width}px`;
  stage.style.height = `${layout.height}px`;
  const svg = svgEl("svg", "contract-flow-edges");
  svg.setAttribute("width", String(layout.width));
  svg.setAttribute("height", String(layout.height));
  svg.setAttribute("viewBox", `0 0 ${layout.width} ${layout.height}`);
  svg.setAttribute("aria-hidden", "true");
  const defs = svgEl("defs");
  const markerId = `contract-flow-arrow-${flow.entry_id.replace(/[^a-zA-Z0-9_-]/g, "").slice(-28)}`;
  const marker = svgEl("marker");
  marker.id = markerId;
  marker.setAttribute("markerWidth", "7");
  marker.setAttribute("markerHeight", "7");
  marker.setAttribute("refX", "6");
  marker.setAttribute("refY", "3.5");
  marker.setAttribute("orient", "auto");
  const arrow = svgEl("path");
  arrow.setAttribute("d", "M0,0 L7,3.5 L0,7 z");
  arrow.setAttribute("fill", "#b8c6c1");
  marker.append(arrow);
  defs.append(marker);
  svg.append(defs);

  for (const edge of flow.edges) {
    const from = layout.boxes.get(edge.from);
    const to = layout.boxes.get(edge.to);
    if (!from || !to) continue;
    const x1 = from.x + from.w;
    const y1 = from.y + from.h / 2;
    const x2 = to.x;
    const y2 = to.y + to.h / 2;
    const path = svgEl("path", `contract-flow-edge certainty-${edge.confidence >= 0.85 ? "confirmed" : edge.confidence >= 0.6 ? "inferred" : "unconfirmed"}`);
    path.setAttribute("d", x2 >= x1
      ? `M ${x1} ${y1} C ${x1 + (x2 - x1) / 2} ${y1}, ${x2 - (x2 - x1) / 2} ${y2}, ${x2} ${y2}`
      : `M ${x1} ${y1} C ${x1 + 24} ${y1}, ${x1 + 24} ${y2}, ${x2} ${y2}`);
    path.setAttribute("marker-end", `url(#${markerId})`);
    const tip = svgEl("title");
    tip.textContent = `${edge.kind} · ${Math.round(edge.confidence * 100)}% · ${edge.evidence}`;
    path.append(tip);
    svg.append(path);
  }
  stage.append(svg);

  const orderedNodes = [...flow.nodes].sort((left, right) => {
    const a = layout.boxes.get(left.id);
    const b = layout.boxes.get(right.id);
    return (a?.x || 0) - (b?.x || 0) || (a?.y || 0) - (b?.y || 0);
  });
  for (const node of orderedNodes) {
    const box = layout.boxes.get(node.id);
    if (!box) continue;
    const button = el("button", `contract-flow-node kind-${node.kind}`);
    button.type = "button";
    button.style.left = `${box.x}px`;
    button.style.top = `${box.y}px`;
    button.style.width = `${box.w}px`;
    button.style.height = `${box.h}px`;
    button.title = `${contractFlowLabel(node)} · ${node.label}\n${node.detail || ""}\n${node.file ? `${node.file}:${node.line}` : "无源码位置"}`;
    if (node.status !== "resolved" || node.kind === "consumer_gap" || node.kind === "unresolved") {
      button.classList.add("is-unresolved");
    }
    button.append(
      el("span", "contract-flow-node-kind", contractFlowLabel(node)),
      el("span", "contract-flow-node-label", node.label),
    );
    if (node.artifacts.topic) {
      button.append(el("span", "contract-flow-node-topic", node.artifacts.topic));
    }
    if (node.file && node.line) {
      button.onclick = () => void openSource(node.file, node.line, node.source_repo_id);
    } else {
      button.disabled = true;
    }
    stage.append(button);
  }
  viewport.append(stage);
  section.append(viewport);

  const legend = el("div", "contract-flow-legend");
  for (const [kind, label] of Object.entries(CONTRACT_FLOW_KIND)) {
    if (!flow.nodes.some((node) => node.kind === kind)) continue;
    legend.append(el("span", `contract-flow-legend-item kind-${kind}`, label));
  }
  section.append(legend);

  const gaps = flow.nodes.filter((node) => node.kind === "consumer_gap");
  if (gaps.length) {
    const link = el("div", "contract-flow-link");
    const hint = el("div", "contract-flow-link-hint");
    hint.append(
      el("b", "", "消费者缺口"),
      el("span", "", `topic ${gaps.map((node) => node.artifacts.topic || "未解析").join(" / ")} 在 Java 仓库内没有监听器；可尝试用 topic 匹配已登记的 Python 服务。`),
    );
    const controls = el("div", "contract-flow-link-controls");
    const select = el("select", "contract-flow-python");
    select.setAttribute("aria-label", "选择 Python 仓库");
    const candidates = state.repos.filter((repo) => repo.id !== state.activeRepoId);
    if (!candidates.length) {
      const option = el("option", "", "先登记 Python 仓库");
      option.value = "";
      select.append(option);
      select.disabled = true;
    } else {
      const option = el("option", "", "选择 Python 仓库…");
      option.value = "";
      select.append(option);
      for (const repo of candidates) {
        const item = el("option", "", `${repo.name} · ${repo.path.split("/").slice(-2).join("/")}`);
        item.value = String(repo.id);
        select.append(item);
      }
    }
    const linkButton = el("button", "btn btn-small", "按 topic 接入");
    linkButton.type = "button";
    linkButton.disabled = !candidates.length;
    linkButton.onclick = async () => {
      if (!select.value) {
        toast("先选择一个 Python 仓库", true);
        return;
      }
      linkButton.disabled = true;
      linkButton.textContent = "匹配中…";
      try {
        const merged = await api<ContractFlowGraph>(
          `/api/repositories/${state.activeRepoId}/flow?entry=${encodeURIComponent(contract.entry.id)}&python_repo=${encodeURIComponent(select.value)}`,
        );
        const linked = merged.nodes.some((node) =>
          node.kind === "mq_consumer" && node.language === "python");
        contract.flow = merged;
        section.replaceWith(renderContractFlow(contract));
        toast(linked ? "已按 topic 接上 Python 消费者" : "没有找到匹配该 topic 的 Python 消费者", !linked);
      } catch (error) {
        linkButton.disabled = false;
        linkButton.textContent = "按 topic 接入";
        toast(error instanceof Error ? error.message : "Python 仓库匹配失败", true);
      }
    };
    const preview = el("div", "contract-flow-python-preview");
    select.onchange = async () => {
      preview.replaceChildren();
      if (!select.value) return;
      preview.append(el("span", "muted", "读取 Python 服务入口…"));
      try {
        const python = await api<ContractFlowGraph>(`/api/repositories/${encodeURIComponent(select.value)}/python-flow`);
        const routes = python.nodes.filter((node) => node.kind === "http_entry");
        const consumers = python.nodes.filter((node) => node.kind === "mq_consumer");
        preview.replaceChildren();
        preview.append(el("b", "", `${python.language || "Python"} · ${routes.length} 个 FastAPI 路由 · ${consumers.length} 个消费者`));
        const routeLine = el("div", "contract-flow-python-routes");
        for (const route of routes.slice(0, 6)) {
          routeLine.append(el("code", "", route.label));
        }
        if (routes.length > 6) routeLine.append(el("span", "muted", `+${routes.length - 6}`));
        if (routeLine.childElementCount) preview.append(routeLine);
        if (consumers.length) {
          preview.append(el("div", "contract-flow-python-consumers",
            consumers.map((consumer) => consumer.label).join(" · ")));
        }
      } catch (error) {
        preview.replaceChildren(el("span", "muted", error instanceof Error ? error.message : "Python 服务读取失败"));
      }
    };
    controls.append(select, linkButton);
    link.append(hint, controls, preview);
    section.append(link);
  }
  return section;
}

function renderApiContract(contract: ApiContract): HTMLElement {
  const entry = contract.entry;
  const card = el("article", "api-card");
  const head = el("div", "api-card-head");
  const route = el("div", "api-route");
  const method = el(
    "span",
    `http-method method-${entry.http_method.toLowerCase()}`,
    entry.http_method,
  );
  route.append(method, el("code", "api-path", entry.path));
  head.append(route);
  const meta = el("div", "api-card-meta");
  meta.append(
    el("span", "", `${entry.controller}.${entry.method}`),
    el("code", "", entry.file),
    el("span", "", `L${entry.line}`),
  );
  if (entry.business_goal) {
    meta.append(el("span", "api-goal", entry.business_goal));
  }
  card.append(head, meta);

  card.append(renderMainFlow(contract));
  card.append(renderContractIo(contract, false));
  card.append(renderDeepDive(contract));

  const footer = el("div", "api-card-foot");
  const chain = el("button", "btn btn-small", "查看完整链路");
  chain.type = "button";
  chain.addEventListener("click", () => {
    void selectEntry(entry.id).then(() => showView("chains"));
  });
  const source = el("button", "btn btn-small", "打开源码");
  source.type = "button";
  source.addEventListener("click", () => void openSource(entry.file, entry.line));
  footer.append(chain, source);
  if (contract.tables.length) {
    footer.append(el("span", "api-foot-note", `表：${contract.tables.join(", ")}`));
  }
  card.append(footer);
  return card;
}

const MAIN_FLOW_ROLE: Record<string, string> = {
  entry: "入口",
  business: "业务",
  mq: "消息",
  consumer: "消费者",
  data: "数据库",
  cache: "缓存",
  external: "外部",
  response: "结束",
};

function renderMainFlow(contract: ApiContract): HTMLElement {
  const section = el("section", "main-flow");
  const head = el("div", "main-flow-head");
  const title = el("div", "");
  title.append(el("h4", "main-flow-title", "这条功能怎么运行"));
  head.append(title, el("span", "main-flow-summary", contract.main_flow?.summary || "主流程待解析"));
  section.append(head);
  const steps = contract.main_flow?.steps || [];
  if (!steps.length) {
    section.append(el("div", "empty", "这条入口还没有可读的主流程；可以展开下方的实现路径和拓扑。"));
    return section;
  }
  section.append(el("p", "main-flow-hint", "先看每一步做什么、输入输出和源码位置；辅助方法、分支和 Mapper 明细默认折叠。"));
  const timeline = el("div", "main-flow-steps");
  steps.forEach((step, index) => {
    const role = MAIN_FLOW_ROLE[step.role] ? step.role : "business";
    const item = el("article", `main-step role-${role}`);
    const rail = el("div", "main-step-rail");
    rail.append(el("span", "main-step-no", String(index + 1).padStart(2, "0")));
    if (index < steps.length - 1) rail.append(el("span", "main-step-line"));
    const body = el("div", "main-step-body");
    const top = el("div", "main-step-top");
    top.append(
      el("span", `main-role role-${role}`, MAIN_FLOW_ROLE[step.role] || step.role),
      el("h5", "main-step-title", step.action || step.title),
    );
    body.append(top);
    if (step.title && step.title !== step.action) body.append(el("div", "main-step-kind", step.title));
    if (step.detail) body.append(el("p", "main-step-detail", step.detail));
    const io = el("div", "main-step-io");
    const input = el("div", "main-io-cell");
    input.append(el("span", "main-io-label", "输入"), el("span", "main-io-value", step.input || "—"));
    const output = el("div", "main-io-cell");
    output.append(el("span", "main-io-label", "输出"), el("span", "main-io-value", step.output || "—"));
    io.append(input, output);
    body.append(io);
    const evidence = el("div", "main-step-source");
    if (step.file) {
      evidence.append(
        el("span", "main-source-label", "源码"),
        flowSourceLink(step.file, step.line, `${shortFile(step.file)}:${step.line}`),
      );
    } else {
      evidence.append(el("span", "main-source-label", "源码"), el("span", "main-source-missing", "未确认"));
    }
    body.append(evidence);
    if (step.children.length) {
      const details = el("details", "main-step-children");
      const summary = el("summary", "", `展开 ${step.children.length} 个方法与证据`);
      const list = el("div", "main-child-list");
      for (const child of step.children) {
        const row = el("div", "main-child");
        const text = el("div", "main-child-text");
        text.append(el("b", "", child.title));
        if (child.detail) text.append(el("span", "", child.detail));
        row.append(text);
        if (child.file) row.append(flowSourceLink(child.file, child.line, `${shortFile(child.file)}:${child.line}`));
        list.append(row);
      }
      details.append(summary, list);
      body.append(details);
    }
    item.append(rail, body);
    timeline.append(item);
  });
  section.append(timeline);
  return section;
}

function shortFile(path: string): string {
  const parts = path.split("/");
  return parts.slice(-2).join("/");
}

function renderDeepDive(contract: ApiContract): HTMLElement {
  const details = el("details", "api-deep");
  const summary = el("summary", "api-deep-summary");
  const left = el("span", "");
  left.append(
    el("b", "", "深入查看"),
    el("span", "api-deep-hint", "实现路径 · 方法控制流 · 功能拓扑"),
  );
  summary.append(left, el("span", "api-deep-toggle", "展开"));
  const body = el("div", "api-deep-body");
  body.append(
    renderImplementation(contract),
    renderContractCfg(contract),
    renderContractFlow(contract),
  );
  details.append(summary, body);
  details.addEventListener("toggle", () => {
    const toggle = summary.querySelector(".api-deep-toggle");
    if (toggle) toggle.textContent = details.open ? "收起" : "展开";
  });
  return details;
}

function renderRequestContract(request: RequestContract): HTMLElement {
  const section = el("section", "contract-section");
  section.append(el("h4", "contract-title", "请求参数"));
  section.append(el("div", "contract-sub", request.content_type));
  if (request.params.length) {
    const table = el("table", "contract-table");
    const head = el("thead");
    const headRow = el("tr");
    for (const title of ["名称", "位置", "类型", "必填", "约束"]) {
      headRow.append(el("th", "", title));
    }
    head.append(headRow);
    const body = el("tbody");
    for (const param of request.params) {
      const row = el("tr");
      row.append(
        el("td", "field-name", param.name),
        el("td", "", locationLabel(param.location)),
        el("td", "field-type", param.ty),
        el("td", "", param.required ? "是" : "否"),
        el("td", "field-notes", param.notes || "—"),
      );
      body.append(row);
    }
    table.append(head, body);
    section.append(table);
  }
  if (request.body) {
    const bodyTitle = el("div", "contract-label", "请求体");
    section.append(bodyTitle);
    section.append(el("code", "contract-type", request.body.ty));
    if (request.body.children.length) {
      section.append(renderSchemaTable(request.body.children));
    } else {
      section.append(el("div", "contract-empty", "请求体是动态对象或未解析出字段。"));
    }
  }
  if (!request.params.length && !request.body) {
    section.append(el("div", "contract-empty", "没有请求参数。"));
  }
  if (request.note) section.append(el("div", "contract-note", request.note));
  return section;
}

function renderResponseContract(response: ResponseContract): HTMLElement {
  const section = el("section", "contract-section");
  section.append(el("h4", "contract-title", "响应体结构"));
  section.append(el("div", "contract-label", "原始返回类型"));
  section.append(el("code", "contract-type", response.raw_type || "—"));
  if (response.data_type) {
    section.append(el("div", "contract-label", "业务数据"));
    section.append(el("code", "contract-type", response.data_type));
  }
  if (response.fields.length) {
    section.append(renderSchemaTable(response.fields));
  } else {
    section.append(el("div", "contract-empty", "没有可展开的返回字段。"));
  }
  if (response.note) section.append(el("div", "contract-note", response.note));
  return section;
}

function renderSchemaTable(nodes: ContractSchema[]): HTMLTableElement {
  const table = el("table", "contract-table schema-table");
  const head = el("thead");
  const headRow = el("tr");
  for (const title of ["字段", "类型", "必填", "约束"]) {
    headRow.append(el("th", "", title));
  }
  head.append(headRow);
  const body = el("tbody");
  appendSchemaRows(body, nodes, 0);
  table.append(head, body);
  return table;
}

function appendSchemaRows(body: HTMLElement, nodes: ContractSchema[], depth: number) {
  if (depth > 3) return;
  for (const node of nodes) {
    const row = el("tr");
    const name = el("td", "field-name");
    name.style.paddingLeft = `${8 + depth * 14}px`;
    if (depth > 0) name.append(el("span", "schema-branch", "└ "));
    name.append(document.createTextNode(node.name || "[]"));
    row.append(
      name,
      el("td", "field-type", node.ty),
      el("td", "", node.required ? "是" : "否"),
      el("td", "field-notes", node.notes || "—"),
    );
    body.append(row);
    if (node.children.length) appendSchemaRows(body, node.children, depth + 1);
  }
}

type ExecRole = "entry" | "business" | "mq" | "consumer" | "data" | "external" | "response" | "unresolved";

const EXEC_ROLE_LABEL: Record<ExecRole, string> = {
  entry: "请求入口",
  business: "业务层",
  mq: "消息队列",
  consumer: "消费者",
  data: "数据访问",
  external: "外部服务",
  response: "返回响应",
  unresolved: "未解析",
};

interface ExecFact {
  label: string;
  value: string;
  tone?: "muted" | "warn" | "good";
}

interface ExecEvidence {
  file: string;
  line: number;
  label: string;
}

function execStepRole(step: ImplementationStep, contract: ApiContract): ExecRole {
  const text = `${step.kind} ${step.title} ${step.detail}`.toLowerCase();
  if (step.kind === "entry" || step.kind === "request") return "entry";
  if (step.kind === "response") return "response";
  if (step.kind === "mq") return "mq";
  if (step.kind === "consumer") return "consumer";
  if (step.kind === "unresolved") return "unresolved";
  if (/(listener|consumer|consume|onmessage|消费)/i.test(text)) return "consumer";
  if (/(rocketmq|kafka|rabbit|jms|publish|producer|sendmessage|消息队列|发送消息)/i.test(text)) return "mq";
  if (step.kind === "external") return "external";
  if (step.kind === "cache" || step.kind === "table") return "data";
  const touchesStore = contract.tables.some((table) => textHasToken(text, table)) ||
    /(mapper\s*(?:→|>|->)|mysql|redis|cache|缓存|select|insert|update|delete|落库|持久化)/i.test(text);
  if (touchesStore) {
    return /^(读取|查询|查找|解析|加载|汇总|统计|写入|新增|更新|删除|保存)\s*/.test(step.title)
      ? "data"
      : "business";
  }
  return "business";
}

function extractMqTopic(step: ImplementationStep): string {
  const text = `${step.title} ${step.detail} ${step.evidence}`;
  if (/topic\s*[:：]\s*未解析/i.test(text)) return "";
  const patterns = [
    /topics?\s*=\s*["']([^"']+)["']/i,
    /topics?\s*[:=]\s*([^,;\s)]+)/i,
    /destination\s*=\s*["']([^"']+)["']/i,
    /(?:syncsend|asyncsend|sendoneway|convertandsend|send|publish)\s*\(\s*["']([^"']+)["']/i,
    /topic\s*[:=]\s*["']?([^"',;\s)]+)/i,
  ];
  for (const pattern of patterns) {
    const match = text.match(pattern);
    if (match?.[1]) return match[1].trim();
  }
  return "";
}

function extractMessageBody(step: ImplementationStep): string {
  const text = `${step.title} ${step.detail}`;
  const typed = text.match(/\b([A-Z][A-Za-z0-9_.]*(?:Message|Event|Payload|DTO|Request|Command|Cmd))\b/);
  if (typed?.[1]) return typed[1];
  const explicit = text.match(/(?:消息体|载荷|message\s*body|payload|body)\s*(?:类型|格式|是|:|：|=)?\s*([^·,;，；\s]+)/i);
  if (explicit?.[1] && !/^(message|body|payload|msg)$/i.test(explicit[1])) return explicit[1];
  return "";
}

function extractMqEventType(step: ImplementationStep): string {
  const text = `${step.title} ${step.detail}`;
  const match = text.match(/事件类型\s*[:：]\s*([^·,;，；\s]+)/i);
  return match?.[1]?.trim() || "";
}

function extractConsumerGroup(step: ImplementationStep): string {
  const text = `${step.title} ${step.detail}`;
  const match = text.match(/(?:consumerGroup|消费组|group)\s*[:：=]?\s*([^·,;，；\s]+)/i);
  return match?.[1]?.trim() || "";
}

function textHasToken(text: string, token: string): boolean {
  if (!token) return false;
  const escaped = token.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`(^|[^a-z0-9_])${escaped}([^a-z0-9_]|$)`, "i").test(text);
}

function execEvidence(step: ImplementationStep): ExecEvidence | null {
  const first = step.evidence.split(/[；;]/)[0]?.trim() || "";
  const match = first.match(/^(.+?):(\d+)(?:\s|$)/);
  if (!match) return null;
  return {
    file: match[1].trim(),
    line: Number(match[2]),
    label: `${match[1].trim().split("/").filter(Boolean).slice(-2).join("/")}:${match[2]}`,
  };
}

function extractRedisKey(step: ImplementationStep): string {
  const text = `${step.title} ${step.detail}`;
  const patterns = [
    /(?:redis|cache|缓存)[^;]{0,80}?(?:key|键)\s*[:=]\s*["']([^"']+)["']/i,
    /(?:opsforvalue|opshash|opsforlist|opsforset)\(\)\.[a-z]+\s*\(\s*["']([^"']+)["']/i,
    /\.(?:get|set|delete|increment|expire)\s*\(\s*["']([^"']+)["']/i,
  ];
  for (const pattern of patterns) {
    const match = text.match(pattern);
    if (match?.[1]) return match[1].trim();
  }
  return "";
}

function execFacts(step: ImplementationStep, contract: ApiContract, role: ExecRole): ExecFact[] {
  const facts: ExecFact[] = [];
  const text = `${step.title} ${step.detail}`.toLowerCase();
  if (role === "entry") {
    facts.push({ label: "请求", value: `${contract.entry.http_method} ${contract.entry.path}` });
    facts.push({
      label: "控制层",
      value: `${contract.entry.controller}.${contract.entry.method}`,
    });
  }
  if (role === "mq" || role === "consumer") {
    const topic = extractMqTopic(step);
    const body = extractMessageBody(step);
    const outbox = /outbox/i.test(`${step.title} ${step.detail}`);
    facts.push({
      label: "Topic",
      value: topic || (outbox ? "未解析（由 Outbox 投递时决定）" : "未解析到 topic"),
      tone: topic ? "good" : "warn",
    });
    facts.push({
      label: "消息体",
      value: body || (outbox ? "未解析（事件 payload）" : "未解析到消息体"),
      tone: body ? "good" : "warn",
    });
    if (role === "consumer") {
      const group = extractConsumerGroup(step);
      facts.push({
        label: "消费组",
        value: group || "未解析",
        tone: group ? "good" : "warn",
      });
      facts.push({
        label: "消费方式",
        value: /listener|onmessage|consume|消费/.test(text) ? "监听器 / 消费方法" : "按调用链执行",
      });
    }
    if (role === "mq" && /outbox/i.test(text)) {
      const eventType = extractMqEventType(step);
      if (eventType) facts.push({ label: "事件类型", value: eventType, tone: "good" });
      facts.push({ label: "投递方式", value: "Outbox 事件", tone: "muted" });
    }
  }
  if (role === "external") {
    facts.push({ label: "外部目标", value: step.detail || step.title, tone: "muted" });
  }
  if (role === "data" || role === "business" || role === "consumer" || role === "mq") {
    const tables = contract.tables.filter((table) =>
      textHasToken(step.detail, table) || textHasToken(step.title, table),
    );
    if (tables.length) {
      facts.push({ label: "MySQL 表", value: tables.join(", "), tone: "good" });
    }
    const effects = contract.side_effects.filter((effect) =>
      text.includes(effect.toLowerCase()),
    );
    if (effects.length) {
      const redisOnly = effects.every((effect) => /redis|cache|缓存/i.test(effect));
      facts.push({
        label: redisOnly ? "Redis 操作" : "副作用",
        value: redisOnly
          ? `${effects.join(" / ")}${extractRedisKey(step) ? ` · key: ${extractRedisKey(step)}` : "（键名未解析）"}`
          : effects.join(" / "),
        tone: "muted",
      });
    }
    if (!tables.length && !effects.length && role === "data") {
      facts.push({ label: "存储证据", value: "未解析到具体表名或键名", tone: "warn" });
    }
  }
  if (role === "response") {
    facts.push({
      label: "返回",
      value: contract.response.raw_type || contract.response.data_type || "未解析返回类型",
    });
    facts.push({
      label: "数据范围",
      value: `${contract.tables.length} 张表 · ${contract.side_effects.length} 个副作用`,
    });
  }
  if (role === "unresolved") {
    facts.push({ label: "证据", value: "目标未解析，工具不会猜测这条边", tone: "warn" });
  }
  return facts;
}

function renderExecFacts(facts: ExecFact[]): HTMLElement | null {
  if (!facts.length) return null;
  const row = el("div", "exec-facts");
  for (const fact of facts) {
    const item = el("div", `exec-fact${fact.tone ? ` is-${fact.tone}` : ""}`);
    item.append(el("span", "exec-fact-label", fact.label));
    item.append(el("span", "exec-fact-value", fact.value));
    row.append(item);
  }
  return row;
}

interface ReadableStepTitle {
  text: string;
  changed: boolean;
  raw: string;
}

const STEP_TABLE_LABELS: Record<string, string> = {
  geo_organization: "组织信息",
  geo_brand_profile: "品牌档案",
  geo_document: "文档",
  geo_membership: "成员关系",
  geo_tenant: "租户",
  geo_tenant_assignment: "租户分配",
  geo_account: "账号",
  geo_account_context: "账号上下文",
  geo_channel_partner: "渠道伙伴",
  geo_outbox_event: "Outbox 事件",
  geo_audit_log: "审计日志",
};

const STEP_METHOD_LABELS: Record<string, string> = {
  acceptinvitation: "接受邀请",
  claiminvitation: "领取邀请",
  updateactivecontext: "更新当前上下文",
  findbyaccountid: "查找账号",
  activemembership: "读取有效成员身份",
};

const STEP_OBJECT_LABELS: Array<[RegExp, string]> = [
  [/active\s+membership/gi, "有效成员身份"],
  [/document\s+summaries/gi, "文档摘要"],
  [/active\s+context/gi, "当前上下文"],
  [/accessible/gi, "访问权限"],
  [/membership/gi, "成员关系"],
  [/invitation/gi, "邀请"],
  [/context/gi, "上下文"],
  [/brand\s+profile/gi, "品牌档案"],
];

function readableStepTitle(step: ImplementationStep, role: ExecRole): ReadableStepTitle {
  const raw = step.title.trim();
  const text = `${step.detail} ${step.title}`;
  const method = (step.detail.split(/[；;]/)[0]?.split(".").pop() || "")
    .replace(/\(.*$/, "")
    .toLowerCase();
  let title = raw;
  if (role === "entry") return { text: raw, changed: false, raw };
  const methodTitle = STEP_METHOD_LABELS[method];
  const tableTitle = raw.match(/^(解析|读取|查询|写入|新增)\s*·\s*(geo_[a-z_]+)$/);
  if (methodTitle) {
    title = methodTitle;
  } else if (tableTitle) {
    const object = STEP_TABLE_LABELS[tableTitle[2]] || tableTitle[2];
    const verb = tableTitle[1] === "解析" ? "查询" : tableTitle[1];
    title = `${verb}${object}`;
  } else if (method === "view") {
    title = "组装返回视图";
  } else if (method === "documentsummaries") {
    title = "汇总文档摘要";
  } else if (method === "record") {
    title = "记录操作日志";
  } else if (role === "mq" && /outbox/i.test(text)) {
    title = "发布 Outbox 事件";
  } else if (role === "data" && /audit_log/i.test(text)) {
    title = "写入审计日志";
  } else {
    const segments = title.split(" · ");
    let action = segments.shift() || title;
    action = action
      .replace(/^准备\s+/, "校验 ")
      .replace(/^构建\s+/, "生成 ")
      .replace(/^处理\s+/, "执行 ");
    for (const [pattern, label] of STEP_OBJECT_LABELS) {
      action = action.replace(pattern, label);
    }
    action = action
      .replace(/^(校验|生成|执行|更新|读取|解析|记录|发布|写入|汇总|组装|接受|领取|查找)\s+/, "$1")
      .replace(/\s{2,}/g, " ")
      .trim();
    title = [action, ...segments].join(" · ");
  }
  return { text: title || raw, changed: title !== raw, raw };
}

function renderExecStoryline(
  contract: ApiContract,
  steps: ImplementationStep[],
  roles: ExecRole[],
): HTMLElement {
  const line = el("div", "exec-storyline");
  line.append(el("span", "exec-storyline-label", "一句话链路"));
  line.append(el("b", "exec-storyline-node", contract.entry.feature || "未命名功能"));
  steps.forEach((step, index) => {
    line.append(el("span", "exec-storyline-arrow", "→"));
    line.append(el("span", `exec-storyline-step role-${roles[index]}`, readableStepTitle(step, roles[index]).text));
  });
  const hasBoundary = roles.includes("mq") && !roles.includes("consumer");
  line.append(el("span", "exec-storyline-arrow", "→"));
  line.append(el("b", "exec-storyline-node", hasBoundary ? "当前链路终止" : "流程终止"));
  return line;
}

function renderExecOverview(contract: ApiContract, steps: ImplementationStep[], roles: ExecRole[]): HTMLElement {
  const overview = el("div", "exec-overview");
  const start = el("div", "exec-node exec-node-start");
  start.append(
    el("span", "exec-node-kicker", "功能模块"),
    el("b", "exec-node-title", contract.entry.feature || "未命名功能"),
  );
  overview.append(start);
  steps.forEach((step, index) => {
    overview.append(el("span", "exec-arrow", "→"));
    const chip = el("button", `exec-chip role-${roles[index]}`, "");
    chip.type = "button";
    chip.title = `${EXEC_ROLE_LABEL[roles[index]]} · ${readableStepTitle(step, roles[index]).text}`;
    chip.append(
      el("span", "exec-chip-no", String(index + 1).padStart(2, "0")),
      el("span", "exec-chip-role", EXEC_ROLE_LABEL[roles[index]]),
    );
    chip.onclick = () => {
      document.querySelector(`[data-exec-step="${index}"]`)?.scrollIntoView({
        behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth",
        block: "center",
      });
    };
    overview.append(chip);
  });
  overview.append(el("span", "exec-arrow", "→"));
  const hasBoundary = roles.includes("mq") && !roles.includes("consumer");
  const end = el("div", "exec-node exec-node-end");
  end.append(
    el("span", "exec-node-kicker", hasBoundary ? "断点" : "终点"),
    el("b", "exec-node-title", hasBoundary ? "当前链路终止" : "流程终止"),
  );
  overview.append(end);
  return overview;
}

function renderExecStep(
  contract: ApiContract,
  step: ImplementationStep,
  index: number,
  role: ExecRole,
): HTMLElement {
  const item = el("article", `exec-step role-${role}`);
  item.dataset.execStep = String(index);
  const rail = el("div", "exec-rail");
  rail.append(el("span", "exec-step-no", String(index + 1).padStart(2, "0")));
  const body = el("div", "exec-step-body");
  const top = el("div", "exec-step-top");
  const readable = readableStepTitle(step, role);
  const title = el("h5", "exec-step-title", readable.text);
  title.title = readable.raw;
  top.append(el("span", `exec-role role-${role}`, EXEC_ROLE_LABEL[role]), title);
  if (readable.changed) {
    const basis = el("span", "exec-name-basis", "规则命名");
    basis.title = `由方法名、表名和调用证据规则生成；原始步骤名：${readable.raw}`;
    top.append(basis);
  }
  body.append(top);
  if (step.detail) body.append(el("p", "exec-step-detail", step.detail));
  const facts = renderExecFacts(execFacts(step, contract, role));
  if (facts) body.append(facts);
  const evidence = execEvidence(step);
  const evidenceRow = el("div", "exec-evidence");
  evidenceRow.append(el("span", "exec-evidence-label", "源码"));
  if (evidence) {
    evidenceRow.append(flowSourceLink(evidence.file, evidence.line, evidence.label));
  } else {
    evidenceRow.append(el("code", "exec-evidence-missing", "未提供可定位证据"));
  }
  body.append(evidenceRow);
  item.append(rail, body);
  return item;
}

function renderContractIo(contract: ApiContract, open = true): HTMLElement {
  const details = el("details", "contract-io");
  details.open = open;
  const summary = el("summary", "contract-io-summary");
  const paramCount = contract.request.params.length + (contract.request.body ? 1 : 0);
  const hint = el("span", "contract-io-hint", open ? "收起" : "展开查看");
  summary.append(
    el("span", "contract-io-title", "请求参数与响应体结构"),
    el("span", "contract-io-meta", `${paramCount} 个请求参数 · ${contract.response.fields.length} 个返回字段`),
    hint,
  );
  const grid = el("div", "contract-io-grid");
  grid.append(renderRequestContract(contract.request), renderResponseContract(contract.response));
  details.addEventListener("toggle", () => {
    hint.textContent = details.open ? "收起" : "展开查看";
  });
  details.append(summary, grid);
  return details;
}

function renderImplementation(contract: ApiContract): HTMLElement {
  const section = el("section", "exec-path");
  const head = el("div", "exec-head");
  const titleBlock = el("div", "exec-title-block");
  titleBlock.append(
    el("div", "exec-kicker", "实现路径"),
    el("h4", "exec-title", "核心技术与实现路径"),
    el("p", "exec-lead", "按源码执行顺序阅读；标题由方法名、表名和调用证据规则生成，MQ 与落库只展示可定位事实。"),
  );
  head.append(titleBlock);
  const summary = el("div", "exec-summary");
  summary.append(
    el("b", "", `${contract.implementation.length} 步`),
    el("span", "", `${contract.tables.length} 张表`),
  );
  head.append(summary);
  section.append(head);

  const steps = contract.implementation;
  if (!steps.length) {
    section.append(el("div", "contract-empty", "没有生成可读的实现路径。"));
    return section;
  }
  const roles = steps.map((step) => execStepRole(step, contract));
  const mqCount = roles.filter((role) => role === "mq" || role === "consumer").length;
  const unresolvedCount = roles.filter((role) => role === "unresolved").length;
  const technologies = el("div", "exec-tech-row");
  technologies.append(el("span", "exec-tech-label", "涉及技术"));
  if (contract.technologies.length) {
    for (const technology of contract.technologies) {
      const chip = el("span", "tech-chip", technology.name);
      chip.title = technology.evidence;
      technologies.append(chip);
    }
  } else {
    technologies.append(el("span", "exec-tech-empty", "未识别到技术标签"));
  }
  section.append(technologies);

  if (contract.side_effects.length) {
    const sideEffects = el("div", "exec-sidefx");
    sideEffects.append(el("span", "exec-sidefx-label", "链路副作用"));
    for (const effect of contract.side_effects) {
      sideEffects.append(el("span", "exec-sidefx-item", effect));
    }
    if (contract.side_effects.some((effect) => /redis|cache|缓存/i.test(effect))) {
      sideEffects.append(el("span", "exec-sidefx-note", "Redis 键名未解析"));
    }
    section.append(sideEffects);
  }

  section.append(renderExecOverview(contract, steps, roles));
  section.append(renderExecStoryline(contract, steps, roles));

  if (unresolvedCount) {
    const warning = el("div", "exec-warning");
    warning.append(
      el("b", "", `${unresolvedCount} 处未解析`),
      el("span", "", "这些步骤没有可确认的目标，已保留红色标记，不推测下游。"),
    );
    section.append(warning);
  }
  const hasMqTech = contract.technologies.some((technology) =>
    /mq|kafka|rabbit|rocket|消息/i.test(technology.name),
  );
  if (hasMqTech && !mqCount) {
    const warning = el("div", "exec-warning is-info");
    warning.append(
      el("b", "", "检测到消息队列技术"),
      el("span", "", "当前调用链没有解析出具体的生产/消费步骤，topic 和消息体需要补充源码证据。"),
    );
    section.append(warning);
  }

  const timeline = el("div", "exec-timeline");
  steps.forEach((step, index) => timeline.append(renderExecStep(contract, step, index, roles[index])));
  section.append(timeline);

  const producerCount = roles.filter((role) => role === "mq").length;
  const consumerCount = roles.filter((role) => role === "consumer").length;
  const hasBoundary = producerCount > 0 && consumerCount === 0;
  if (hasBoundary) {
    const gap = el("div", "exec-gap role-consumer");
    const gapHead = el("div", "exec-gap-head");
    gapHead.append(
      el("span", "exec-gap-role", "消费者服务"),
      el("b", "exec-gap-state", "未解析"),
    );
    gap.append(
      gapHead,
      el("p", "exec-gap-text", "当前仓库只确认到消息生产/投递。消费者、消费后消息，以及落库 MySQL/Redis 键名都需要接入消费服务索引后才能补齐。"),
      el("div", "exec-gap-meta", "缺口：topic → consumer 关联 · 消费代码路径 · MySQL 表 / Redis key"),
    );
    section.append(gap);
  }

  const end = el("div", "exec-end");
  end.append(
    el("span", "exec-end-mark", hasBoundary ? "当前链路终止" : "流程终止"),
    el("span", "exec-end-text", hasBoundary
      ? "HTTP 响应已返回；消息后续在消费服务继续"
      : contract.response.raw_type
        ? `返回 ${contract.response.raw_type}`
        : "到达调用链末端"),
  );
  if (contract.tables.length || contract.side_effects.length) {
    const storage = [
      contract.tables.length ? `MySQL ${contract.tables.join("、")}` : "",
      contract.side_effects.length ? `副作用 ${contract.side_effects.join(" / ")}` : "",
    ].filter(Boolean).join(" · ");
    end.append(el("span", "exec-end-detail", storage));
  }
  section.append(end);
  return section;
}

function compactEvidence(evidence: string): string {
  return evidence
    .split(";")
    .map((part) => {
      const [location, ...details] = part.split(" · ");
      const match = location.trim().match(/^(.*):(\d+)$/);
      const label = match ? `${match[1].split("/").pop()}:${match[2]}` : location.trim();
      return [label, ...details].join(" · ");
    })
    .join("；")
    .slice(0, 260);
}

function locationLabel(location: string): string {
  const labels: Record<string, string> = {
    query: "Query",
    path: "Path",
    header: "Header",
    cookie: "Cookie",
    form: "Form",
    body: "Body",
  };
  return labels[location] || location;
}

const VIEW_PARENT: Record<string, string> = {
  "project-map": "project-map",
  overview: "project-map",
  catalog: "features",
  brief: "features",
  chains: "features",
  features: "features",
  changes: "review",
  impact: "review",
  review: "review",
  runtime: "structure",
  database: "structure",
  jvm: "structure",
  config: "structure",
  metrics: "structure",
  structure: "structure",
  repos: "repos",
  "dsh-setup": "dsh-setup",
};

const VIEW_TITLES: Record<string, string> = {
  "project-map": "项目地图",
  overview: "项目地图",
  features: "功能链路",
  catalog: "功能链路",
  brief: "功能链路",
  chains: "功能链路",
  review: "代码审阅",
  changes: "代码审阅",
  impact: "代码审阅",
  structure: "工程结构",
  runtime: "工程结构",
  database: "工程结构",
  jvm: "工程结构",
  config: "工程结构",
  repos: "管理仓库",
  "dsh-setup": "自动接入",
};

function setFeatureTab(name: "catalog" | "chains") {
  document.querySelectorAll<HTMLElement>("[data-feature-tab]").forEach((button) => {
    button.classList.toggle("active", button.dataset.featureTab === name);
  });
  document.querySelectorAll<HTMLElement>(".feature-pane").forEach((pane) => {
    pane.classList.toggle("active", pane.id === `feature-pane-${name}`);
  });
}

function setReviewTab(name: "changes" | "impact") {
  document.querySelectorAll<HTMLElement>("[data-review-tab]").forEach((button) => {
    button.classList.toggle("active", button.dataset.reviewTab === name);
  });
  document.querySelectorAll<HTMLElement>(".review-pane").forEach((pane) => {
    pane.classList.toggle("active", pane.id === `review-pane-${name}`);
  });
}

function setStructureTab(name: "runtime" | "database" | "jvm" | "config" | "metrics") {
  document.querySelectorAll<HTMLElement>("[data-structure-tab]").forEach((button) => {
    button.classList.toggle("active", button.dataset.structureTab === name);
  });
  document.querySelectorAll<HTMLElement>(".structure-pane").forEach((pane) => {
    pane.classList.toggle("active", pane.id === `structure-pane-${name}`);
  });
}

function setupAppViews() {
  const catalog = $("#catalog");
  const chains = $("#chains");
  const changes = $("#changes");
  const impact = $("#impact");
  const runtime = $("#runtime");
  const database = $("#database");
  const jvm = $("#jvm");
  for (const section of [catalog, chains, changes, impact, runtime, database, jvm]) {
    section?.classList.remove("view-panel");
    section?.classList.add("workspace-section");
  }
  $("#feature-pane-catalog")?.append(catalog);
  $("#feature-pane-chains")?.append(chains);
  $("#review-pane-changes")?.append(changes);
  $("#review-pane-impact")?.append(impact);
  $("#structure-pane-runtime")?.append(runtime);
  $("#structure-pane-database")?.append(database);
  $("#structure-pane-jvm")?.append(jvm);
  // 配置是运行装配的一部分，但作为工程结构的独立二级页阅读。
  const files = $("#runtime-files");
  const groups = $("#runtime-groups");
  const configPane = $("#structure-pane-config");
  if (files && groups && configPane) {
    const holder = $("#structure-config-body");
    holder?.append(files, groups);
    const emptyColumn = runtime?.querySelector(".runtime-layout > .runtime-column:last-child");
    emptyColumn?.remove();
  }
  // 旧的业务导读和代码模块不再占主导航，但保留数据加载和深链兼容。
  const brief = $("#brief");
  if (brief) brief.hidden = true;
  const modules = $("#modules");
  if (modules) modules.hidden = true;
  const moduleDetail = $("#module-detail");
  if (moduleDetail) moduleDetail.hidden = true;
}

function showView(id: string) {
  if (id === "modules") id = "project-map";
  const parent = VIEW_PARENT[id] || id;
  if (parent === "project-map" && !state.activeRepoId) {
    showView("repos");
    return;
  }
  if (["project-map", "features", "review", "structure"].includes(parent) && !state.activeRepoId) {
    showView("repos");
    return;
  }
  let target: HTMLElement | null = null;
  if (parent === "project-map") target = document.getElementById("overview-details");
  else target = document.getElementById(parent);
  if (!target) return;

  document.querySelectorAll<HTMLElement>(".app-view").forEach((panel) => {
    panel.classList.toggle("active", panel === target);
  });
  document.querySelectorAll<HTMLElement>(".view-panel").forEach((panel) => {
    panel.classList.toggle("active", panel === target);
  });
  const inWorkspace = ["project-map", "features", "review", "structure"].includes(parent);
  const results = document.getElementById("results");
  if (results) results.hidden = !inWorkspace || !state.activeRepoId;
  const hero = document.getElementById("overview");
  if (hero) hero.hidden = Boolean(state.activeRepoId) || parent === "dsh-setup";

  document.querySelectorAll<HTMLElement>(".nav-item[data-nav]").forEach((link) => {
    link.classList.toggle("active", link.dataset.nav === parent);
  });
  if (VIEW_TITLES[id]) $("#crumb").textContent = VIEW_TITLES[id];
  document.body.dataset.view = id;
  document.body.dataset.parent = parent;

  if (parent === "features") setFeatureTab(id === "chains" ? "chains" : "catalog");
  if (parent === "review") setReviewTab(id === "impact" ? "impact" : "changes");
  if (parent === "structure") {
    const tab = id === "database" || id === "jvm" || id === "config" || id === "metrics" ? id : "runtime";
    setStructureTab(tab);
  }

  const nextHash = `#${id}`;
  if (location.hash !== nextHash) history.replaceState(null, "", `${location.search}${nextHash}`);

  if (parent === "project-map") {
    if (!state.gitMap) void loadGitMap();
    else {
      renderGitMap();
      renderTodayCommits();
    }
    renderMapRuntime();
    renderMapModules();
  }
  if (parent === "features") {
    if (id === "chains") ensureChainWorkspace();
    else void loadCatalog();
  }
  if (parent === "review") {
    if (id === "impact") void loadImpact();
    else {
      void loadReview();
      void loadDshFeed();
    }
  }
  if (parent === "structure") {
    if (id === "database") void loadTables();
    else if (id === "jvm") void loadJvm();
    else if (id === "metrics") void loadAnalyzerMetrics();
    else {
      void loadRuntime();
      if (id === "config") renderStructureConfig();
    }
  }
  if (parent === "repos") {
    void loadRepos();
    void discoverRepos();
  }
  if (parent === "dsh-setup") void loadAgentSetup();
}

async function loadAnalyzerMetrics() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  state.analyzerMetricsLoading = true;
  state.analyzerMetricsError = "";
  renderAnalyzerMetrics();
  try {
    const metrics = await api<AnalyzerMetrics>(`/api/repositories/${repoId}/analyzer-metrics`);
    if (state.activeRepoId !== repoId) return;
    state.analyzerMetrics = metrics;
  } catch (error: any) {
    if (state.activeRepoId !== repoId) return;
    state.analyzerMetricsError = error?.message || "分析器指标加载失败";
  } finally {
    if (state.activeRepoId === repoId) {
      state.analyzerMetricsLoading = false;
      renderAnalyzerMetrics();
    }
  }
}

function renderAnalyzerMetrics() {
  const box = $("#analyzer-metrics-body");
  if (!box) return;
  if (state.analyzerMetricsLoading) {
    box.replaceChildren(el("div", "loading", "正在读取扫描、JVM 模型与缓存统计…"));
    return;
  }
  if (state.analyzerMetricsError) {
    const error = el("div", "error-box", `分析器指标加载失败：${state.analyzerMetricsError}`);
    const retry = el("button", "btn btn-compact", "重试");
    retry.type = "button";
    retry.onclick = () => void loadAnalyzerMetrics();
    box.replaceChildren(error, retry);
    return;
  }
  const metrics = state.analyzerMetrics;
  if (!metrics) {
    box.replaceChildren(el("div", "empty", "当前仓库还没有分析器指标。"));
    return;
  }
  const jvm = metrics.jvm;
  const model = jvm.model;
  const totalCacheRequests = jvm.hits + jvm.misses;
  const hitRate = totalCacheRequests ? `${Math.round((jvm.hits / totalCacheRequests) * 100)}%` : "—";
  const engineRequests = metrics.engine.hits + metrics.engine.misses;
  const engineRate = engineRequests ? `${Math.round((metrics.engine.hits / engineRequests) * 100)}%` : "—";
  const scan = metrics.scan;
  const scanText = scan
    ? `上次${scan.kind === "incremental" ? "增量" : "全量"}扫描 · ${fmt(scan.files)} 文件 · ${fmt(scan.lines)} 行 · ${fmtDuration(scan.duration_ms)} · ${fmtTime(scan.scanned_at)}`
    : "还没有扫描记录";

  const grid = el("div", "analyzer-grid");
  const card = (title: string, hint: string, rows: [string, string][]) => {
    const node = el("section", "analyzer-card");
    node.append(el("div", "analyzer-card-title", title), el("div", "analyzer-card-hint", hint));
    const body = el("div", "analyzer-card-rows");
    for (const [label, value] of rows) {
      const row = el("div", "analyzer-card-row");
      row.append(el("span", "", label), el("b", "", value));
      body.append(row);
    }
    node.append(body);
    return node;
  };
  grid.append(
    card("扫描", scanText, [
      ["文件", `${fmt(metrics.files)} · Java ${fmt(metrics.java_files)}`],
      ["行数", fmt(metrics.lines)],
      ["符号", fmt(metrics.symbols)],
      ["变更文件", scan ? fmt(scan.changed_files) : "—"],
    ]),
    card("JVM 模型", "来自已编译 class 的真实解析结果；没有 class 时为空。", [
      ["类", fmt(model.classes)],
      ["方法", fmt(model.methods)],
      ["字段", fmt(model.fields)],
      ["调用 / 分配", `${fmt(model.calls)} / ${fmt(model.allocations)}`],
      ["注解", `${fmt(model.annotations)} · 字节码 ${fmt(model.bytecode_annotations)}`],
    ]),
    card("JVM 缓存", "JVM 直接缓存与上层工程缓存的真实计数；命中率随访问顺序变化，不是 benchmark。", [
      ["条目 / 上限", `${fmt(jvm.entries)} / ${fmt(jvm.max_entries)}`],
      ["占用 / 上限", `${fmtBytes(jvm.bytes)} / ${fmtBytes(jvm.max_bytes)}`],
      ["命中 / 未命中", `${fmt(jvm.hits)} / ${fmt(jvm.misses)}`],
      ["JVM 直接命中率", hitRate],
      ["扫描 / 淘汰", `${fmt(jvm.scans)} / ${fmt(jvm.evictions)}`],
      ["工程缓存", `项目 ${fmt(metrics.engine.projects)} · 命中 ${fmt(metrics.engine.hits)} / 未命中 ${fmt(metrics.engine.misses)} · ${engineRate}`],
    ]),
  );
  const note = el("div", "analyzer-note", "这些是分析器自身的运行指标：扫描耗时、索引规模、JVM 解析与缓存。它们不代表被分析业务代码的运行时 CPU/内存/延迟。");
  box.replaceChildren(grid, note);
}

function renderStructureConfig() {
  const view = state.runtime;
  if (!view) return;
  const summary = $("#structure-config-summary");
  if (summary) {
    summary.replaceChildren();
    summary.append(
      el("span", "", `${fmt(view.summary.config_files)} 个配置文件`),
      el("span", "", `${fmt(view.summary.config_keys)} 个配置键`),
      el("span", "", `${fmt(view.groups.length)} 个配置分组`),
      el("span", "", `${fmt(view.summary.apps)} 个启动类`),
    );
    const sources = new Set(view.configs.map((file) => file.profile || "default"));
    summary.append(el("span", "", `${sources.size} 个 profile`));
  }
  const count = $("#structure-config-count");
  if (count) count.textContent = `${fmt(view.summary.config_files)} 个文件 · ${fmt(view.summary.config_keys)} 个键`;
}

function bindReview() {
  $("#review-refresh")?.addEventListener("click", () => {
    if (state.reviewSource === "commit") {
      void loadCommitReview(state.reviewCommitSha || undefined);
    } else {
      void loadReview();
      if (state.reviewActivePath) void openReviewFile(state.reviewActivePath);
    }
  });
  document.querySelectorAll<HTMLElement>("[data-review-source]").forEach((button) => {
    button.addEventListener("click", () => {
      const source = button.dataset.reviewSource === "commit" ? "commit" : "live";
      if (source === "live") state.reviewAutoFallback = true;
      if (source !== state.reviewSource) void setReviewSource(source);
    });
  });
  $("#review-commit-select")?.addEventListener("change", (event) => {
    const sha = (event.target as HTMLSelectElement).value;
    if (sha && sha !== state.reviewCommitSha) void loadCommitReview(sha);
  });
  $("#review-commit-refresh")?.addEventListener("click", () => {
    void loadCommitReview(state.reviewCommitSha || undefined, true);
  });
  $("#review-overview-open")?.addEventListener("click", () => showView("changes"));
  $("#diff-workspace-close")?.addEventListener("click", closeReviewFile);
  $("#diff-flow-toggle")?.addEventListener("click", () => {
    if (!activeDiffPane() || !state.reviewOpenEntry) return;
    state.reviewFlowExpanded = !state.reviewFlowExpanded;
    renderReviewDiff();
  });
  bindDiffResizer();
  bindDiffFlowSplitter();
  document.querySelectorAll<HTMLButtonElement>("[data-diff-layout]").forEach((button) => {
    button.addEventListener("click", () => {
      const layout = button.dataset.diffLayout as DiffLayout | undefined;
      if (!layout || state.reviewPanes.length < 2) return;
      state.reviewLayout = layout;
      renderReviewDiff();
    });
  });
}

function scrollToPanel(id: string) {
  const panel = document.querySelector(id);
  if (!panel) return;
  const view = panel.closest(".app-view");
  if (view) showView(view.id === "overview-details" ? "project-map" : view.id);
  panel.scrollIntoView({ behavior: "smooth", block: "start" });
}

async function loadTables() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const tables = await api<TableCatalog>(`/api/repositories/${repoId}/tables`);
    if (state.activeRepoId !== repoId) return;
    state.tables = tables;
    if (!state.tableDetail && tables.tables.length) state.tableDetail = tables.tables[0].name;
    renderDatabase();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#db-list").replaceChildren(el("div", "error-box", `表结构加载失败：${error.message}`));
  }
}

function openTableSchema(name: string) {
  state.tableDetail = name;
  const params = new URLSearchParams(location.search);
  params.set("repo", String(state.activeRepoId));
  params.set("table", name);
  history.replaceState(null, "", `?${params.toString()}${location.hash}`);
  showView("database");
  renderDatabase();
  document.querySelector("#database")?.scrollIntoView({ behavior: "smooth", block: "start" });
}

function renderDatabase() {
  const catalog = state.tables;
  const list = $("#db-list");
  if (!catalog || !list) {
    if (list) list.replaceChildren(el("div", "loading", "正在加载表结构…"));
    return;
  }
  const query = ($("#db-search").value || "").trim().toLowerCase();
  const filtered = catalog.tables.filter((table) =>
    !query || `${table.name} ${table.entity} ${table.mapper || ""} ${table.module}`.toLowerCase().includes(query)
  );
  $("#db-count").textContent = `${filtered.length} / ${catalog.total} 张表`;
  list.replaceChildren();
  if (!filtered.length) {
    list.append(el("div", "empty", "没有匹配的表。"));
  } else {
    for (const table of filtered) {
      const button = el("button", "db-item");
      button.type = "button";
      if (table.name === state.tableDetail) button.classList.add("active");
      button.append(
        el("code", "db-item-name", table.name),
        el("span", "db-item-entity", table.entity),
        el("span", "db-item-meta", `${table.columns.length} 列 · ${table.relations.length} 关系`),
      );
      button.onclick = () => {
        state.tableDetail = table.name;
        renderDatabase();
      };
      list.append(button);
    }
  }
  const detail = $("#db-detail");
  const table = catalog.tables.find((item) => item.name === state.tableDetail) || filtered[0];
  if (!table) {
    detail.replaceChildren(el("div", "empty", "选择左侧表查看字段。"));
    return;
  }
  state.tableDetail = table.name;
  detail.replaceChildren();
  const head = el("div", "db-detail-head");
  const title = el("div", "");
  title.append(
    el("div", "table-detail-name", table.name),
    el("div", "table-detail-entity", `${table.entity} · ${table.mapper || "Mapper 未解析"} · ${table.module}`),
  );
  head.append(title, sourceButton(table.file, table.line, "实体源码"));
  detail.append(head);
  detail.append(el("div", "table-detail-note", "字段和关系来自实体源码与 MyBatis-Plus 注解，不是数据库 DDL。"));
  const columns = el("div", "db-columns");
  for (const column of table.columns) {
    const row = el("div", "db-column");
    row.append(
      el("code", "db-column-name", column.name),
      el("span", "db-column-java", `${column.java_name}: ${column.java_type}`),
    );
    if (column.primary_key) row.append(badge("PK", "blue"));
    if (column.version) row.append(badge("version", "amber"));
    if (column.logic_delete) row.append(badge("logic delete", "amber"));
    row.append(sourceButton(table.file, column.line, `${column.line}`));
    columns.append(row);
  }
  detail.append(el("div", "brief-section-head", "字段"), columns);
  if (table.relations.length) {
    const relations = el("div", "db-relations");
    relations.append(el("div", "brief-section-head", "实体关系"));
    for (const relation of table.relations) {
      const row = el("button", "db-relation");
      row.type = "button";
      row.append(
        el("span", "table-relation-kind", relation.kind),
        el("span", "table-relation-field", relation.field),
        el("span", "table-relation-arrow", "→"),
        el("span", "table-relation-target", relation.target_table),
        badge(`${Math.round(relation.confidence * 100)}%`, relation.confidence < 0.7 ? "amber" : ""),
      );
      row.onclick = () => openTableSchema(relation.target_table);
      relations.append(row);
    }
    detail.append(relations);
  }
}

function renderBrief() {
  const brief = state.brief;
  if (!brief) return;
  const summary = brief.summary;
  $("#brief-count").textContent =
    `${fmt(summary.classes)} 个源码类 · ${fmt(summary.routes)} 个入口 · ${fmt(summary.tables)} 张表`;
  const stats = $("#brief-summary");
  stats.replaceChildren();
  const cards: Array<[string, string, string]> = [
    ["业务域", fmt(brief.domains.length), `显示前 ${Math.min(18, brief.domains.length)}`],
    ["HTTP 入口", fmt(summary.routes), `${fmt(summary.controllers)} 个 Controller`],
    ["Service", fmt(summary.services), "服务候选"],
    ["Mapper", fmt(summary.mappers), "数据访问"],
    ["表 / 实体", fmt(summary.tables), `${fmt(summary.entities)} 个实体`],
    ["源码类", fmt(summary.classes), "Java 源文件"],
  ];
  for (const [label, value, hint] of cards) {
    const card = el("div", "brief-stat");
    card.append(el("div", "brief-stat-label", label), el("div", "brief-stat-value", value), el("div", "brief-stat-hint", hint));
    stats.append(card);
  }
  if (brief.applications.length) {
    const apps = el("div", "brief-apps");
    apps.append(el("span", "brief-apps-label", "启动类"));
    for (const app of brief.applications.slice(0, 6)) {
      const button = el("button", "brief-app", app.label);
      button.type = "button";
      button.title = `${app.detail}\n${app.file}:${app.line}`;
      button.onclick = () => openSource(app.file, app.line);
      apps.append(button);
    }
    stats.append(apps);
  }

  const domains = $("#brief-domains");
  domains.replaceChildren();
  if (!brief.domains.length) {
    domains.append(el("div", "empty", "没有识别到 Spring HTTP 入口；可以先从代码模块阅读。"));
  } else {
    for (const domain of brief.domains.slice(0, 18)) {
      const card = el("div", "brief-domain");
      const head = el("div", "brief-domain-head");
      head.append(
        el("span", "brief-domain-name", domain.feature),
        badge(`${fmt(domain.routes)} 入口`, "blue"),
      );
      card.append(head);
      card.append(el("div", "brief-domain-meta",
        `${domain.controllers.slice(0, 3).join(" · ")}${domain.controllers.length > 3 ? ` +${domain.controllers.length - 3}` : ""}`));
      const routes = el("div", "brief-routes");
      for (const entry of domain.entries.slice(0, 4)) {
        const route = el("button", "brief-route");
        route.type = "button";
        route.title = `${entry.file}:${entry.line}`;
        route.append(
          el("span", `http-method method-${entry.http_method.toLowerCase()}`, entry.http_method),
          el("span", "brief-route-path", entry.path),
        );
        route.onclick = async () => {
          await selectEntry(entry.id);
          scrollToPanel("#chains");
        };
        routes.append(route);
      }
      card.append(routes);
      domains.append(card);
    }
    if (brief.domains.length > 18) {
      domains.append(el("div", "brief-more", `还有 ${brief.domains.length - 18} 个业务域，按入口数量降序保留前 18 个。`));
    }
  }

  const tables = $("#brief-tables");
  tables.replaceChildren();
  if (!brief.tables.length) {
    tables.append(el("div", "empty", "没有识别到 @TableName / @Table 实体。"));
  } else {
    for (const table of brief.tables.slice(0, 40)) {
      const row = el("div", "brief-table");
      const main = el("div", "brief-table-main");
      main.append(
        el("code", "brief-table-name", table.name),
        el("div", "brief-table-link",
          `${table.entity}${table.mapper ? ` → ${table.mapper}` : ""}`),
      );
      const meta = el("div", "brief-table-meta", table.module);
      const schema = el("button", "brief-table-open", "结构");
      schema.type = "button";
      schema.title = "查看字段和实体关系";
      schema.onclick = () => openTableSchema(table.name);
      const open = el("button", "brief-table-open", "源码");
      open.type = "button";
      open.title = `${table.file}:${table.line}`;
      open.onclick = () => openSource(table.file, table.line);
      row.append(main, meta, schema, open);
      tables.append(row);
    }
    if (brief.tables.length > 40) {
      tables.append(el("div", "brief-more", `还有 ${brief.tables.length - 40} 张表，按表名排序保留前 40 张。`));
    }
  }

  const reading = $("#brief-reading");
  reading.replaceChildren();
  for (const [index, step] of brief.reading.entries()) {
    const card = el("button", "brief-reading-item");
    card.type = "button";
    card.append(
      el("span", "brief-reading-index", String(index + 1).padStart(2, "0")),
      el("span", "brief-reading-main", step.label),
      el("span", "brief-reading-detail", step.detail),
    );
    card.onclick = async () => {
      if (step.target.startsWith("entry:")) {
        await selectEntry(step.target.slice(6));
        scrollToPanel("#chains");
      } else if (step.target === "entries") {
        scrollToPanel("#chains");
      } else if (step.target === "tables") {
        scrollToPanel("#brief-tables");
      } else if (step.target === "modules") {
        scrollToPanel("#modules");
      } else if (step.target === "jvm") {
        scrollToPanel("#jvm");
      }
    };
    reading.append(card);
  }
}

/* ---------- runtime assembly ---------- */

async function loadRuntime() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const runtime = await api<RuntimeView>(`/api/repositories/${repoId}/runtime`);
    if (state.activeRepoId !== repoId) return;
    state.runtime = runtime;
    renderRuntime();
    renderMapRuntime();
    renderStructureConfig();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#runtime-assembly").replaceChildren(el("div", "error-box", `运行时装配加载失败：${error.message}`));
    $("#runtime-count").textContent = "";
  }
}

function sourceButton(file: string, line: number, label?: string): HTMLButtonElement {
  const button = el("button", "runtime-src", label || `${file.split("/").pop()}:${line}`);
  button.type = "button";
  button.title = `${file}:${line}`;
  button.onclick = () => openSource(file, line);
  return button;
}

function renderRuntime() {
  const view = state.runtime;
  if (!view) return;
  const summary = view.summary;
  $("#runtime-count").textContent =
    `${fmt(summary.apps)} 个启动类 · ${fmt(summary.beans)} 个 Bean · ${fmt(summary.config_keys)} 个配置键`;
  const box = $("#runtime-summary");
  box.replaceChildren();
  const cards: Array<[string, string, string]> = [
    ["启动类", fmt(summary.apps), "SpringBootApplication"],
    ["配置类", fmt(summary.configurations), `${fmt(summary.beans)} 个 @Bean`],
    ["定时任务", fmt(summary.scheduled), "@Scheduled"],
    ["消息监听", fmt(summary.listeners), "MQ / Kafka"],
    ["Feign", fmt(summary.feign), "外部客户端"],
    ["配置", fmt(summary.config_files), `${fmt(summary.config_keys)} 个键`],
  ];
  for (const [label, value, hint] of cards) {
    const card = el("div", "runtime-stat");
    card.append(el("div", "runtime-stat-label", label), el("div", "runtime-stat-value", value), el("div", "runtime-stat-hint", hint));
    box.append(card);
  }

  const middleware = $("#runtime-middleware");
  middleware.replaceChildren();
  const MW_STATUS: Record<string, string> = {
    in_use: "使用中",
    code_only: "仅代码",
    config_only: "仅配置",
    absent: "未发现",
  };
  for (const item of view.middlewares) {
    const card = el("div", `mw-card mw-${item.kind} mw-status-${item.status}`);
    const head = el("div", "mw-head");
    head.append(
      el("span", "mw-name", item.name),
      badge(MW_STATUS[item.status] || item.status, item.status === "in_use" ? "green" : item.status === "absent" ? "" : "amber"),
    );
    card.append(head);
    card.append(el("div", "mw-detail", item.detail));
    const evidence = el("div", "mw-evidence");
    for (const entry of item.evidence.slice(0, 4)) {
      if (entry.file === "配置文件") {
        evidence.append(el("code", "mw-key", entry.label.replace("配置键 ", "")));
      } else {
        evidence.append(sourceButton(entry.file, entry.line, entry.label));
      }
    }
    card.append(evidence);
    middleware.append(card);
  }

  const apps = $("#runtime-apps");
  apps.replaceChildren();
  if (!view.apps.length) {
    apps.append(el("div", "empty", "没有识别到启动类。"));
  } else {
    const head = el("div", "runtime-subhead", "启动类");
    apps.append(head);
    for (const app of view.apps) {
      const chip = el("button", "runtime-app");
      chip.type = "button";
      chip.title = `${app.detail}\n${app.file}:${app.line}`;
      chip.append(el("span", "runtime-app-name", app.label), sourceButton(app.file, app.line, "源码"));
      apps.append(chip);
    }
  }

  const assembly = $("#runtime-assembly");
  assembly.replaceChildren();
  const section = (title: string, hint: string) => {
    const head = el("div", "runtime-subhead", title);
    head.append(el("span", "runtime-subhint", hint));
    assembly.append(head);
  };
  section("定时任务", "按注解静态提取");
  if (!view.scheduled.length) assembly.append(el("div", "runtime-empty", "没有 @Scheduled。"));
  for (const item of view.scheduled.slice(0, 20)) {
    const row = el("div", "runtime-row");
    row.append(sourceButton(item.file, item.line, item.label), el("div", "runtime-row-detail", item.detail));
    assembly.append(row);
  }
  section("消息监听", "Rabbit / Kafka / RocketMQ");
  if (!view.listeners.length) assembly.append(el("div", "runtime-empty", "没有识别到消息监听。"));
  for (const item of view.listeners.slice(0, 20)) {
    const row = el("div", "runtime-row");
    row.append(sourceButton(item.file, item.line, item.label), el("div", "runtime-row-detail", item.detail));
    assembly.append(row);
  }
  section("Feign 客户端", "跨服务调用");
  if (!view.feign.length) assembly.append(el("div", "runtime-empty", "没有 @FeignClient。"));
  for (const item of view.feign.slice(0, 20)) {
    const row = el("div", "runtime-row");
    row.append(sourceButton(item.file, item.line, item.name), el("div", "runtime-row-detail", item.target));
    assembly.append(row);
  }
  section("配置类", "装配入口");
  for (const item of view.configurations.slice(0, 12)) {
    const row = el("div", "runtime-row");
    row.append(sourceButton(item.file, item.line, item.name), el("div", "runtime-row-detail", `${fmt(item.beans)} 个 @Bean`));
    assembly.append(row);
  }

  const files = $("#runtime-files");
  files.replaceChildren();
  if (!view.configs.length) {
    files.append(el("div", "empty", "没有找到 application / bootstrap 配置。"));
  } else {
    for (const file of view.configs.slice(0, 24)) {
      const row = el("div", "runtime-file");
      row.append(
        el("span", "runtime-profile", file.profile),
        sourceButton(file.path, 1, file.path.split("/").slice(-2).join("/")),
      );
      files.append(row);
    }
  }

  const groups = $("#runtime-groups");
  groups.replaceChildren();
  if (!view.groups.length) {
    groups.append(el("div", "empty", "没有解析到配置键。"));
  } else {
    for (const group of view.groups.slice(0, 30)) {
      const details = el("details", "runtime-group");
      const summaryNode = el("summary", "runtime-group-summary");
      summaryNode.append(
        el("code", "runtime-group-name", group.prefix),
        el("span", "runtime-group-count", `${group.keys.length} 键 / ${group.files.length} 文件`),
      );
      details.append(summaryNode);
      const keys = el("div", "runtime-keys");
      for (const key of group.keys) keys.append(el("code", "runtime-key", key));
      details.append(keys);
      groups.append(details);
    }
  }
}

/* ---------- agent change review ---------- */

async function loadCapabilities() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const coverage = await api<Coverage>(`/api/repositories/${repoId}/capabilities`);
    if (state.activeRepoId === repoId) state.coverage = coverage;
  } catch {
    if (state.activeRepoId === repoId) state.coverage = null;
  }
}

async function loadReview(light = false) {
  const repoId = state.activeRepoId;
  if (!repoId || state.reviewSource !== "live") return;
  const seq = ++state.reviewSeq;
  if (light) state.reviewImpactPending = true;
  try {
    const query = light ? "?light=1" : "";
    const report = await api<ReviewReport>(`/api/repositories/${repoId}/review${query}`);
    if (state.activeRepoId !== repoId || state.reviewSource !== "live" || seq !== state.reviewSeq) return;
    if (!light) state.reviewImpactPending = false;
    state.review = report;
    if (!state.reviewPanes.length && state.reviewActivePath && !report.files.some((file) => file.path === state.reviewActivePath)) {
      state.reviewActivePath = null;
      state.reviewDetail = null;
      state.reviewRelatedEntries = [];
    }
    if (state.reviewOpenEntry && !report.entrypoints.some((entry) => entry.id === state.reviewOpenEntry)) {
      state.reviewOpenEntry = null;
    }
    // 没有 Agent 文件变更且当前没有进行中的轮次时，不再留一张空白的“本次变更”：
    // 自动展示最近一次提交，用户手动切回实时变更后不再反复跳转。
    // 进行中的轮次即使暂时没有文件，也保留实时视图，避免遮住正在发生的修改。
    const activeAgentTurn = report.session?.status === "active";
    if (!report.summary.files && !activeAgentTurn && !state.reviewAutoFallback) {
      state.reviewAutoFallback = true;
      if (!state.gitMap) await loadGitMap();
      if (
        state.activeRepoId === repoId &&
        state.reviewSource === "live" &&
        state.gitMap?.commits.length
      ) {
        toast("没有 Agent 文件变更，已展示最近一次提交审阅");
        await setReviewSource("commit");
        return;
      }
    }
    renderReview();
    renderReviewImpactSummary();
    renderDshFeed();
    const key = reviewDossierKey(report);
    if (key !== state.reviewDossierKey) {
      state.reviewDossierKey = key;
      void loadReviewDossier(repoId, "live");
    }
  } catch (error) {
    if (state.activeRepoId !== repoId || state.reviewSource !== "live" || seq !== state.reviewSeq) return;
    state.reviewImpactPending = false;
    const box = $("#review-view");
    if (box) box.replaceChildren(el("div", "error-box", `变更审阅加载失败：${error.message}`));
  }
}

async function loadReviewTurn(
  sessionId: string,
  turn: number,
  initialPath: string | null = null,
) {
  const repoId = state.activeRepoId;
  if (!repoId || state.reviewSource !== "turn") return;
  const seq = ++state.reviewTurnSeq;
  state.reviewTurnSessionId = sessionId;
  state.reviewTurnNumber = turn;
  state.reviewTurnLoading = true;
  state.reviewTurnError = "";
  state.reviewImpactPending = false;
  renderReview();
  renderReviewImpactSummary();
  try {
    const query = new URLSearchParams({ session_id: sessionId, turn: String(turn) });
    const report = await api<ReviewReport>(`/api/repositories/${repoId}/reviews/turn?${query}`);
    if (
      state.activeRepoId !== repoId ||
      state.reviewSource !== "turn" ||
      state.reviewTurnSessionId !== sessionId ||
      state.reviewTurnNumber !== turn ||
      seq !== state.reviewTurnSeq
    ) return;
    state.review = report;
    state.reviewTurnLoading = false;
    renderReview();
    renderReviewImpactSummary();
    renderDshFeed();
    state.reviewDossierKey = reviewDossierKey(report);
    void loadReviewDossier(repoId, "turn");
    const target = initialPath || report.files[0]?.path;
    if (target) openReviewFile(target);
  } catch (error: any) {
    if (
      state.activeRepoId !== repoId ||
      state.reviewSource !== "turn" ||
      seq !== state.reviewTurnSeq
    ) return;
    state.reviewTurnLoading = false;
    state.reviewTurnError = error?.message || "历史轮次审阅加载失败";
    renderReview();
    renderReviewImpactSummary();
  }
}

async function openReviewTurn(turn: DshTurn, initialPath: string | null = null) {
  if (turn.source === "watch" || !turn.turn) {
    openTurnDetailInfo(turn);
    return;
  }
  showView("changes");
  state.reviewTurnSessionId = turn.session_id;
  state.reviewTurnNumber = turn.turn;
  const tab = document.getElementById("review-source-turn");
  if (tab) {
    tab.hidden = false;
    tab.textContent = `第 ${turn.turn} 轮`;
  }
  state.reviewSource = "turn";
  setReviewTabs("turn");
  state.reviewCommitError = "";
  state.reviewTurnError = "";
  state.reviewImpactPending = false;
  state.reviewDossier = null;
  state.reviewDossierLoading = false;
  state.reviewDossierError = "";
  state.reviewDossierKey = "";
  state.review = null;
  state.reviewDetail = null;
  state.reviewPanes = [];
  state.reviewActivePane = null;
  state.reviewActivePath = null;
  state.reviewOpenEntry = null;
  state.reviewRelatedEntries = [];
  await loadReviewTurn(turn.session_id, turn.turn, initialPath);
}

function renderCommitOptions() {
  const select = $("#review-commit-select") as HTMLSelectElement | null;
  if (!select) return;
  const commits = state.gitMap?.commits || [];
  select.replaceChildren();
  if (!commits.length) {
    const option = document.createElement("option");
    option.value = "";
    option.textContent = state.gitMap ? "当前仓库没有可选择的提交" : "正在读取提交历史…";
    select.append(option);
    select.disabled = true;
    return;
  }
  select.disabled = false;
  const selected = state.reviewCommitSha && commits.some((commit) => commit.hash === state.reviewCommitSha)
    ? state.reviewCommitSha
    : commits[0].hash;
  for (const commit of commits) {
    const option = document.createElement("option");
    option.value = commit.hash;
    const date = commit.time ? commit.time.slice(0, 10) : "";
    const summary = commitSummary(commit.hash);
    option.textContent = `${commit.short} · ${commit.subject}${date ? ` · ${date}` : ""}${summary?.cached ? ` · ${summary.time_complexity}` : ""}`;
    option.title = commit.subject;
    option.selected = commit.hash === selected;
    select.append(option);
  }
  if (!state.reviewCommitSha) state.reviewCommitSha = selected;
}

async function loadCommitReview(sha?: string, force = false) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  const commit = sha || state.reviewCommitSha || state.gitMap?.commits[0]?.hash || "";
  if (!commit) {
    state.reviewCommitError = "当前仓库没有可审阅的 Git 提交。";
    renderReview();
    renderReviewImpactSummary();
    return;
  }
  const seq = ++state.reviewCommitSeq;
  state.reviewCommitSha = commit;
  state.reviewCommitLoading = true;
  state.reviewCommitError = "";
  state.reviewDossier = null;
  state.reviewDossierLoading = false;
  state.reviewDossierError = "";
  state.reviewImpactPending = false;
  state.review = null;
  state.reviewDetail = null;
  state.reviewActivePath = null;
  state.reviewPanes = [];
  state.reviewActivePane = null;
  state.reviewOpenEntry = null;
  state.reviewRelatedEntries = [];
  renderReview();
  renderReviewImpactSummary();
  try {
    const query = new URLSearchParams({ sha: commit });
    if (force) query.set("refresh", "true");
    const report = await api<ReviewReport>(`/api/repositories/${repoId}/reviews/commit?${query}`);
    if (state.activeRepoId !== repoId || state.reviewSource !== "commit" || seq !== state.reviewCommitSeq) return;
    state.review = report;
    state.reviewCommitLoading = false;
    state.reviewDossierKey = reviewDossierKey(report);
    renderReview();
    renderReviewImpactSummary();
    void loadReviewDossier(repoId, "commit");
  } catch (error: any) {
    if (state.activeRepoId !== repoId || state.reviewSource !== "commit" || seq !== state.reviewCommitSeq) return;
    state.reviewCommitLoading = false;
    state.reviewCommitError = error.message || "提交审阅加载失败";
    renderReview();
    renderReviewImpactSummary();
  }
}

function reviewDossierKey(report: ReviewReport): string {
  return report.files.map((file) => `${file.path}:${file.added}:${file.deleted}`).join("|");
}

async function loadReviewDossier(repoId: number, source: ReviewSource) {
  const commitSha = source === "commit" ? state.reviewCommitSha : "";
  const turnSession = source === "turn" ? state.reviewTurnSessionId : "";
  const turnNumber = source === "turn" ? state.reviewTurnNumber : null;
  state.reviewDossier = null;
  state.reviewDossierLoading = true;
  state.reviewDossierError = "";
  renderReview();
  try {
    const query = new URLSearchParams();
    if (source === "commit") {
      if (!commitSha) throw new Error("没有选中的提交");
      query.set("sha", commitSha);
    } else if (source === "turn") {
      if (!turnSession || turnNumber === null) throw new Error("没有选中的历史轮次");
      query.set("session_id", turnSession);
      query.set("turn", String(turnNumber));
    }
    const dossier = await api<ChangeDossier>(`/api/repositories/${repoId}/dossier?${query}`);
    if (state.activeRepoId !== repoId || state.reviewSource !== source) return;
    if (source === "commit" && state.reviewCommitSha !== commitSha) return;
    if (source === "turn" && (state.reviewTurnSessionId !== turnSession || state.reviewTurnNumber !== turnNumber)) return;
    state.reviewDossier = dossier;
  } catch (error: any) {
    if (state.activeRepoId !== repoId || state.reviewSource !== source) return;
    state.reviewDossierError = error?.message || "性能画像加载失败";
  } finally {
    if (state.activeRepoId === repoId && state.reviewSource === source) {
      if (source === "commit" && state.reviewCommitSha !== commitSha) return;
      if (source === "turn" && (state.reviewTurnSessionId !== turnSession || state.reviewTurnNumber !== turnNumber)) return;
      state.reviewDossierLoading = false;
      renderReview();
    }
  }
}

function dossierReportUrl(): string | null {
  const repoId = state.activeRepoId;
  if (!repoId) return null;
  const params = new URLSearchParams();
  if (state.reviewSource === "commit") {
    if (!state.reviewCommitSha) return null;
    params.set("sha", state.reviewCommitSha);
  } else if (state.reviewSource === "turn") {
    if (!state.reviewTurnSessionId || state.reviewTurnNumber === null) return null;
    params.set("session_id", state.reviewTurnSessionId);
    params.set("turn", String(state.reviewTurnNumber));
  }
  return `/api/repositories/${repoId}/dossier/report?${params}`;
}

function setReviewTabs(source: ReviewSource) {
  document.querySelectorAll<HTMLElement>("[data-review-source]").forEach((button) => {
    const active = button.dataset.reviewSource === source;
    button.classList.toggle("active", active);
    button.setAttribute("aria-selected", String(active));
  });
  const picker = $("#review-commit-picker");
  if (picker) picker.hidden = source !== "commit";
  const turnTab = document.getElementById("review-source-turn");
  if (turnTab) turnTab.hidden = source !== "turn";
}

async function setReviewSource(source: ReviewSource) {
  state.reviewSource = source;
  setReviewTabs(source);
  state.reviewCommitError = "";
  state.reviewTurnError = "";
  state.reviewImpactPending = false;
  state.reviewDossier = null;
  state.reviewDossierLoading = false;
  state.reviewDossierError = "";
  state.review = null;
  state.reviewDetail = null;
  state.reviewPanes = [];
  state.reviewActivePane = null;
  state.reviewActivePath = null;
  state.reviewOpenEntry = null;
  state.reviewRelatedEntries = [];
  if (source === "live") {
    state.reviewCommitLoading = false;
    state.reviewTurnLoading = false;
    renderReview();
    renderReviewImpactSummary();
    await loadReview();
    await loadDshFeed();
    return;
  }
  if (source === "turn") {
    state.reviewCommitLoading = false;
    state.reviewTurnLoading = true;
    renderReview();
    renderReviewImpactSummary();
    if (state.reviewTurnSessionId && state.reviewTurnNumber !== null) {
      await loadReviewTurn(state.reviewTurnSessionId, state.reviewTurnNumber);
      await loadDshFeed();
    }
    return;
  }
  state.reviewTurnLoading = false;
  await loadGitMap();
  if (state.reviewSource !== "commit") return;
  renderCommitOptions();
  const commits = state.gitMap?.commits || [];
  const sha = state.reviewCommitSha && commits.some((item) => item.hash === state.reviewCommitSha)
    ? state.reviewCommitSha
    : commits[0]?.hash;
  if (sha) await loadCommitReview(sha);
  else {
    state.reviewCommitError = "当前仓库没有可审阅的 Git 提交。";
    renderReview();
    renderReviewImpactSummary();
  }
  await loadDshFeed();
}

function reviewKindLabel(kind: string): string {
  if (kind === "added") return "新增";
  if (kind === "deleted") return "删除";
  if (kind === "renamed") return "重命名";
  return "修改";
}

function reviewSymbolName(name: string): string {
  return name.replace(/^(function|method|class|struct|interface|field|variable|module)\s+/, "");
}

function reviewAttributionLabel(file: ReviewFile): string {
  if (file.attribution === "agent") return "Agent";
  if (file.attribution === "preexisting") return "任务前已有";
  if (file.attribution === "external") return "外部变更";
  if (file.attribution === "watch") return "文件监听";
  if (file.attribution === "commit") return "提交";
  return "未归因";
}

function isWatchReview(session: ReviewSession): boolean {
  return session.agent === "文件监听";
}

const REVIEW_GENERIC_FEATURES = new Set([
  "chat", "agent", "api", "controller", "default", "未命名功能", "未归类",
]);

interface ReviewNamingEntry {
  feature?: string;
  business_goal?: string;
  controller?: string;
  method?: string;
  http_method?: string;
  route?: string;
  path?: string;
}

function reviewEntryRoute(entry: ReviewNamingEntry): string {
  return entry.route || entry.path || "";
}

function reviewEntryActionLabel(entry: ReviewNamingEntry): string {
  const segments = reviewEntryRoute(entry).split("/").filter(Boolean);
  const action = (segments[segments.length - 1] || entry.method || "").toLowerCase();
  const labels: Record<string, string> = {
    answers: "提交用户答案",
    answer: "提交用户答案",
    resume: "恢复对话运行",
    messages: "发送会话消息",
    message: "发送会话消息",
    feedback: "提交回答反馈",
    usage: "查看会话用量",
    sessionusage: "查看会话用量",
    stop: "停止对话运行",
    cancel: "取消对话运行",
    retry: "重试对话运行",
    sessions: "管理对话会话",
    runs: "管理对话运行",
  };
  return labels[action] || "";
}

function reviewFeatureName(entry: ReviewNamingEntry): string {
  const feature = (entry.feature || "").trim();
  if (feature && !REVIEW_GENERIC_FEATURES.has(feature.toLowerCase())) return feature;
  return reviewEntryActionLabel(entry) || `${entry.controller || "入口"} · ${entry.method || entry.http_method || "未归类入口"}`;
}

function reviewEntryGoalLabel(entry: ReviewNamingEntry): string {
  const action = reviewEntryActionLabel(entry);
  if (action) return action;
  const goal = (entry.business_goal || "").trim();
  if (goal && !REVIEW_GENERIC_FEATURES.has(goal.toLowerCase())) return goal;
  const feature = (entry.feature || "").trim();
  if (feature && !REVIEW_GENERIC_FEATURES.has(feature.toLowerCase())) return feature;
  return entry.controller || entry.method || "未归类入口";
}

function reviewMetric(label: string, value: string, hint: string): HTMLElement {
  const card = el("div", "review-metric");
  card.append(el("span", "review-metric-label", label), el("b", "review-metric-value", value), el("span", "review-metric-hint", hint));
  return card;
}

function renderReviewCoverage(): HTMLElement | null {
  const coverage = state.coverage;
  if (!coverage) return null;
  const details = el("details", "review-coverage");
  const summary = el("summary", "review-coverage-summary");
  const partial = coverage.levels.symbols !== "full" || coverage.levels.annotations === "source-only";
  summary.append(
    el("span", "review-coverage-title", "分析覆盖范围"),
    badge(partial ? "部分覆盖" : "完整覆盖", partial ? "amber" : "green"),
    el("span", "review-coverage-scope", coverage.scope || "当前仓库"),
  );
  if (coverage.symbols_files) {
    summary.append(
      el(
        "span",
        "review-coverage-stat",
        `符号 ${fmt(coverage.symbols_with_symbols || 0)}/${fmt(coverage.symbols_files)} 文件`,
      ),
    );
  }
  details.append(summary);
  const levels = el("div", "review-coverage-levels");
  for (const [name, label] of [
    ["symbols", "符号"],
    ["call_graph", "调用链"],
    ["annotations", "注解"],
    ["parameter_bindings", "参数绑定"],
    ["literals", "字面量"],
    ["column_usage", "列使用"],
    ["config", "配置"],
    ["worktree", "工作区"],
    ["runtime", "运行时"],
  ] as const) {
    const level = (coverage.levels as unknown as Record<string, string>)[name] || "unknown";
    const item = el("span", `review-coverage-level ${level}`);
    item.append(el("span", "", label), el("b", "", coverageLevelLabel(level)));
    levels.append(item);
  }
  details.append(levels);
  if (coverage.not_covered?.length) {
    const list = el("ul", "review-coverage-notes");
    for (const note of coverage.not_covered) list.append(el("li", "", note));
    details.append(list);
  }
  if (coverage.unresolved_meaning) {
    details.append(el("p", "review-coverage-note", coverage.unresolved_meaning));
  }
  return details;
}

function coverageLevelLabel(level: string): string {
  const labels: Record<string, string> = {
    full: "完整",
    partial: "部分",
    none: "无",
    unknown: "未知",
    "static-inferred": "静态推断",
    "source-only": "仅源码",
    "source+bytecode": "源码+字节码",
    "source+bytecode-if-built": "有 class 才补",
    "controller-only": "仅 Controller",
    "repo-keys-only": "仓库键",
    "not-checked": "未校验",
  };
  return labels[level] || level;
}

function reviewPolicyBadges(entry: DshTurnEntrypoint): HTMLElement[] {
  const policy = entry.policy;
  if (!policy) return [];
  const badges: HTMLElement[] = [];
  if (policy.auth === "permit_all") {
    const node = badge("免登录", "red");
    node.title = (policy.auth_evidence || []).join("；") || "入口未要求登录";
    badges.push(node);
  } else if (policy.auth === "guarded") {
    const node = badge("需鉴权", "green");
    node.title = (policy.auth_evidence || []).join("；") || "入口有鉴权注解";
    badges.push(node);
  } else if (policy.auth === "unknown") {
    const node = badge("鉴权未知", "amber");
    node.title = (policy.auth_evidence || []).join("；") || "源码中未找到鉴权声明";
    badges.push(node);
  }
  if (policy.transactional) {
    const node = badge("事务", "blue");
    node.title = (policy.transaction_evidence || []).join("；") || "入口带事务注解";
    badges.push(node);
  }
  if (policy.tenant_ignore) badges.push(badge("忽略租户", "amber"));
  if (policy.permissions?.length) {
    const node = badge(`权限 ${policy.permissions.length}`, "");
    node.title = policy.permissions.join("、");
    badges.push(node);
  }
  if (policy.annotations?.length) {
    const bytecode = policy.annotations.filter((annotation) => annotation.from_bytecode).length;
    const node = badge(`注解 ${policy.annotations.length}${bytecode ? ` · 字节码 ${bytecode}` : ""}`, bytecode ? "blue" : "");
    node.title = policy.annotations
      .map((annotation) => `@${annotation.name}${annotation.from_bytecode ? "（字节码）" : "（源码）"}`)
      .join("；");
    badges.push(node);
  }
  if (policy.bytecode_stale) {
    const node = badge("字节码过期", "amber");
    node.title = policy.bytecode_note || "源码比 class 新，未合并字节码注解";
    badges.push(node);
  }
  return badges;
}

function appendReviewCoverage(box: HTMLElement) {
  const coverage = renderReviewCoverage();
  if (coverage) box.append(coverage);
}

function renderReviewOverview() {
  const box = $("#review-overview-body");
  if (!box) return;
  const report = state.review;
  if (!report || (!report.session && !report.commit)) {
    box.replaceChildren(el("div", "empty", "还没有 Agent 会话。" + (state.reviewSource === "commit" ? "选择一个 Git 提交后查看提交审阅。" : "接入 DSH 后，每轮任务开始时会自动固化基线。")));
    return;
  }
  if (report.commit) {
    const commit = report.commit;
    const line = el("div", "review-overview-summary");
    line.append(
      badge("Git Commit", "green"),
      el("b", "", commit.short),
      el("span", "", commit.subject),
      el("span", "diff-add", `+${fmt(report.summary.added)}`),
      el("span", "diff-del", `-${fmt(report.summary.deleted)}`),
      el("span", "", report.impact_coverage === "partial" && !report.summary.entrypoints
        ? "可能受影响 · HTTP 链路未解析"
        : `${report.summary.entrypoints} 个可能影响入口`),
      el("span", "", `${report.summary.tests} 个静态匹配测试`),
    );
    const files = el("div", "review-overview-files");
    for (const file of report.files.slice(0, 3)) {
      files.append(el("span", "review-overview-file", `${reviewKindLabel(file.change_kind)} · ${file.path}`));
    }
    if (report.files.length > 3) files.append(el("span", "review-overview-more", `另有 ${report.files.length - 3} 个文件`));
    box.replaceChildren(line, files);
    appendReviewCoverage(box);
    return;
  }
  const session = report.session!;
  const line = el("div", "review-overview-summary");
  line.append(
    badge(isWatchReview(session) ? (state.liveConnected ? "文件监听 · 实时" : "文件监听") : session.status === "active" ? "进行中" : session.status === "failed" ? "失败" : "已冻结", isWatchReview(session) ? (state.liveConnected ? "green" : "amber") : session.status === "active" ? "amber" : session.status === "failed" ? "red" : "green"),
    el("b", "", `${report.summary.files} 个文件`),
    el("span", "diff-add", `+${fmt(report.summary.added)}`),
    el("span", "diff-del", `-${fmt(report.summary.deleted)}`),
    el("span", "", `${report.summary.entrypoints} 个入口`),
    el("span", "", `${report.summary.tests} 个静态匹配测试`),
  );
  const files = el("div", "review-overview-files");
  for (const file of report.files.slice(0, 3)) {
    files.append(el("span", "review-overview-file", `${reviewKindLabel(file.change_kind)} · ${file.path}`));
  }
  if (report.files.length > 3) files.append(el("span", "review-overview-more", `另有 ${report.files.length - 3} 个文件`));
  box.replaceChildren(line, files);
  appendReviewCoverage(box);
}

function renderReviewEmpty(): HTMLElement {
  const box = el("div", "review-empty-state");
  const status = state.dshStatus;
  const repoEvents = status?.repositories.find((repo) => repo.id === state.activeRepoId)?.events || 0;
  const watching = Boolean(state.overview?.watching || state.liveConnected);
  if (watching) {
    const note = el("div", "review-watch-notice");
    note.append(
      badge(state.liveConnected ? "文件监听 · 实时" : "文件监听", state.liveConnected ? "green" : "amber"),
      el("span", "review-watch-copy", "当前工作区没有未提交变更；修改文件后通过 WebSocket 自动同步，不需要刷新页面。"),
      el("span", "review-watch-hint", "DSH Hook 本轮未上报事件；接入后会自动切换到 Agent 回合归因。"),
    );
    box.append(note);
  }
  if (!status || !status.events) {
    box.append(
      el("div", "empty", watching ? "当前工作区干净，还没有可审阅的变更。" : "还没有收到任何 DSH 事件。Agent 开始一轮修改后，这里会出现任务前基线、文件差异和业务影响。"),
      el("p", "review-empty-hint", watching
        ? "直接在工作区修改代码即可；文件监听会把差异推到这个页面。若希望归因到具体 Agent 回合，再检查 DSH Hook 是否加载、cwd 是否在已登记仓库内。"
        : "如果 DSH 已经在目标仓库写入，通常是 Hook 没有加载，或 DSH 的 cwd 不在已登记仓库内。重启 DSH 客户端后再试；也可以先把 DSH 打开到仓库根目录。"),
    );
  } else if (!repoEvents) {
    box.append(
      el("div", "empty", `本机已有 ${status.events} 条 DSH 事件，但没有归属到当前仓库。`),
      el("p", "review-empty-hint", "检查 DSH 会话 cwd 是否在当前仓库内，或在 Hook 配置里固定 repositoryId。事件按 cwd / 工具路径归属，未归属的事件不会写入这个仓库。"),
    );
  } else {
    box.append(
      el("div", "empty", "当前仓库已有 DSH 事件，但还没有形成审阅会话。"),
      el("p", "review-empty-hint", "确认这一轮发出了 turn_start，并且至少有一个带路径的写入事件；只有 workspace_changes 而没有工具路径时，基线可能来不及建立。"),
    );
  }
  const actions = el("div", "review-empty-actions");
  const setup = el("button", "btn", "检查 DSH 接入");
  setup.type = "button";
  setup.onclick = () => showView("dsh-setup");
  const refresh = el("button", "btn", "刷新");
  refresh.type = "button";
  refresh.onclick = () => {
    void loadReview();
    void loadDshFeed();
  };
  actions.append(setup, refresh);
  box.append(actions);
  return box;
}

/* ---------- review decision helpers ---------- */

const REVIEW_SIDE_EFFECT_KINDS = new Set(["db", "table", "mq", "consumer", "redis", "cache", "external"]);

interface ReviewChangedRef {
  flow: ReviewFlow;
  node: ReviewGraphNode;
}

interface ReviewEvidenceRef {
  node?: ReviewGraphNode;
  flow?: ReviewFlow;
  file?: string;
  line?: number;
  test?: DshTurnTest;
  label: string;
  trigger: string;
  certainty: "confirmed" | "inferred" | "unconfirmed";
}

interface ReviewVerificationItem {
  title: string;
  detail: string;
  status: string;
  statusLabel: string;
  statusTone: string;
  node?: ReviewGraphNode;
  flow?: ReviewFlow;
  test?: DshTurnTest;
}

function reviewNodeStatusLabel(status: string): string {
  return status === "added" ? "新增" : status === "removed" ? "删除" : status === "modified" ? "修改" : status === "unresolved" ? "未解析" : "未变化";
}

function reviewChangedNodes(flow: ReviewFlow | undefined): ReviewGraphNode[] {
  const chart = reviewFlowChart(flow);
  return (chart?.nodes || []).filter((node) =>
    (node.status && node.status !== "unchanged" || node.code_changed || node.certainty_changed)
    && !node.id.startsWith("chart:impact:")
    && !["join", "start", "end", "throw_end"].includes(node.kind));
}

function reviewChangedRefs(report: ReviewReport): ReviewChangedRef[] {
  const refs: ReviewChangedRef[] = [];
  const seen = new Set<string>();
  for (const flow of report.flows) {
    for (const node of reviewChangedNodes(flow)) {
      const key = `${flow.entry_id}|${node.id}`;
      if (seen.has(key)) continue;
      seen.add(key);
      refs.push({ flow, node });
    }
  }
  return refs;
}

function reviewSideEffects(flow: ReviewFlow | undefined): ReviewGraphNode[] {
  const chart = reviewFlowChart(flow);
  return (chart?.nodes || []).filter((node) => REVIEW_SIDE_EFFECT_KINDS.has(node.kind));
}

function reviewSemanticChanges(flow: ReviewFlow | undefined): ReviewGraphNode[] {
  const priority = (node: ReviewGraphNode) => ["decision", "loop", "switch", ...REVIEW_SIDE_EFFECT_KINDS].includes(node.kind) ? 0
    : node.status === "removed" ? 1 : 2;
  return reviewChangedNodes(flow)
    .filter((node) => ["decision", "loop", "switch", "process", "return", "throw", ...REVIEW_SIDE_EFFECT_KINDS].includes(node.kind))
    .sort((left, right) => priority(left) - priority(right));
}

function reviewImpactEntries(report: ReviewReport): DshTurnEntrypoint[] {
  return report.entrypoints.filter((entry) => entry.relation !== "module" && entry.impact_confidence !== "module");
}

function reviewFlowChangedCount(report: ReviewReport): number {
  return report.flows.filter((flow) => reviewChangedNodes(flow).length > 0).length;
}

function reviewChangedSideEffectCount(report: ReviewReport): number {
  const seen = new Set<string>();
  for (const flow of report.flows) {
    for (const node of reviewChangedNodes(flow)) {
      if (!REVIEW_SIDE_EFFECT_KINDS.has(node.kind)) continue;
      seen.add(`${node.file}:${node.line}:${node.title}`);
    }
  }
  return seen.size;
}

function reviewMessagePathCount(report: ReviewReport): number {
  const seen = new Set<string>();
  for (const flow of report.flows) {
    for (const node of reviewChangedNodes(flow)) {
      if (node.kind !== "mq" && node.kind !== "consumer") continue;
      seen.add(`${node.file}:${node.line}:${node.title}`);
    }
  }
  return seen.size;
}

function reviewNodeLabel(node: ReviewGraphNode): string {
  const base = node.title || node.business || reviewChartLabel(node.kind);
  const code = node.code_changed ? (node.code?.[0]?.text || "").trim() : "";
  return code && !base.includes(code) ? `${base} · ${code}` : base;
}

function reviewNodeEvidence(node: ReviewGraphNode): string {
  const firstCode = node.code?.[0]?.text?.trim();
  return [node.file ? `${node.file}:${node.line}` : "", firstCode || node.detail || ""].filter(Boolean).join(" · ");
}

function reviewNodeArtifact(node: ReviewGraphNode): string {
  return node.artifacts?.table || node.artifacts?.topic || node.artifacts?.key || node.artifacts?.queue || node.artifacts?.name || "";
}

function shortSessionId(sessionId: string): string {
  return (sessionId || "").replace(/^session-/, "").slice(0, 8) || "未编号";
}

function reviewExecutionTurns(report: ReviewReport | null): DshTurn[] {
  if (!report || report.commit) return [];
  if (report.session?.agent === "文件监听") return [];
  if (report.session) {
    const current = report.session.turn;
    return state.dshTurns
      .filter((turn) => turn.session_id === report.session!.session_id && turn.source !== "watch" && turn.turn <= current)
      .sort((left, right) => right.turn - left.turn);
  }
  return state.dshTurns.filter((turn) => turn.source !== "watch").slice(0, 1);
}

function reviewVerificationStatus(report: ReviewReport): { status: string; label: string; tone: string; detail: string } {
  const tests = report.tests || [];
  const failed = tests.filter((test) => test.result === "command_failed").length;
  const passed = tests.filter((test) => test.result === "command_passed").length;
  const unknown = tests.filter((test) => test.result === "command_unknown").length;
  if (failed) {
    return { status: "failed", label: "已运行但失败", tone: "red", detail: `${failed} 个关联测试命令失败；命令级结果，不是逐项断言结论。` };
  }
  if (passed) {
    return { status: "passed", label: "已运行且通过（命令级）", tone: "green", detail: `${passed} 个关联测试命令通过；命令通过不等于每个建议项都已覆盖。` };
  }
  if (unknown) {
    return { status: "unknown", label: "已运行但结果未知", tone: "amber", detail: "观察到测试命令，但没有可判定的退出结果。" };
  }
  if (tests.length) {
    return { status: "not_run", label: "未运行", tone: "amber", detail: "静态匹配到测试类/方法，但没有观察到测试命令结果。" };
  }
  return { status: "no_test", label: "未发现对应测试", tone: "", detail: "静态分析没有匹配到测试类或测试方法；这不等于无需验证。" };
}

function reviewVerificationSuggestions(report: ReviewReport): ReviewVerificationItem[] {
  const status = reviewVerificationStatus(report);
  const items: ReviewVerificationItem[] = [];
  const seen = new Set<string>();
  const push = (item: ReviewVerificationItem) => {
    const key = `${item.title}|${item.node?.file || ""}:${item.node?.line || ""}`;
    if (seen.has(key)) return;
    seen.add(key);
    items.push(item);
  };
  const refs = reviewChangedRefs(report).filter((ref) =>
    ["decision", "loop", "switch", ...REVIEW_SIDE_EFFECT_KINDS].includes(ref.node.kind)
    || (ref.node.status === "removed" && ["decision", "loop", "switch", ...REVIEW_SIDE_EFFECT_KINDS].includes(ref.node.kind)));
  refs.sort((left, right) => {
    const score = (node: ReviewGraphNode) => REVIEW_SIDE_EFFECT_KINDS.has(node.kind) ? 0
      : node.status === "removed" ? 1
        : node.kind === "decision" || node.kind === "loop" || node.kind === "switch" ? 2 : 3;
    return score(left.node) - score(right.node);
  });
  for (const ref of refs) {
    const test = report.tests.find((candidate) => candidate.file === ref.node.file);
    if (["decision", "loop", "switch"].includes(ref.node.kind)) {
      push({
        title: `验证分支：${reviewNodeLabel(ref.node).slice(0, 48)}`,
        detail: `分别执行条件成立/不成立两条路径，确认 ${reviewNodeLabel(ref.node)} 的后续步骤、异常出口和状态写入一致。`,
        status: status.status, statusLabel: status.label, statusTone: status.tone,
        node: ref.node, flow: ref.flow, test,
      });
    } else if (["db", "table"].includes(ref.node.kind)) {
      const readOnly = /读取|查询|select|load|read/i.test(`${ref.node.title} ${ref.node.detail}`);
      push({
        title: `验证${readOnly ? "数据读取" : "数据写入"}：${reviewNodeLabel(ref.node).slice(0, 48)}`,
        detail: readOnly
          ? "验证查询条件、空结果、分页/排序和并发更新下的返回一致性，避免读取到中间态。"
          : "验证事务提交与回滚、重复执行/并发幂等，以及失败后状态是否会停留在中间态。",
        status: status.status, statusLabel: status.label, statusTone: status.tone,
        node: ref.node, flow: ref.flow, test,
      });
    } else if (["mq", "consumer"].includes(ref.node.kind)) {
      push({
        title: `验证消息兼容：${reviewNodeLabel(ref.node).slice(0, 48)}`,
        detail: "确认 Topic、消息字段、发送时机和消费者反序列化兼容性；覆盖重复消费和重试。",
        status: status.status, statusLabel: status.label, statusTone: status.tone,
        node: ref.node, flow: ref.flow, test,
      });
    } else if (["redis", "cache"].includes(ref.node.kind)) {
      push({
        title: `验证缓存行为：${reviewNodeLabel(ref.node).slice(0, 48)}`,
        detail: "确认 key、TTL、失效/回源策略和并发更新时的一致性。",
        status: status.status, statusLabel: status.label, statusTone: status.tone,
        node: ref.node, flow: ref.flow, test,
      });
    } else if (ref.node.status === "removed") {
      push({
        title: `确认删除后的兼容性：${reviewNodeLabel(ref.node).slice(0, 48)}`,
        detail: "检查旧行为是否仍被调用方、配置、消息或外部客户端依赖，避免删除后静默降级。",
        status: status.status, statusLabel: status.label, statusTone: status.tone,
        node: ref.node, flow: ref.flow, test,
      });
    }
    if (items.length >= 10) break;
  }
  for (const entry of reviewImpactEntries(report)) {
    if (items.length >= 10) break;
    const flow = report.flows.find((candidate) => candidate.entry_id === entry.id);
    if (!reviewChangedNodes(flow).length) continue;
    push({
      title: `回归入口：${entry.http_method} ${entry.route}`,
      detail: `从入口完整走一遍主流程，重点覆盖 ${reviewSemanticChanges(flow).slice(0, 3).map(reviewNodeLabel).join("、") || "本次变化步骤"}。`,
      status: status.status, statusLabel: status.label, statusTone: status.tone,
      flow, test: report.tests[0],
    });
  }
  return items.slice(0, 10);
}

function reviewRiskEvidence(risk: ReviewRisk, report: ReviewReport): ReviewEvidenceRef | null {
  const title = risk.title || "";
  const files = report.files || [];
  const refs = reviewChangedRefs(report);
  const firstNode = (kinds: string[]) => refs.find((ref) => kinds.includes(ref.node.kind));
  const side = firstNode([...REVIEW_SIDE_EFFECT_KINDS]);
  const branch = firstNode(["decision", "loop", "switch"]);
  const removed = refs.find((ref) => ref.node.status === "removed");
  const unresolvedFlow = report.flows.find((flow) => flow.unresolved > 0);
  const config = files.find((file) => /\.(ya?ml|properties|toml|json)$/i.test(file.path));
  const sql = files.find((file) => /\.sql$/i.test(file.path) || /\/migration\//i.test(file.path));
  const binary = files.find((file) => file.binary);
  if (/没有匹配到 HTTP 业务入口|没有检测到代码变更|可能受影响但链路未解析/.test(title)) {
    const file = files[0];
    return file ? { file: file.path, line: 1, label: file.path, trigger: "变更文件未连接到 HTTP 入口", certainty: "inferred" } : null;
  }
  if (/数据库|SQL/i.test(title)) {
    if (side) return { node: side.node, flow: side.flow, file: side.node.file, line: side.node.line, label: reviewNodeLabel(side.node), trigger: `${reviewNodeStatusLabel(side.node.status)}数据访问 · ${reviewNodeEvidence(side.node)}`, certainty: "inferred" };
    if (sql) return { file: sql.path, line: 1, label: sql.path, trigger: "变更文件包含 SQL/迁移脚本", certainty: "inferred" };
  }
  if (/配置/i.test(title) && config) {
    return { file: config.path, line: 1, label: config.path, trigger: "变更文件包含配置项", certainty: "inferred" };
  }
  if (/删除|入口移除/i.test(title)) {
    const ref = removed;
    if (ref) return { node: ref.node, flow: ref.flow, file: ref.node.file, line: ref.node.line, label: reviewNodeLabel(ref.node), trigger: `删除流程节点 · ${reviewNodeEvidence(ref.node)}`, certainty: "inferred" };
    const file = files.find((candidate) => candidate.change_kind === "deleted");
    if (file) return { file: file.path, line: 1, label: file.path, trigger: "删除文件", certainty: "inferred" };
  }
  if (/未解析/i.test(title)) {
    if (unresolvedFlow) {
      const node = reviewChangedNodes(unresolvedFlow)[0] || reviewFlowChart(unresolvedFlow)?.nodes.find((candidate) => candidate.certainty === "unresolved");
      return { node, flow: unresolvedFlow, file: node?.file, line: node?.line, label: node ? reviewNodeLabel(node) : `${unresolvedFlow.http_method} ${unresolvedFlow.route}`, trigger: `${unresolvedFlow.unresolved} 处未解析调用`, certainty: "inferred" };
    }
  }
  if (/主流程|流程结构|分支/i.test(title)) {
    const ref = branch || refs.find((candidate) => candidate.node.kind === "process");
    if (ref) return { node: ref.node, flow: ref.flow, file: ref.node.file, line: ref.node.line, label: reviewNodeLabel(ref.node), trigger: `${reviewNodeStatusLabel(ref.node.status)}${reviewChartLabel(ref.node.kind)} · ${reviewNodeEvidence(ref.node)}`, certainty: "inferred" };
  }
  if (/测试/i.test(title)) {
    const test = report.tests[0];
    if (test) return { test, file: test.file, line: test.line, label: `${test.class}.${test.method}`, trigger: `静态匹配测试 · ${test.file}:${test.line}`, certainty: test.result === "command_failed" ? "confirmed" : "inferred" };
    const file = files.find((candidate) => candidate.change_kind !== "deleted");
    if (file) return { file: file.path, line: 1, label: `变更文件（非测试）· ${file.path.split("/").pop()}`, trigger: `未匹配到测试文件；这里只列出一个相邻的变更文件作为范围证据`, certainty: "inferred" };
  }
  if (/二进制/i.test(title) && binary) {
    return { file: binary.path, line: 1, label: binary.path, trigger: "二进制文件无法用文本 diff 判断", certainty: "unconfirmed" };
  }
  if (/范围较大|文件较多/i.test(title) && files[0]) {
    return { file: files[0].path, line: 1, label: `${files.length} 个文件`, trigger: "提交涉及文件数量较多", certainty: "inferred" };
  }
  if (/命令失败|审阅失败/i.test(title)) {
    const test = report.tests.find((candidate) => candidate.result === "command_failed");
    if (test) return { test, file: test.file, line: test.line, label: `${test.class}.${test.method}`, trigger: test.command || "测试命令失败", certainty: "confirmed" };
  }
  return null;
}

function reviewRiskSuggestion(risk: ReviewRisk, evidence: ReviewEvidenceRef | null): string {
  const title = risk.title || "";
  if (/数据库|SQL/i.test(title)) return "在事务提交失败、回滚和重复执行场景下验证数据一致性；确认迁移脚本的兼容与回滚顺序。";
  if (/配置/i.test(title)) return "对比各环境配置值和默认值，确认启动、路由、超时与外部依赖行为一致。";
  if (/删除|入口移除/i.test(title)) return "搜索调用方、配置、MQ/外部客户端引用，并为旧行为保留兼容或明确下线窗口。";
  if (/未解析/i.test(title)) return "对未解析调用逐项补源码/Diff 证据，确认实际实现和异常路径后再判断影响。";
  if (/测试/i.test(title)) return "补充或执行覆盖本次变更入口的测试；静态匹配和命令通过都不能替代逐项断言。";
  if (/主流程|流程结构|分支/i.test(title)) return "沿新增/修改条件的 true/false 分支各执行一次，检查异常出口、状态写入和返回结果。";
  if (evidence?.node && REVIEW_SIDE_EFFECT_KINDS.has(evidence.node.kind)) return "验证副作用在成功、失败、重试三种路径下的一致性，并确认可观测日志/指标。";
  return "该项缺少可自动定位的代码证据；请结合下方文件 Diff 人工确认后再决定验证方式。";
}

function reviewBrief(report: ReviewReport): HTMLElement {
  const entries = reviewImpactEntries(report);
  const direct = entries.filter((entry) => (entry.relation || "indirect") === "direct").length;
  const indirect = entries.filter((entry) => (entry.relation || "indirect") === "indirect").length;
  const suggestions = reviewVerificationSuggestions(report);
  const turns = reviewExecutionTurns(report);
  const sideEffects = reviewChangedSideEffectCount(report);
  const messages = reviewMessagePathCount(report);
  const box = el("div", "review-brief");
  const add = (text: string, tone = "") => box.append(el("span", `review-brief-item ${tone}`.trim(), text));
  add(`影响 ${entries.length} 个入口`, entries.length ? "strong" : "");
  add(`直接 ${direct} / 间接 ${indirect}`);
  add(`${reviewFlowChangedCount(report)} 条流程有变化`);
  if (messages) add(`新增/变更 ${messages} 条消息路径`, "amber");
  add(`${sideEffects} 项数据/中间件变化`);
  add(`${suggestions.length} 项验证建议`, suggestions.length ? "amber" : "");
  const agentLabel = report.commit
    ? "Agent 会话未关联"
    : report.session?.agent === "文件监听"
      ? "文件监听 · 无 Agent 轮次"
      : turns.length ? `Agent 共 ${turns.length} 轮` : "Agent 轮次未关联";
  add(agentLabel, turns.length ? "" : "muted");
  box.title = "数字来自本次审阅的入口、流程图变化、关联测试和 DSH 轮次数据；Agent 轮次只统计能关联到当前审阅会话的轮次。";
  return box;
}

function renderReviewBrief(report: ReviewReport): HTMLElement {
  const wrap = el("div", "review-brief-wrap");
  wrap.append(reviewBrief(report));
  return wrap;
}

function reviewEntryFlow(report: ReviewReport, entry: DshTurnEntrypoint): ReviewFlow | undefined {
  return report.flows.find((flow) => flow.entry_id === entry.id);
}

type ReviewLimitCategory = "source" | "coverage" | "flow" | "verification";

interface ReviewLimit {
  category: ReviewLimitCategory;
  label: string;
  detail: string;
  entryId?: string;
}

const REVIEW_LIMIT_LABEL: Record<ReviewLimitCategory, string> = {
  source: "来源缺失",
  coverage: "分析未覆盖",
  flow: "流程不完整",
  verification: "验证状态",
};

function reviewLimitCategoryLabel(category: ReviewLimitCategory, items: ReviewLimit[]): string {
  if (category === "verification" && items.some((item) => /测试未运行|未发现对应测试|结果未知/.test(item.label))) {
    return "验证未执行";
  }
  return REVIEW_LIMIT_LABEL[category];
}

function reviewLimitTone(category: ReviewLimitCategory): string {
  return category === "source" ? "blue" : category === "coverage" ? "amber" : category === "flow" ? "red" : "amber";
}

function reviewEntryLimits(flow: ReviewFlow | undefined): ReviewLimit[] {
  if (!flow) {
    return [{ category: "flow", label: "流程未构建", detail: "没有匹配到这个入口的流程图；无法确认调用路径和业务分支。" }];
  }
  const limits: ReviewLimit[] = [];
  const chart = flow.chart || flow.graph;
  const reasons: string[] = [];
  if (chart?.incomplete) reasons.push("节点预算达到上限");
  if (chart?.truncated) reasons.push("流程节点被截断");
  if (chart?.missing?.length) reasons.push(...chart.missing);
  if (reasons.length) {
    limits.push({
      category: "flow",
      label: "流程信息不完整",
      detail: `只保留已确认的部分流程；${[...new Set(reasons)].join("；")}。`,
    });
  }
  if (flow.unresolved > 0) {
    const unresolved = (chart?.nodes || []).filter((node) => node.certainty === "unresolved" || node.status === "unresolved").slice(0, 2);
    const evidence = unresolved.map((node) => `${node.file ? `${node.file}:${node.line}` : node.title}（${node.certainty === "unresolved" ? "未解析" : "推断"}）`).join("；");
    limits.push({
      category: "flow",
      label: `未解析 ${flow.unresolved} 处`,
      detail: `存在没有解析到源码实现或目标方法的调用关系；这些分支的影响未确认，不能按无影响处理。${evidence ? ` 证据：${evidence}` : ""}`,
    });
  }
  if (flow.before_status === "missing_snapshot") {
    limits.push({
      category: "flow",
      label: "变更前流程不可用",
      detail: "提交的父版本没有可用的流程快照，无法判断节点/连线的增删改；当前只展示变更后的已解析部分。",
    });
  }
  return limits;
}

function reviewRiskCategory(risk: ReviewRisk): ReviewLimitCategory | null {
  const title = risk.title || "";
  if (/没有检测到相关测试|未执行测试|测试命令失败|测试失败/.test(title)) return "verification";
  if (/未解析|解析调用/.test(title)) return "flow";
  if (/没有匹配到.*(入口|HTTP)|没有检测到代码变更|没有找到.*入口|未构建.*入口|可能受影响但链路未解析/.test(title)) return "coverage";
  if (/基线/.test(title)) return "source";
  if (/未归因|Agent 修改/.test(title)) return "source";
  if (/二进制|范围较大|文件较多|截断/.test(title)) return "coverage";
  return null;
}

function reviewCodeRisks(report: ReviewReport): ReviewRisk[] {
  return (report.risks || []).filter((risk) => reviewRiskCategory(risk) === null);
}

function reviewGlobalLimits(report: ReviewReport): ReviewLimit[] {
  const limits: ReviewLimit[] = [];
  const add = (category: ReviewLimitCategory, label: string, detail: string, entryId?: string) => {
    if (!detail) return;
    const key = `${category}|${label}|${entryId || ""}`;
    if (limits.some((item) => `${item.category}|${item.label}|${item.entryId || ""}` === key)) return;
    limits.push({ category, label, detail, entryId });
  };
  const tests = report.tests || [];
  if (report.commit) {
    add("source", "未关联 Agent 会话", "Git 提交没有可验证的 DSH 会话关联；不展示 Agent 轮次、工具调用或虚构执行过程。");
  } else if (report.session) {
    if (report.session.agent === "文件监听") {
      add("source", "文件监听无 Agent 归因", "当前差异来自工作区监听，没有 DSH 工具事件可以归因到 Agent。");
    } else if (state.dshTurns.length && !reviewExecutionTurns(report).length) {
      add("source", "未找到关联 DSH 轮次", "当前审阅会话没有加载到对应的 DSH 轮次；执行过程不做推测。");
    }
    if (!report.session.baseline_complete) {
      add("source", "变更前基线不完整", "任务开始前没有完整保存基线；文件归因和流程对比可能缺少变更前状态。");
    }
    add("source", "原始任务未上报", "DSH 数据没有原始用户任务字段；Agent 轮次中的变更摘要由入口和文件系统归纳，不是用户原话。");
  }
  add("coverage", "静态分析覆盖范围", "当前覆盖已解析的 HTTP 入口，以及源码中带明确注解的定时任务和 MQ 入口；跨仓库调用、未注解消费者、运行时/反射/配置驱动调用未覆盖。");
  if (report.impact_coverage === "partial") {
    add("coverage", "HTTP 影响链路未完全解析", (report.impact_coverage_reasons || []).slice(0, 4).join("；") || "接口/实现或变更符号边界未能消歧，不能判定为 0 影响。");
  }
  if (report.related_entrypoints?.length) {
    add("coverage", `同模块入口 ${report.related_entrypoints.length} 个未计入`, "这些入口与变更文件同模块，但没有调用链或流程节点证据；不按目录关系推断业务影响。");
  }
  if (report.other_entries?.length) {
    add("coverage", `非 HTTP 入口 ${report.other_entries.length} 个`, "只保留源码有明确注解的定时任务/MQ 入口；没有完整 HTTP 调用链，不拼接未确认流程。");
  }
  if (report.summary.unresolved_files) {
    add("coverage", `${report.summary.unresolved_files} 个文件未解析符号`, "文件差异可读，但符号级影响可能缺失；未解析部分不能按无影响处理。");
  }
  if (report.summary.truncated) {
    add("coverage", "入口/文件列表被截断", "分析结果达到数量上限，未列出的入口或文件未覆盖。");
  }
  for (const flow of report.flows) {
    const route = `${flow.http_method} ${flow.route}`;
    for (const limit of reviewEntryLimits(flow)) {
      add(limit.category, `${limit.label} · ${route}`, limit.detail, flow.entry_id);
    }
  }
  const status = reviewVerificationStatus(report);
  if (status.status === "not_run") {
    add("verification", "测试未运行", "静态匹配到测试类/断言，但没有观察到测试命令结果；未运行不等于通过。");
  } else if (status.status === "no_test") {
    add("verification", "未发现对应测试", "静态分析没有匹配到测试类或测试方法；这不等于无需验证，也不等于没有运行时覆盖。");
  } else if (status.status === "unknown") {
    add("verification", "测试结果未知", "观察到测试命令，但没有可判定的退出结果；不能视为已验证。");
  } else if (status.status === "passed") {
    add("verification", "仅命令级通过", "测试命令退出成功只覆盖命令级结果，不代表每条验证建议或断言都被执行。");
  } else if (status.status === "failed") {
    add("verification", "测试命令失败", "已观察到命令失败；这是运行事实，需要查看输出和重跑，不能算通过。");
  }
  for (const risk of report.risks || []) {
    const category = reviewRiskCategory(risk);
    if (!category) continue;
    // 流程/验证/来源已有逐项限制时，不再把同类后端提示重复列一遍。
    if (["source", "flow", "verification"].includes(category) && limits.some((item) => item.category === category)) continue;
    add(category, risk.title, risk.detail);
  }
  return limits;
}

function renderReviewLimitations(report: ReviewReport, firstScreen = false): HTMLElement {
  const items = firstScreen ? reviewFirstScreenLimits(report) : reviewGlobalLimits(report);
  const details = el("details", "review-limitations");
  if (!firstScreen) details.id = "review-limitations";
  details.hidden = firstScreen && !items.length;
  const counts = { source: 0, coverage: 0, flow: 0, verification: 0 };
  for (const item of items) counts[item.category] += 1;
  const summary = el("summary", "review-limitations-summary");
  summary.append(el("b", "", firstScreen ? "分析限制" : "分析覆盖与限制"));
  for (const category of ["source", "coverage", "flow", "verification"] as ReviewLimitCategory[]) {
    if (counts[category]) {
      const label = reviewLimitCategoryLabel(category, items.filter((item) => item.category === category));
      summary.append(badge(`${label} ${counts[category]}`, reviewLimitTone(category)));
    }
  }
  if (!items.length) summary.append(el("span", "review-limitations-empty", "没有记录到额外限制"));
  details.append(summary);
  for (const category of ["source", "coverage", "flow", "verification"] as ReviewLimitCategory[]) {
    const group = items.filter((item) => item.category === category);
    if (!group.length) continue;
    const block = el("div", `review-limit-group category-${category}`);
    block.append(el("div", "review-limit-group-title", reviewLimitCategoryLabel(category, group)));
    for (const item of group) {
      const row = el("div", "review-limit-row");
      row.append(el("b", "", item.label), el("span", "", item.detail));
      if (item.entryId && report.entrypoints.some((entry) => entry.id === item.entryId)) {
        const locate = el("button", "btn btn-compact", "定位入口");
        locate.type = "button";
        locate.onclick = () => {
          const entry = report.entrypoints.find((candidate) => candidate.id === item.entryId);
          if (entry) openReviewEntry(entry);
        };
        row.append(locate);
      }
      block.append(row);
    }
    details.append(block);
  }
  return details;
}

function reviewImpactConclusion(report: ReviewReport): { text: string; tone: string } {
  const entries = reviewImpactEntries(report);
  const symbols = report.summary.symbols || 0;
  const runtimeSymbols = report.files.some((file) =>
    (file.change_symbols || []).some((symbol) => symbol.kind !== "doc"),
  );
  const coveragePartial = report.impact_coverage === "partial";
  if (!entries.length) {
    if (symbols && runtimeSymbols) {
      return {
        text: `找到 ${symbols} 个变更符号，但影响入口未确认；不能据此判定没有影响。`,
        tone: "amber",
      };
    }
    if (symbols) {
      return {
        text: "只发现文档/注释变化，未确认运行时影响入口；仍需结合完整调用链判断。",
        tone: "muted",
      };
    }
    return {
      text: "找到变更文件，但未能映射到变更符号或影响入口；影响未确认，不能按 0 影响处理。",
      tone: "amber",
    };
  }
  const direct = entries.filter((entry) => (entry.relation || "indirect") === "direct").length;
  const indirect = entries.filter((entry) => (entry.relation || "indirect") === "indirect").length;
  const changedFlows = reviewFlowChangedCount(report);
  const text = [] as string[];
  text.push(`变更关联 ${entries.length} 个入口（直接 ${direct} / 间接 ${indirect}）`);
  text.push(changedFlows ? `其中 ${changedFlows} 条主流程有变化` : "主流程未发现结构变化");
  if (coveragePartial) text.push("HTTP 链路未完全解析，仍可能遗漏入口");
  return { text: `${text.join("，")}。`, tone: coveragePartial ? "amber" : "green" };
}


const REVIEW_QUESTIONS: Array<{ id: string; no: number; title: string; action?: string }> = [
  { id: "goal", no: 1, title: "代码目标是什么？" },
  { id: "what_changed", no: 2, title: "改了什么？", action: "files" },
  { id: "how_changed", no: 3, title: "怎么改的？", action: "files" },
  { id: "why", no: 4, title: "为什么这么改？" },
  { id: "impact", no: 5, title: "改了对哪些功能/入口有影响？", action: "impact" },
  { id: "risk", no: 6, title: "改了会产生什么风险？", action: "risk" },
  { id: "reasonableness", no: 7, title: "改动是否合理？" },
  { id: "resources", no: 8, title: "占用资源是多少？" },
  { id: "performance", no: 9, title: "性能指标大概是多少？", action: "performance" },
  { id: "visual", no: 10, title: "使用图文结合并框住重点凸显" },
];

function reviewAnswerTone(status: string): { label: string; tone: string } {
  if (status === "answered") return { label: "已回答", tone: "green" };
  if (status === "partial") return { label: "部分", tone: "amber" };
  return { label: "未知", tone: "blue" };
}

function scrollToReviewSection(id: string) {
  document.getElementById(id)?.scrollIntoView({ block: "start", behavior: "smooth" });
}

function renderReviewQuestionActions(answerId: string, action?: string): HTMLElement | null {
  const row = el("div", "review-question-actions");
  const add = (label: string, run: () => void) => {
    const button = el("button", "btn btn-compact", label);
    button.type = "button";
    button.onclick = run;
    row.append(button);
  };
  if (action === "files") add("查看文件差异", () => scrollToReviewSection("review-files"));
  if (action === "impact") add("查看链路详情", () => {
    setReviewTab("impact");
    requestAnimationFrame(() => scrollToReviewSection("review-impact-summary"));
  });
  if (action === "risk") add("查看完整风险", () => scrollToReviewSection("review-risk"));
  if (action === "performance") add("查看方法明细", () => scrollToReviewSection("review-performance"));
  if (answerId === "visual") add("打开图文报告", () => {
    const url = dossierReportUrl();
    if (url) window.open(url, "_blank", "noopener");
  });
  return row.childElementCount ? row : null;
}

function renderReviewQuestions(): HTMLElement {
  const section = el("section", "review-section review-summary-block review-questions");
  section.id = "review-questions";
  const head = el("div", "review-section-head");
  head.append(
    el("div", "review-section-title", "10 问审阅"),
    badge("开发者视角", "blue"),
    el("span", "review-section-note", "先看结论与证据状态；完整证据在下方对应区块"),
  );
  section.append(head);
  if (state.reviewDossierLoading) {
    section.append(el("div", "review-compact-hint", "正在加载变更档案的 10 个答案…"));
    return section;
  }
  if (state.reviewDossierError) {
    section.append(el("div", "review-compact-hint is-error", `10 问档案加载失败：${state.reviewDossierError}`));
    return section;
  }
  const answers = state.reviewDossier?.answers || [];
  if (!answers.length) {
    section.append(el("div", "review-compact-hint", "当前变更还没有生成 10 问档案；文件差异和链路分析仍可在下方查看。"));
    return section;
  }
  const byId = new Map(answers.map((answer) => [answer.id, answer]));
  const grid = el("div", "review-question-grid");
  for (const question of REVIEW_QUESTIONS) {
    const answer = byId.get(question.id);
    const status = reviewAnswerTone(answer?.status || "unknown");
    const card = el("article", `review-question-card status-${answer?.status || "unknown"}`);
    const top = el("div", "review-question-head");
    top.append(
      el("span", "review-question-no", `Q${question.no}`),
      el("b", "review-question-title", question.title),
      badge(status.label, status.tone),
    );
    card.append(top);
    card.append(el("div", "review-question-text", answer?.text || "没有生成答案。"));
    if (question.id === "resources" && answer) {
      card.append(el("div", "review-question-caveat", "静态计数不是 CPU/峰值 RSS/GC 实测；运行资源未测量。"));
    }
    const action = renderReviewQuestionActions(question.id, question.action);
    if (action) card.append(action);
    if (question.id === "visual") {
      card.classList.add("is-visual");
      const url = dossierReportUrl();
      if (url) {
        const preview = document.createElement("iframe");
        preview.className = "review-question-report-preview";
        preview.src = url;
        preview.loading = "lazy";
        preview.title = "自包含 HTML/SVG 变更报告预览";
        card.append(preview);
      }
    }
    const items = answer?.items || [];
    const evidence = answer?.evidence || [];
    if (items.length || evidence.length) {
      const details = el("details", "review-question-details");
      const counts = [items.length ? `${items.length} 条明细` : "", evidence.length ? `${evidence.length} 条证据` : ""].filter(Boolean).join(" · ");
      details.append(el("summary", "", `展开${counts ? ` · ${counts}` : ""}`));
      if (items.length) {
        const list = el("ul", "review-question-items");
        for (const item of items.slice(0, 6)) list.append(el("li", "", item));
        details.append(list);
      }
      for (const item of evidence.slice(0, 8)) {
        if (item.path) {
          const link = el("button", "review-evidence-link", `${item.kind} · ${item.detail}`);
          link.type = "button";
          link.title = `${item.path}:${item.line}`;
          link.onclick = () => openReviewFile(item.path, item.line);
          details.append(link);
        } else {
          details.append(el("div", "review-question-evidence", `${item.kind} · ${item.detail}`));
        }
      }
      card.append(details);
    }
    grid.append(card);
  }
  section.append(grid);
  return section;
}

function renderReviewConclusion(report: ReviewReport): HTMLElement {
  const section = el("section", "review-conclusion");
  const main = el("div", "review-conclusion-main");
  const conclusion = reviewImpactConclusion(report);
  main.append(el("div", "review-conclusion-kicker", "影响判断"));
  main.append(el("h3", `review-conclusion-title ${conclusion.tone}`, conclusion.text));
  const flags = el("div", "review-conclusion-flags");
  if (!report.commit && report.session) {
    const watch = isWatchReview(report.session);
    flags.append(badge(watch ? "文件监听 · 未归因" : `第 ${report.session.turn || "—"} 轮`, watch ? "amber" : "blue"));
    if (!report.session.baseline_complete) flags.append(badge("基线不完整", "amber"));
    if (report.session.error) flags.append(badge("会话失败", "red"));
  }
  if (report.impact_coverage === "partial") flags.append(badge("链路未完全解析", "amber"));
  if (flags.childElementCount) main.append(flags);
  section.append(main);
  return section;
}

function renderReviewImpactCompact(report: ReviewReport): HTMLElement {
  const section = el("section", "review-section review-summary-block review-impact-compact");
  section.id = "review-impact";
  const entries = reviewImpactEntries(report);
  const head = el("div", "review-section-head");
  head.append(el("div", "review-section-title", entries.length ? `影响范围 · ${entries.length} 个入口` : "影响范围 · 入口未确认"));
  if (entries.length) head.append(el("span", "review-section-note", "点击入口查看完整链路与证据"));
  section.append(head);

  if (!entries.length) {
    const hint = el("div", "review-compact-hint");
    hint.append(
      badge("入口未确认", "amber"),
      el("span", "", report.summary.symbols
        ? "找到变更符号，但未连接到 HTTP 入口；不能按 0 影响处理。"
        : "找到变更文件，但未映射到符号或入口；影响未确认。"),
    );
    section.append(hint);
    return section;
  }

  for (const entry of entries) {
    const flow = reviewEntryFlow(report, entry);
    const row = el("button", "review-impact-line");
    row.type = "button";
    row.setAttribute("aria-label", `${entry.http_method} ${entry.route}，${reviewFeatureName(entry)}，${reviewTraceLabel(entry.relation || "indirect")}，点击查看链路和 Diff 证据`);
    row.title = "查看此入口的主流程、变更节点与 Diff 证据";
    const headLine = el("span", "review-impact-line-head");
    headLine.append(
      el("span", `http-method method-${(entry.http_method || "get").toLowerCase()}`, entry.http_method || "HTTP"),
      el("code", "", entry.route),
      el("span", "review-impact-feature", reviewFeatureName(entry)),
      el("span", `review-trace-badge ${entry.relation || "indirect"}`, reviewTraceLabel(entry.relation || "indirect")),
    );
    row.append(headLine);
    const changes = reviewSemanticChanges(flow).slice(0, 3).map((node) => reviewNodeLabel(node));
    const changeLine = el("span", "review-impact-line-change");
    changeLine.append(
      el("b", "", "关键变化"),
      el("span", "", changes.length ? changes.join("；") : "主流程未定位到具体变化步骤"),
    );
    row.append(changeLine);
    row.onclick = () => openReviewEntry(entry);
    section.append(row);
  }
  const more = el("button", "btn btn-compact review-more-button", "查看链路详情");
  more.type = "button";
  more.onclick = () => setReviewTab("impact");
  section.append(more);
  return section;
}

function reviewComplexityTone(complexity: string): string {
  return /n²|n³|2\^n|n\^k/.test(complexity) ? "amber" : "";
}

function renderReviewPerformance(): HTMLElement {
  const section = el("section", "review-section review-summary-block review-performance");
  section.id = "review-performance";
  const performance = state.reviewDossier?.performance;
  const aggregate = performance?.aggregate;
  const head = el("div", "review-section-head");
  const status = state.reviewDossierLoading
    ? badge("读取中", "blue")
    : state.reviewDossierError
      ? badge("读取失败", "red")
      : aggregate && aggregate.changed_methods
        ? badge("静态推断", aggregate.confidence === "low" ? "amber" : "blue")
        : badge("无方法", "amber");
  head.append(el("div", "review-section-title", "性能画像"), status, badge("AST/CFG", ""), el("span", "review-section-note", "仅改动范围 · 非运行测量"));
  if (state.reviewDossier && !state.reviewDossierLoading) {
    const reportButton = el("button", "btn btn-compact review-performance-report", "图文报告");
    reportButton.type = "button";
    reportButton.title = "打开自包含 HTML + SVG 报告";
    reportButton.onclick = () => {
      const url = dossierReportUrl();
      if (url) window.open(url, "_blank", "noopener");
    };
    head.append(reportButton);
  }
  section.append(head);

  if (state.reviewDossierLoading) {
    section.append(el("div", "review-performance-hint", "正在读取改动方法的时间/空间复杂度…"));
    return section;
  }
  if (state.reviewDossierError) {
    const row = el("div", "review-performance-hint is-error", `性能画像加载失败：${state.reviewDossierError}`);
    const retry = el("button", "btn btn-compact", "重试");
    retry.type = "button";
    retry.onclick = () => {
      const repoId = state.activeRepoId;
      if (repoId) void loadReviewDossier(repoId, state.reviewSource);
    };
    row.append(retry);
    section.append(row);
    return section;
  }
  if (!performance || !aggregate || !aggregate.changed_methods) {
    section.append(el("div", "review-performance-hint", "当前审阅没有映射到可分析的改动方法；无法给出复杂度。需要 hunk → 方法映射成功。"));
    return section;
  }

  const kpis = el("div", "review-performance-kpis");
  const kpi = (label: string, value: string, hint: string, tone = "") => {
    const card = el("div", "review-performance-kpi");
    card.append(
      el("span", "review-performance-kpi-label", label),
      el("b", `review-performance-kpi-value ${tone}`.trim(), value),
      el("span", "review-performance-kpi-hint", hint),
    );
    kpis.append(card);
  };
  kpi("时间复杂度", aggregate.time_complexity, "方法体结构推断", reviewComplexityTone(aggregate.time_complexity));
  kpi("空间复杂度", aggregate.space_complexity, "分配/递归推断", reviewComplexityTone(aggregate.space_complexity));
  kpi("改动方法", String(aggregate.changed_methods), `${aggregate.lines} 行代码`);
  section.append(kpis);

  const methods = el("div", "review-performance-methods");
  for (const method of performance.methods.slice(0, 3)) {
    const row = el("div", "review-performance-method is-clickable");
    row.tabIndex = 0;
    row.setAttribute("role", "button");
    row.title = `在 diff 中定位 ${method.file}:${method.start_line}`;
    const openMethod = () => openReviewFile(method.file, method.start_line);
    row.onclick = openMethod;
    row.onkeydown = (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        openMethod();
      }
    };
    const top = el("div", "review-performance-method-head");
    const change = method.change === "added" ? "新增" : method.change === "removed" ? "删除" : "修改";
    top.append(el("b", "review-performance-method-name", method.name), badge(change, method.change === "removed" ? "amber" : ""));
    const complexity = el("span", "review-performance-method-complexity");
    complexity.append(
      el("span", "", `时间 ${method.time.class}`),
      el("span", "", `空间 ${method.space.class}`),
    );
    top.append(complexity);
    row.append(top);
    row.append(el("div", "review-performance-method-meta", `${method.file}:${method.start_line}–${method.end_line}`));
    const metrics = method.metrics;
    row.append(el("div", "review-performance-metrics", [
      `循环 ${metrics.loops}`,
      `最大嵌套 ${metrics.max_loop_depth}`,
      `分配 ${metrics.allocation_sites}${metrics.allocations_in_loop ? `（循环内 ${metrics.allocations_in_loop}）` : ""}`,
      `DB ${metrics.db_calls}`,
      `IO ${metrics.io_calls}`,
      `锁 ${metrics.locks}`,
      metrics.recursive_calls ? `递归 ${metrics.recursive_calls}` : "",
      metrics.cfg_nodes ? `AST/CFG ${metrics.cfg_nodes}/${metrics.cfg_edges} · 圈复杂度 ${metrics.cfg_cyclomatic}` : "CFG 未生成",
    ].filter(Boolean).join(" · ")));
    row.title = [...method.time.basis || [], ...method.space.basis || []].join("；") || "结构推断";
    row.append(el("div", "review-performance-method-link", "点击定位 diff / 行号"));
    methods.append(row);
  }
  section.append(methods);
  if (performance.methods.length > 3) {
    section.append(el("div", "review-performance-more", `另有 ${performance.methods.length - 3} 个改动方法，展开完整档案查看`));
  }

  const coverage = state.coverage;
  const entries = state.review?.entrypoints || [];
  const annotations = entries.flatMap((entry) => entry.policy?.annotations || []);
  const bytecodeAnnotations = annotations.filter((annotation) => annotation.from_bytecode).length;
  const stale = entries.filter((entry) => entry.policy?.bytecode_stale).length;
  const evidence = el("div", "review-performance-evidence");
  if (coverage) {
    evidence.append(
      el("span", "", `分析覆盖：符号 ${coverageLevelLabel(coverage.levels.symbols)} · 注解 ${coverageLevelLabel(coverage.levels.annotations)} · 调用链 ${coverageLevelLabel(coverage.levels.call_graph)}`),
    );
  }
  if (annotations.length) {
    evidence.append(el("span", "", `入口注解 ${annotations.length} 个${bytecodeAnnotations ? ` · 其中字节码 ${bytecodeAnnotations}` : ""}`));
  }
  if (stale) evidence.append(badge(`字节码过期 ${stale}`, "amber"));
  const confidenceCounts = new Map<string, number>();
  for (const entry of entries) {
    const key = entry.impact_confidence || "unknown";
    confidenceCounts.set(key, (confidenceCounts.get(key) || 0) + 1);
  }
  if (confidenceCounts.size) {
    evidence.append(el("span", "", `影响依据：${[...confidenceCounts.entries()].map(([key, count]) => `${key === "symbol" ? "符号" : key === "file" ? "文件" : key === "graph" ? "流程" : key === "module" ? "模块" : "未知"} ${count}`).join(" · ")}`));
  }
  if (aggregate.cfg_nodes) {
    evidence.append(el("span", "", `CFG 汇总：节点 ${aggregate.cfg_nodes} · 决策 ${aggregate.cfg_decisions} · 循环 ${aggregate.cfg_loops} · 圈复杂度 ${aggregate.cfg_cyclomatic}`));
  }
  if (evidence.childElementCount) section.append(evidence);

  if (annotations.length) {
    const unique = [...new Map(annotations.map((annotation) => [`${annotation.name}|${annotation.from_bytecode ? "bytecode" : "source"}`, annotation])).values()];
    const details = el("details", "review-performance-annotations");
    details.append(el("summary", "", `入口注解证据 · ${unique.length} 个（源码/字节码已标注）`));
    const chips = annotationChips(unique);
    if (chips) details.append(chips);
    section.append(details);
  }

  const methodEvidence = performance.methods.flatMap((method) => method.evidence || []);
  if (methodEvidence.length) {
    const details = el("details", "review-performance-annotations");
    details.append(el("summary", "", `AST/CFG 证据 · ${methodEvidence.length} 条（点击定位源码）`));
    const list = el("ul", "review-performance-answer-items");
    for (const item of methodEvidence.slice(0, 16)) {
      const row = el("li", "");
      if (item.path) {
        const link = el("button", "review-evidence-link", `${item.kind} · ${item.detail}`);
        link.type = "button";
        link.title = `${item.path}:${item.line}`;
        link.onclick = () => openReviewFile(item.path, item.line);
        row.append(link, el("span", "review-evidence-path", ` ${item.path.split("/").pop()}:${item.line}`));
      } else {
        row.append(el("span", "", `${item.kind} · ${item.detail}`));
      }
      list.append(row);
    }
    details.append(list);
    section.append(details);
  }

  section.append(el("div", "review-performance-note", "复杂度来自方法体的循环、递归和分配结构，不是实测；本页不展示需要运行才能得到的 CPU/RSS/GC。"));
  return section;
}

function renderReviewRiskCompact(report: ReviewReport): HTMLElement {
  const section = el("section", "review-section review-summary-block review-risk-compact");
  section.id = "review-risk";
  const risks = [...reviewCodeRisks(report)].sort((left, right) => {
    const rank = (level: string) => level === "high" ? 0 : level === "medium" ? 1 : level === "low" ? 2 : 3;
    return rank(left.level) - rank(right.level);
  });
  const verification = reviewVerificationStatus(report);
  const head = el("div", "review-section-head");
  head.append(el("div", "review-section-title", "风险与验证"));
  section.append(head);
  if (!risks.length) {
    section.append(el("div", "review-compact-hint is-clear", "未发现可定位风险"));
  } else {
    for (const risk of risks.slice(0, 3)) {
      const evidence = reviewRiskEvidence(risk, report);
      const row = el("div", "review-risk-line");
      const top = el("div", "review-risk-line-main");
      top.append(
        badge(risk.level === "high" ? "高" : risk.level === "medium" ? "中" : risk.level === "low" ? "低" : "信息", risk.level === "high" ? "red" : risk.level === "medium" ? "amber" : risk.level === "low" ? "" : "blue"),
        el("b", "", risk.title),
      );
      row.append(top);
      if (evidence) {
        const locate = el("button", "review-locate-link", "定位证据");
        locate.type = "button";
        locate.onclick = () => openRiskEvidence(evidence);
        row.append(locate);
      }
      section.append(row);
    }
    if (risks.length > 3) section.append(el("div", "review-more-line", `另有 ${risks.length - 3} 项风险，展开下方完整审阅查看。`));
  }
  const verify = el("div", "review-verification-line");
  verify.append(el("span", "", "测试状态"), badge(verification.label, verification.tone));
  section.append(verify);

  const details = el("details", "review-risk-full");
  details.append(el("summary", "", "查看完整风险、验证建议与关联测试"));
  details.append(renderReviewRiskVerification(report));
  section.append(details);
  return section;
}

function reviewFirstScreenLimits(report: ReviewReport): ReviewLimit[] {
  const items = reviewGlobalLimits(report);
  const entries = reviewImpactEntries(report);
  const coveragePartial = report.impact_coverage === "partial";
  return items.filter((item) => {
    if (item.category === "verification") return false;
    if (item.category === "source") {
      if (/未关联 Agent|原始任务未上报|文件监听无 Agent/.test(item.label)) return false;
      return !entries.length || /基线/.test(item.label);
    }
    if (item.category === "coverage") {
      if (item.label === "静态分析覆盖范围") return false;
      if (!entries.length) return true;
      return coveragePartial && /未完全解析|未解析|同模块|非 HTTP|截断|文件未解析/.test(item.label);
    }
    if (item.category === "flow") return Boolean(item.entryId);
    return false;
  });
}

function renderReviewImpactEntry(report: ReviewReport, entry: DshTurnEntrypoint): HTMLElement {
  const flow = reviewEntryFlow(report, entry);
  const changed = reviewChangedNodes(flow);
  const limits = reviewEntryLimits(flow);
  const side = reviewSideEffects(flow);
  const changedSide = changed.filter((node) => REVIEW_SIDE_EFFECT_KINDS.has(node.kind));
  const relatedFiles = [...new Set(changed.map((node) => node.file).filter(Boolean))];
  const relation = entry.relation || "indirect";
  const row = el("div", "review-impact-row");
  const main = el("button", "review-impact-entry");
  main.type = "button";
  const head = el("span", "review-impact-entry-main");
  head.append(
    el("span", `http-method method-${(entry.http_method || "get").toLowerCase()}`, entry.http_method || "HTTP"),
    el("code", "", entry.route),
    el("span", "review-impact-feature", reviewFeatureName(entry)),
  );
  const meta = el("span", "review-impact-entry-meta");
  meta.append(
    el("span", `review-trace-badge ${relation}`, reviewTraceLabel(relation as ReviewTraceRelation)),
    el("span", "review-impact-confidence", `依据：${entry.impact_confidence === "symbol" ? "源码符号" : entry.impact_confidence === "file" ? "文件级" : entry.impact_confidence === "graph" ? "流程结构" : "推断"}`),
    el("span", "", `变更节点 ${changed.length} · 副作用 ${changedSide.length}/${side.length}`),
    ...reviewPolicyBadges(entry),
  );
  for (const limit of limits.slice(0, 3)) {
    const tag = el("span", `review-entry-limit category-${limit.category}`, limit.label);
    tag.title = limit.detail;
    meta.append(tag);
  }
  main.append(head, meta);
  main.onclick = () => openReviewEntry(entry);
  row.append(main);

  const chain = el("div", "review-impact-chain");
  const step = (label: string, value: string, node?: ReviewGraphNode) => {
    const item = el("div", "review-chain-step");
    item.append(el("span", "review-chain-label", label));
    if (node) {
      const link = el("button", "review-chain-link");
      link.type = "button";
      link.textContent = value;
      link.title = reviewNodeEvidence(node);
      link.onclick = () => focusImpactNode(entry.id, node);
      item.append(link);
    } else {
      item.append(el("span", "review-chain-value", value));
    }
    chain.append(item);
  };
  const firstChanged = changed[0];
  const trace = reviewEntryTrace(entry, flow);
  const changedPath = trace.changedFile || relatedFiles[0] || entry.file;
  step("变更代码", changedPath ? changedPath.split("/").pop() || changedPath : "未定位", firstChanged);
  step("业务步骤/条件", changed.slice(0, 2).map(reviewNodeLabel).join(" → ") || "未定位到具体节点", changed[0]);
  step("入口", `${entry.http_method} ${entry.route}`);
  const sideLabels = (changedSide.length ? changedSide : side).slice(0, 3).map((node) => {
    const artifact = node.artifacts?.topic || node.artifacts?.table || node.artifacts?.key || "";
    return `${reviewChartLabel(node.kind)}${artifact ? ` ${artifact}` : ""}`;
  });
  step("副作用", sideLabels.join(" · ") || "未观察到数据库/MQ/Redis 变化");
  row.append(chain);
  const pathHops = trace.hops.slice().reverse().filter((hop) => hop.kind !== "entry");
  const hopPath = pathHops.map((hop) => hop.title).filter(Boolean);
  if (hopPath.length > 1) {
    const pathLine = el("div", "review-entry-callchain");
    pathLine.append(el("span", "review-impact-list-label", "调用链"));
    for (const hop of pathHops) {
      const fileLine = (hop.evidence || "").match(/^([^:]+):(\d+)/);
      if (!hop.title) continue;
      const link = el("button", "review-chain-link", hop.title);
      link.type = "button";
      link.title = hop.detail || hop.evidence || hop.title;
      link.onclick = (event) => {
        event.stopPropagation();
        if (fileLine) openSource(fileLine[1], Number(fileLine[2]));
      };
      pathLine.append(link);
    }
    row.append(pathLine);
  }

  if (limits.length) {
    const limitBox = el("div", "review-entry-limit-detail");
    for (const limit of limits) {
      const line = el("div", `review-entry-limit-line category-${limit.category}`);
      line.append(el("b", "", limit.label), el("span", "", limit.detail));
      limitBox.append(line);
    }
    row.append(limitBox);
  }

  const keyChanges = reviewSemanticChanges(flow).slice(0, 8);
  if (keyChanges.length) {
    const changes = el("div", "review-impact-changes");
    changes.append(el("span", "review-impact-list-label", "关键变化"));
    for (const node of keyChanges) {
      const chip = el("button", `review-change-chip status-${node.status} kind-${node.kind}`);
      chip.type = "button";
      chip.title = reviewNodeEvidence(node);
      chip.append(
        el("b", "", reviewNodeStatusLabel(node.status)),
        el("span", "", reviewChartLabel(node.kind)),
        el("span", "review-change-label", reviewNodeLabel(node)),
      );
      chip.onclick = () => focusImpactNode(entry.id, node);
      changes.append(chip);
    }
    row.append(changes);
  }

  const sideNodes = [
    ...changedSide,
    ...side.filter((node) => !changedSide.some((changedNode) => changedNode.id === node.id)),
  ].slice(0, 8);
  if (sideNodes.length) {
    const effects = el("div", "review-impact-sideeffects");
    effects.append(el("span", "review-impact-list-label", "数据/中间件"));
    for (const node of sideNodes) {
      const chip = el("button", `review-change-chip side-effect status-${node.status} kind-${node.kind}`);
      chip.type = "button";
      chip.title = reviewNodeEvidence(node);
      const artifact = reviewNodeArtifact(node);
      chip.append(
        el("b", "", reviewNodeStatusLabel(node.status)),
        el("span", "", `${reviewChartLabel(node.kind)}${artifact ? ` · ${artifact}` : ""}`),
      );
      chip.onclick = () => focusImpactNode(entry.id, node);
      effects.append(chip);
    }
    row.append(effects);
  }

  if (entry.reason) {
    const evidence = el("div", "review-impact-reason");
    evidence.append(el("b", "", entry.reason));
    row.append(evidence);
  }
  const actions = el("div", "review-impact-actions");
  const flowButton = el("button", "btn btn-compact", "定位流程图");
  flowButton.type = "button";
  flowButton.onclick = () => {
    openReviewEntry(entry);
    state.reviewGraphFlowId = entry.id;
    state.reviewGraphNodeId = null;
    state.reviewGraphMode = "changes";
    renderReview();
  };
  const diffFile = relatedFiles.find((path) => report.files.some((file) => file.path === path));
  if (diffFile) {
    const diffButton = el("button", "btn btn-compact", "打开首个 Diff");
    diffButton.type = "button";
    diffButton.onclick = () => openReviewFile(diffFile);
    actions.append(diffButton);
  }
  actions.append(flowButton);
  row.append(actions);
  return row;
}

function renderReviewImpactScope(report: ReviewReport): HTMLElement {
  const section = el("section", "review-section review-impact-scope");
  section.id = "review-impact-scope";
  const head = el("div", "review-section-head");
  const entries = reviewImpactEntries(report);
  const direct = entries.filter((entry) => (entry.relation || "indirect") === "direct").length;
  const indirect = entries.filter((entry) => (entry.relation || "indirect") === "indirect").length;
  head.append(
    el("div", "review-section-title", `影响范围 · ${entries.length} 个入口`),
    badge(`直接 ${direct}`, direct ? "green" : ""),
    badge(`间接 ${indirect}`, indirect ? "amber" : ""),
  );
  section.append(head);
  section.append(el("div", "review-section-note", "按业务功能聚合；默认只看摘要，展开后沿“变更代码 → 业务步骤/条件 → 入口 → 副作用”核对。证据不足的入口只标为推断，不按同模块强行断言。"));
  const coverage = el("div", "review-scope-line");
  coverage.append(
    el("b", "", "覆盖范围"),
    el("span", "", "已解析 HTTP 入口 + 源码有明确注解的定时任务/MQ；跨仓库、未注解消费者和运行时链路未覆盖。"),
  );
  section.append(coverage);

  if (!entries.length) {
    section.append(el("div", "review-empty", report.summary.symbols
      ? "已找到变更符号，但没有连接到 HTTP 入口；这不代表没有影响，定时任务、MQ 消费者、内部任务或跨仓库调用可能未覆盖。"
      : "已找到变更文件，但未能映射到变更符号或 HTTP 入口；未解析行段保留在文件差异中，不能据此判定没有影响。"));
  } else {
    const groups = new Map<string, DshTurnEntrypoint[]>();
    for (const entry of entries) {
      const key = reviewFeatureName(entry);
      const list = groups.get(key) || [];
      list.push(entry);
      groups.set(key, list);
    }
    for (const [feature, entries] of groups) {
      const details = el("details", "review-impact-group");
      const changed = entries.reduce((total, entry) => total + reviewChangedNodes(reviewEntryFlow(report, entry)).length, 0);
      const sideEffects = new Set<string>();
      const changedSideEffects = new Set<string>();
      const entryLimitCount = entries.reduce((total, entry) => total + reviewEntryLimits(reviewEntryFlow(report, entry)).length, 0);
      for (const entry of entries) {
        const flow = reviewEntryFlow(report, entry);
        for (const node of reviewSideEffects(flow)) sideEffects.add(`${node.file}:${node.line}:${node.title}`);
        for (const node of reviewChangedNodes(flow)) {
          if (REVIEW_SIDE_EFFECT_KINDS.has(node.kind)) changedSideEffects.add(`${node.file}:${node.line}:${node.title}`);
        }
      }
      details.open = entries.some((entry) => state.reviewOpenEntry === entry.id);
      const summary = el("summary", "review-impact-group-summary");
      summary.append(
        el("b", "", feature),
        el("span", "", `${entries.length} 个入口 · ${changed} 个变更节点 · ${sideEffects.size} 项相关副作用（${changedSideEffects.size} 项变化）`),
      );
      if (entryLimitCount) summary.append(el("span", "review-impact-group-limit", `流程/覆盖限制 ${entryLimitCount}`));
      summary.append(el("span", "review-impact-group-hint", "展开核对链路"));
      details.append(summary);
      for (const entry of entries) details.append(renderReviewImpactEntry(report, entry));
      section.append(details);
    }
  }

  const otherEntries = report.other_entries || [];
  if (otherEntries.length) section.append(renderReviewOtherEntries(otherEntries));
  const related = report.related_entrypoints || [];
  if (related.length) {
    const details = el("details", "review-related-entries");
    details.append(el("summary", "", `同模块相关但无调用证据 · ${related.length}（不计入影响范围）`));
    details.append(el("div", "review-symbol-hint", "这些入口与变更文件同模块，但流程图节点和连线没有命中变更符号；目录关系不能当成业务影响。"));
    for (const entry of related.slice(0, 8)) {
      const row = el("div", "review-related-entry");
      row.append(
        el("span", `http-method method-${(entry.http_method || "get").toLowerCase()}`, entry.http_method || "HTTP"),
        el("code", "", entry.route),
        el("span", "", entry.impact_evidence || entry.reason),
      );
      details.append(row);
    }
    section.append(details);
  }
  section.append(renderReviewLimitations(report));
  return section;
}

function openRiskEvidence(evidence: ReviewEvidenceRef | null) {
  if (!evidence) {
    toast("没有可定位的代码证据，请结合文件 Diff 人工确认", true);
    return;
  }
  if (evidence.node && evidence.flow) {
    focusImpactNode(evidence.flow.entry_id, evidence.node);
    return;
  }
  if (evidence.test) {
    openSource(evidence.test.file, evidence.test.line);
    return;
  }
  if (evidence.file) {
    if (state.review?.files.some((file) => file.path === evidence.file)) openReviewFile(evidence.file);
    else openSource(evidence.file, evidence.line || 1);
    return;
  }
  toast("证据只到流程级，未定位到文件或行号", true);
}

function renderReviewRiskVerification(report: ReviewReport): HTMLElement {
  const section = el("section", "review-section review-risk-verify");
  section.id = "review-risk-verify";
  const suggestions = reviewVerificationSuggestions(report);
  const codeRisks = reviewCodeRisks(report);
  const verification = reviewVerificationStatus(report);
  const head = el("div", "review-section-head");
  head.append(
    el("div", "review-section-title", "风险与验证建议"),
    badge(`代码风险 ${codeRisks.length}`, codeRisks.some((risk) => risk.level === "high") ? "red" : codeRisks.length ? "amber" : ""),
    badge(`${suggestions.length} 项验证建议`, suggestions.length ? "blue" : ""),
  );
  section.append(head);
  section.append(el("div", "review-section-note", "风险是静态代码证据触发的审阅项，不等于已确认缺陷；验证状态只来自已观察到的测试命令结果。"));

  const riskHead = el("div", "review-subhead");
  riskHead.append(el("b", "", "检测到的风险"), el("span", "", "按代码证据定位，不生成泛化条目"));
  section.append(riskHead);
  if (!codeRisks.length) {
    section.append(el("div", "review-empty", "没有检测到有代码证据的风险；来源缺失、覆盖边界和流程不完整单独列在“分析覆盖与限制”，不混入代码风险。"));
  }
  for (const risk of codeRisks) {
    const evidence = reviewRiskEvidence(risk, report);
    const card = el("div", `review-risk review-risk-${risk.level}`);
    const top = el("div", "review-risk-head");
    top.append(
      badge(risk.level === "high" ? "高" : risk.level === "medium" ? "中" : risk.level === "low" ? "低" : "信息", risk.level === "high" ? "red" : risk.level === "medium" ? "amber" : risk.level === "low" ? "" : "blue"),
      el("b", "", risk.title),
      badge(evidence?.certainty === "confirmed" ? "命令/运行事实" : evidence?.certainty === "inferred" ? "静态推断" : "待确认", evidence?.certainty === "confirmed" ? "red" : evidence?.certainty === "inferred" ? "amber" : "blue"),
    );
    card.append(top);
    card.append(el("div", "review-risk-detail", risk.detail));
    const evidenceRow = el("div", "review-risk-evidence");
    if (evidence) {
      evidenceRow.append(
        el("span", "review-risk-evidence-label", "代码证据"),
        el("code", "", evidence.label || evidence.file || "流程级"),
        el("span", "", evidence.trigger),
      );
      const locate = el("button", "btn btn-compact", "定位证据");
      locate.type = "button";
      locate.onclick = () => openRiskEvidence(evidence);
      evidenceRow.append(locate);
    } else {
      evidenceRow.append(el("span", "review-risk-evidence-label", "代码证据"), el("span", "", "未定位到具体文件/行号；该项需人工确认，不自动生成验证结论。"));
    }
    card.append(evidenceRow);
    card.append(el("div", "review-risk-suggestion", `建议：${reviewRiskSuggestion(risk, evidence)}`));
    section.append(card);
  }

  const verificationLine = el("div", "review-verification-status");
  verificationLine.append(
    el("b", "", "验证状态"),
    badge(verification.label, verification.tone),
    el("span", "", verification.detail),
  );
  section.append(verificationLine);

  const verifyHead = el("div", "review-subhead");
  verifyHead.append(el("b", "", "建议验证"), el("span", "", "具体检查项；状态不是静态推断"));
  section.append(verifyHead);
  if (!suggestions.length) {
    section.append(el("div", "review-empty", "本次没有从代码变化中生成可执行的验证建议；仍需结合文件 Diff 人工确认。"));
  }
  const verificationCard = (item: ReviewVerificationItem): HTMLElement => {
    const card = el("div", "review-verify");
    const top = el("div", "review-verify-head");
    top.append(el("b", "", item.title), badge(item.statusLabel, item.statusTone));
    card.append(top);
    card.append(el("div", "review-verify-detail", item.detail));
    if (item.node) {
      const row = el("div", "review-verify-evidence");
      row.append(
        el("code", "", `${item.node.file}:${item.node.line}`),
        el("span", "", `${reviewNodeStatusLabel(item.node.status)}${reviewChartLabel(item.node.kind)} · ${reviewNodeLabel(item.node)}`),
      );
      const locate = el("button", "btn btn-compact", "定位节点");
      locate.type = "button";
      locate.onclick = () => focusImpactNode(item.flow?.entry_id || "", item.node!);
      row.append(locate);
      card.append(row);
    }
    if (item.status === "no_test") card.append(el("div", "review-verify-note", "静态分析没有找到对应测试；不能据此判定无需测试或已经通过。"));
    else if (item.status === "not_run") card.append(el("div", "review-verify-note", "找到测试类/断言，但没有观察到测试命令结果；未运行不等于失败。"));
    else if (item.status === "passed") card.append(el("div", "review-verify-note", "仅代表关联测试命令退出成功，不逐项证明该建议的断言都覆盖。"));
    else if (item.status === "failed") card.append(el("div", "review-verify-note", "测试命令失败是运行事实，需要查看输出并重跑。"));
    return card;
  };
  for (const item of suggestions.slice(0, 3)) section.append(verificationCard(item));
  if (suggestions.length > 3) {
    const more = el("details", "review-verify-more");
    more.append(el("summary", "", `其余 ${suggestions.length - 3} 项验证建议（展开）`));
    for (const item of suggestions.slice(3)) more.append(verificationCard(item));
    section.append(more);
  }

  const tests = report.tests || [];
  const testDetails = el("details", "review-verify-tests");
  const status = reviewVerificationStatus(report);
  testDetails.append(el("summary", "", `关联测试 · ${tests.length} · ${status.label}`));
  if (tests.length) {
    testDetails.append(el("div", "review-tests-note", "测试类和断言来自源码静态提取；命令通过是整轮命令级结果，不是逐用例通过。"));
    for (const test of tests) testDetails.append(renderReviewTest(test));
  } else {
    testDetails.append(el("div", "review-empty", "静态分析没有匹配到测试类或测试方法；这不代表没有测试覆盖，也不代表无需回归。"));
  }
  section.append(testDetails);
  if (report.notes.length) {
    const notes = el("details", "review-notes-inline");
    notes.append(el("summary", "", `审阅提示 · ${report.notes.length}`));
    for (const note of report.notes) notes.append(el("div", "review-note", note));
    section.append(notes);
  }
  return section;
}

function focusImpactNode(entryId: string, node: ReviewGraphNode) {
  const entry = state.review?.entrypoints.find((candidate) => candidate.id === entryId);
  if (!entry) return;
  if (state.reviewOpenEntry !== entryId) {
    state.reviewOpenEntry = null;
    openReviewEntry(entry);
  }
  state.reviewGraphFlowId = entryId;
  state.reviewGraphNodeId = node.id;
  state.reviewGraphMode = "changes";
  renderReview();
  requestAnimationFrame(() => {
    const target = [...document.querySelectorAll<HTMLElement>("[data-review-node]")]
      .find((candidate) => candidate.dataset.reviewNode === node.id);
    target?.scrollIntoView({ block: "center", behavior: "smooth" });
  });
}

function renderReview() {
  renderReviewOverview();
  const box = $("#review-view");
  if (!box) return;
  const report = state.review;
  const sub = $("#review-sub");
  const isCommit = state.reviewSource === "commit" || Boolean(report?.commit);
  const isHistory = state.reviewSource === "turn";
  const commit = report?.commit || null;
  const session = report?.session || null;
  const title = $("#review-title");
  const eyebrow = $("#review-eyebrow");
  if (title) {
    title.textContent = isCommit
      ? "提交审阅"
      : isHistory
        ? `历史轮次 · 第 ${state.reviewTurnNumber ?? report?.session?.turn ?? "—"} 轮`
        : "本次变更";
  }
  if (eyebrow) {
    eyebrow.textContent = isCommit ? "提交差异" : isHistory ? "历史回合" : "任务差异";
  }
  if (state.reviewSource === "turn" && state.reviewTurnLoading) {
    if (sub) sub.textContent = `正在读取第 ${state.reviewTurnNumber ?? "—"} 轮的冻结审阅快照…`;
    box.replaceChildren(el("div", "review-loading", "正在加载这一轮的文件、主流程和影响分析…"));
    return;
  }
  if (state.reviewSource === "turn" && state.reviewTurnError) {
    if (sub) sub.textContent = "历史轮次加载失败";
    const error = el("div", "review-empty-state");
    error.append(el("div", "error-box", state.reviewTurnError));
    const actions = el("div", "review-empty-actions");
    const retry = el("button", "btn", "重试");
    retry.type = "button";
    retry.onclick = () => {
      if (state.reviewTurnSessionId && state.reviewTurnNumber !== null) {
        void loadReviewTurn(state.reviewTurnSessionId, state.reviewTurnNumber);
      }
    };
    actions.append(retry);
    error.append(actions);
    box.replaceChildren(error);
    return;
  }
  if (state.reviewSource === "commit" && state.reviewCommitLoading) {
    if (sub) sub.textContent = "正在读取父提交与目标提交的源码快照，构建主流程对比…";
    box.replaceChildren(el("div", "review-loading", "正在分析这个提交：文件 diff、父/目标流程快照和风险…"));
    return;
  }
  if (state.reviewSource === "commit" && state.reviewCommitError) {
    if (sub) sub.textContent = "提交审阅加载失败";
    const error = el("div", "review-empty-state");
    error.append(el("div", "error-box", state.reviewCommitError));
    const actions = el("div", "review-empty-actions");
    const retry = el("button", "btn", "重试");
    retry.type = "button";
    retry.onclick = () => void loadCommitReview(state.reviewCommitSha || undefined);
    actions.append(retry);
    error.append(actions);
    box.replaceChildren(error);
    return;
  }
  if (!report || (!session && !commit)) {
    if (sub) {
      sub.textContent = isCommit
        ? "选择一个 Git 提交查看"
        : isHistory
          ? "选择左侧历史轮次查看冻结审阅"
          : state.dshStatus?.events
            ? "等待当前仓库的 Agent 回合…"
            : "等待 DSH Hook…";
    }
    box.replaceChildren(
      isCommit
        ? el("div", "review-empty", "选择上方提交后查看代码 diff、主流程变化、风险和可能影响的入口。")
        : isHistory
          ? el("div", "review-empty", "从左侧 DSH 历史轮次点击“查看”，会在这里加载该轮文件、diff、影响与流程对比。")
          : renderReviewEmpty(),
    );
    return;
  }
  const watch = session ? isWatchReview(session) : false;
  const liveLabel = state.liveConnected ? "实时同步" : "等待实时连接";
  const syncedAt = state.lastLiveAt ? fmtClock(state.lastLiveAt) : "";
  if (sub) {
    if (isCommit && commit) {
      const when = commit.time ? commit.time.replace("T", " ").slice(0, 19) : "";
      sub.textContent = `Git Commit · ${commit.short} · ${commit.author}${when ? ` · ${when}` : ""} · 父提交 ${commit.parents[0]?.slice(0, 8) || "无（根提交）"}`;
    } else if (session) {
      const stateLabel = watch
        ? `${liveLabel}${syncedAt ? ` · ${syncedAt}` : ""}`
        : isHistory
          ? "历史冻结快照"
          : session.status === "active" ? "进行中" : session.status === "finalizing" ? "正在生成影响" : session.status === "failed" ? "失败" : "已冻结";
      sub.textContent = `${session.agent} · ${session.turn ? `第 ${session.turn} 轮` : "未编号轮次"} · ${stateLabel} · 基线 ${session.baseline_complete ? session.base_ref.slice(0, 8) : "不可用"}`;
    }
  }

  const nodes: HTMLElement[] = [];
  $("#review-files-after")?.replaceChildren();

  if (!report.files.length) {
    const noChange = el("div", "review-nochange");
    noChange.append(
      badge("无代码变更", "amber"),
      el("h3", "", "本次没有检测到代码变更，暂无影响流程"),
      el("p", "", isCommit
        ? "这个提交没有文件差异，因此不会生成影响入口、主流程对比或测试关联。"
        : isHistory
          ? "这一轮没有文件差异，因此没有生成影响分析、流程对比或测试关联；这不代表已经验证通过。"
          : "当前审阅没有文件差异，可能只发生了工具调用或尚未写入文件；暂无影响流程，也不代表已经验证通过。"),
    );
    nodes.push(noChange);
    if (report.notes.length) {
      const notes = el("div", "review-section review-notes");
      notes.append(el("div", "review-section-title", isHistory ? "这一轮的审阅提示" : "审阅提示"));
      for (const note of report.notes) notes.append(el("div", "review-note", note));
      nodes.push(notes);
    }
    box.replaceChildren(...nodes);
    renderReviewDiff();
    return;
  }

  nodes.push(renderReviewConclusion(report));
  nodes.push(renderReviewQuestions());
  nodes.push(renderReviewImpactCompact(report));
  nodes.push(renderReviewPerformance());
  nodes.push(renderReviewRiskCompact(report));
  const limits = renderReviewLimitations(report, true);
  if (!limits.hidden) nodes.push(limits);

  const files = el("div", "review-section");
  files.id = "review-files";
  const filesHead = el("div", "review-section-head");
  filesHead.append(el("div", "review-section-title", `文件差异 · ${report.files.length}`), el("span", "review-section-note", "点击文件查看 diff"));
  files.append(filesHead);
  if (!report.files.length) {
    files.append(el("div", "review-empty", isCommit ? "这个提交没有文件差异。" : session?.status === "active" ? "本轮还没有捕获到文件写入。" : "基线已建立，但没有检测到文件差异。"));
  } else {
    const list = el("div", "review-file-list");
    for (const file of report.files) {
      const button = el("button", `review-file${state.reviewActivePath === file.path ? " active" : ""}`);
      button.type = "button";
      const head = el("span", "review-file-head");
      head.append(el("span", "review-file-path", file.old_path ? `${file.old_path} → ${file.path}` : file.path));
      const meta = el("span", "review-file-meta");
      meta.append(badge(reviewKindLabel(file.change_kind), file.change_kind === "deleted" ? "red" : file.change_kind === "added" ? "green" : ""));
      meta.append(badge(reviewAttributionLabel(file), file.attribution === "external" ? "amber" : ""));
      if (file.preexisting) meta.append(badge("任务前已修改", "amber"));
      head.append(meta);
      button.append(head);
      button.onclick = () => void openReviewFile(file.path);
      list.append(button);
    }
    files.append(list);
  }

  $("#review-files-after")?.replaceChildren(files);

  box.replaceChildren(...nodes);
  renderReviewDiff();
}

interface ReviewRoutePlacement {
  node: ReviewGraphNode;
  x: number;
  y: number;
  depth: number;
}

interface ReviewRouteView {
  nodes: ReviewRoutePlacement[];
  edges: ReviewGraphEdge[];
  width: number;
  height: number;
  nodeWidth: number;
  nodeHeight: number;
  hidden: number;
  total: number;
  layout?: "branch" | "depth";
}

const REVIEW_ROUTE_NODE_HEIGHT = 86;
const REVIEW_ROUTE_GAP = 16;

function reviewGraphKindLabel(kind: string): string {
  switch (kind) {
    case "entry": return "HTTP 入口";
    case "method": return "业务方法";
    case "mapper":
    case "repository": return "数据访问";
    case "table": return "MySQL";
    case "mq": return "MQ 生产";
    case "consumer": return "MQ 消费";
    case "consumer_gap": return "消费者未解析";
    case "cache": return "Redis";
    case "external": return "外部服务";
    case "async_complete": return "异步信号";
    case "async_wait": return "异步等待";
    case "async_tool": return "工具结果回填";
    case "agent": return "Agent 继续";
    case "response": return "HTTP 响应";
    default: return kind || "节点";
  }
}

function reviewGraphStatusLabel(status: string): string {
  switch (status) {
    case "added": return "新增";
    case "removed": return "删除";
    case "modified": return "修改";
    case "unresolved": return "未解析";
    default: return "未变化";
  }
}

function reviewGraphStatusTone(status: string): string {
  switch (status) {
    case "added": return "green";
    case "removed": return "red";
    case "modified": return "amber";
    case "unresolved": return "blue";
    default: return "";
  }
}

function reviewCertaintyLabel(certainty: string): string {
  return certainty === "confirmed" ? "已确认" : certainty === "inferred" ? "推断" : "未解析";
}

function reviewCertaintyTone(certainty: string): string {
  return certainty === "confirmed" ? "green" : certainty === "inferred" ? "amber" : "blue";
}

function reviewRouteAvailableWidth(): number {
  const host = document.querySelector<HTMLElement>("#diff-related-flow");
  const width = host?.clientWidth || 0;
  return width > 0 ? Math.max(260, width - 28) : 560;
}

function reviewRouteView(flow: ReviewFlow, mode: "changes" | "full"): ReviewRouteView {
  const graph = flow.graph;
  const available = reviewRouteAvailableWidth();
  if (!graph || !graph.nodes.length) {
    return { nodes: [], edges: [], width: 0, height: 0, nodeWidth: available, nodeHeight: REVIEW_ROUTE_NODE_HEIGHT, hidden: 0, total: 0, layout: "depth" };
  }
  const byId = new Map(graph.nodes.map((node) => [node.id, node]));
  const outgoing = new Map<string, string[]>();
  for (const edge of graph.edges) {
    if (!byId.has(edge.from) || !byId.has(edge.to)) continue;
    outgoing.set(edge.from, [...(outgoing.get(edge.from) || []), edge.to]);
  }
  const entry = graph.nodes.find((node) => node.kind === "entry") || graph.nodes[0];
  const depths = new Map<string, number>();
  const pathParent = new Map<string, string>();
  const queue: string[] = [entry.id];
  depths.set(entry.id, 0);
  while (queue.length) {
    const id = queue.shift()!;
    const next = depths.get(id)!;
    for (const target of outgoing.get(id) || []) {
      if (!depths.has(target)) {
        depths.set(target, next + 1);
        pathParent.set(target, id);
        queue.push(target);
      }
    }
  }
  let maxDepth = Math.max(0, ...depths.values());
  for (const node of graph.nodes) {
    if (!depths.has(node.id)) depths.set(node.id, ++maxDepth);
  }

  const selected = new Set<string>();
  if (mode === "full") {
    for (const node of graph.nodes) selected.add(node.id);
  } else {
    const changed = graph.nodes.filter((node) =>
      node.status !== "unchanged"
        || node.code_changed
        || node.evidence_changed
        || node.certainty_changed
        || node.kind === "entry",
    );
    for (const node of changed) selected.add(node.id);
    // 保留从入口到变化节点的最短上游路径，避免只看到孤立的变更点。
    for (const node of changed) {
      let cursor = node.id;
      for (let hop = 0; hop < 12 && cursor !== entry.id; hop += 1) {
        const parent = pathParent.get(cursor);
        if (!parent) break;
        selected.add(parent);
        cursor = parent;
      }
    }
    if (!selected.size) {
      selected.add(entry.id);
      for (const target of outgoing.get(entry.id) || []) selected.add(target);
    }
  }

  const visible = graph.nodes.filter((node) => selected.has(node.id));
  const visibleIds = new Set(visible.map((node) => node.id));
  // 有分支数据时优先按业务路径并列，而不是按调用深度逐行堆叠。
  // 1280px 下 HTTP / Agent / 校验细节各占一列，避免 Agent 路径被挤到首屏之外。
  const branchSteps = flow.branches?.flatMap((branch, branchIndex) =>
    branch.steps
      .filter((step) => step.node_id && visibleIds.has(step.node_id))
      .map((step) => ({ id: step.node_id!, branchIndex })),
  ) || [];
  if (branchSteps.length && available >= 420) {
    const laneOf = new Map<string, number>();
    for (const step of branchSteps) laneOf.set(step.id, step.branchIndex);
    const extras = visible.filter((node) => !laneOf.has(node.id));
    const activeBranches = [...new Set(branchSteps.map((step) => step.branchIndex))]
      .sort((left, right) => left - right);
    const branchLane = new Map(activeBranches.map((branchIndex, lane) => [branchIndex, lane]));
    const laneCount = Math.min(3, Math.max(1, activeBranches.length + (extras.length ? 1 : 0)));
    const extraLane = Math.min(laneCount - 1, activeBranches.length);
    for (const node of extras) laneOf.set(node.id, extraLane);
    const lanes = Array.from({ length: laneCount }, () => [] as ReviewGraphNode[]);
    for (const step of branchSteps) {
      const node = byId.get(step.id);
      if (node) lanes[branchLane.get(step.branchIndex) || 0].push(node);
    }
    for (const node of extras) lanes[extraLane].push(node);
    // Agent 分支不是从入口并行开始：它从“完成等待信号”这一行被唤醒，
    // 这样 HTTP 响应仍在 Agent 继续执行之前，交接边也不会从顶部斜穿整张图。
    const laneStart = new Array(laneCount).fill(0);
    const httpLaneBranch = activeBranches.find((branchIndex) => flow.branches?.[branchIndex]?.kind === "http");
    if (httpLaneBranch !== undefined) {
      const httpLane = branchLane.get(httpLaneBranch) || 0;
      const httpNodes = lanes[httpLane] || [];
      const completeRow = httpNodes.findIndex((node) => node.kind === "async_complete");
      const agentStart = completeRow >= 0 ? completeRow : Math.max(0, httpNodes.length - 2);
      for (const branchIndex of activeBranches) {
        if (flow.branches?.[branchIndex]?.kind !== "agent") continue;
        const lane = branchLane.get(branchIndex) || 0;
        laneStart[lane] = agentStart;
      }
    }
    // HTTP 分支必须响应收尾；后端 branch.steps 已保证，图布局沿用该顺序。
    const columnGap = 12;
    const rowGap = 2;
    const branchNodeHeight = 68;
    const nodeWidth = laneCount === 1
      ? Math.min(440, Math.max(240, available - 32))
      : Math.min(220, Math.max(120, Math.floor((available - 32 - columnGap * (laneCount - 1)) / laneCount)));
    const stageWidth = 32 + nodeWidth * laneCount + columnGap * (laneCount - 1);
    const placements: ReviewRoutePlacement[] = [];
    let maxRows = 0;
    lanes.forEach((nodes, laneIndex) => {
      maxRows = Math.max(maxRows, laneStart[laneIndex] + nodes.length);
      nodes.forEach((node, rowIndex) => {
        const row = laneStart[laneIndex] + rowIndex;
        placements.push({
          node,
          x: 16 + laneIndex * (nodeWidth + columnGap),
          y: 16 + row * (branchNodeHeight + rowGap),
          depth: row,
        });
      });
    });
    const renderedIds = new Set(placements.map((placement) => placement.node.id));
    const edges = graph.edges.filter((edge) => renderedIds.has(edge.from) && renderedIds.has(edge.to));
    return {
      nodes: placements,
      edges,
      width: stageWidth,
      height: Math.max(120, 16 + maxRows * (branchNodeHeight + rowGap) + 8),
      nodeWidth,
      nodeHeight: branchNodeHeight,
      hidden: graph.nodes.length - placements.length,
      total: graph.nodes.length,
      layout: "branch",
    };
  }
  const groups = new Map<number, ReviewGraphNode[]>();
  for (const node of visible) {
    const depth = depths.get(node.id) || 0;
    const list = groups.get(depth) || [];
    list.push(node);
    groups.set(depth, list);
  }
  const maxPerDepth = Math.max(1, ...[...groups.values()].map((list) => list.length));
  // 窄面板改为单列，宁可纵向变长，也不让节点或连线横向溢出。
  const lanes = maxPerDepth >= 3 && available >= 420
    ? 3
    : maxPerDepth > 1 && available >= 420
      ? 2
      : 1;
  // 分支继承父节点泳道：校验/查询在左，提交答案/异步恢复在右。
  // 同一行只放不同泳道的节点，超过两路时向下换行，避免横向溢出。
  const laneByNode = new Map<string, number>();
  laneByNode.set(entry.id, 0);
  const laneQueue: string[] = [entry.id];
  while (laneQueue.length) {
    const parent = laneQueue.shift()!;
    const children = (outgoing.get(parent) || []).filter((id) => visibleIds.has(id));
    for (const [index, child] of children.entries()) {
      if (laneByNode.has(child)) continue;
      const lane = children.length === 1 ? (laneByNode.get(parent) || 0) : index % lanes;
      laneByNode.set(child, lane);
      laneQueue.push(child);
    }
  }
  const gap = 12;
  const nodeWidth = lanes === 1
    ? Math.min(440, Math.max(240, available - 32))
    : Math.min(340, Math.max(120, Math.floor((available - 32 - gap * (lanes - 1)) / lanes)));
  const stageWidth = 32 + nodeWidth * lanes + gap * (lanes - 1);
  const placements: ReviewRoutePlacement[] = [];
  let y = 16;
  for (const [depth, list] of [...groups.entries()].sort((left, right) => left[0] - right[0])) {
    list.sort((left, right) => (laneByNode.get(left.id) || 0) - (laneByNode.get(right.id) || 0));
    let row: ReviewGraphNode[] = [];
    let used = new Set<number>();
    const flush = () => {
      if (!row.length) return;
      for (const node of row) {
        placements.push({ node, x: 16 + (laneByNode.get(node.id) || 0) * (nodeWidth + gap), y, depth });
      }
      y += REVIEW_ROUTE_NODE_HEIGHT + gap;
      row = [];
      used = new Set<number>();
    };
    for (const node of list) {
      const lane = laneByNode.get(node.id) || 0;
      if (row.length >= lanes || used.has(lane)) flush();
      row.push(node);
      used.add(lane);
    }
    flush();
  }
  const renderedIds = new Set(placements.map((placement) => placement.node.id));
  const edges = graph.edges.filter((edge) => renderedIds.has(edge.from) && renderedIds.has(edge.to));
  return {
    nodes: placements,
    edges,
    width: stageWidth,
    height: Math.max(120, y + 8),
    nodeWidth,
    nodeHeight: REVIEW_ROUTE_NODE_HEIGHT,
    hidden: graph.nodes.length - placements.length,
    total: graph.nodes.length,
    layout: "depth",
  };
}

interface ReviewChartPlacement {
  node: ReviewGraphNode;
  x: number;
  y: number;
  w: number;
  h: number;
}

interface ReviewChartView {
  placements: ReviewChartPlacement[];
  width: number;
  height: number;
  nodeWidth: number;
  nodeHeight: number;
  hidden: number;
  total: number;
  layout: "chart";
}

function reviewFlowChart(flow: ReviewFlow | undefined): ReviewGraph | undefined {
  if (flow?.chart?.nodes?.length) return flow.chart;
  if (flow?.before_status === "removed_entry" && flow.before_chart?.nodes?.length) return flow.before_chart;
  return flow?.graph;
}

function reviewChartLabel(kind: string): string {
  const labels: Record<string, string> = {
    start: "开始", end: "结束", throw_end: "异常结束",
    decision: "判断", loop: "循环", switch: "分支", join: "汇合",
    db: "数据库", mq: "MQ", redis: "Redis", external: "外部服务",
    return: "返回", throw: "异常", process: "处理",
  };
  return labels[kind] || "处理";
}

function reviewChartShape(kind: string): string {
  if (kind === "start") return "start";
  if (kind === "end") return "end";
  if (kind === "throw_end") return "throw-end";
  if (kind === "decision" || kind === "loop" || kind === "switch") return "decision";
  if (kind === "join") return "join";
  if (kind === "return" || kind === "throw") return "return";
  if (kind === "db" || kind === "mq" || kind === "redis") return kind;
  if (kind === "external") return "external";
  return "process";
}

const REVIEW_CHART_LAYOUT_PREFIX = "codeinfo.review-chart-layout.v1";
const REVIEW_CHART_PAD = 28;
const REVIEW_CHART_GAP_X = 34;
const REVIEW_CHART_GAP_Y = 56;
const REVIEW_CHART_RIGHT_PAD = 96;
const REVIEW_CHART_BOTTOM_PAD = 30;

function reviewChartNodeWidth(): number {
  const host = document.querySelector<HTMLElement>("#diff-related-flow");
  const available = host?.clientWidth || Math.min(560, Math.max(380, window.innerWidth * 0.42));
  return Math.max(212, Math.min(236, Math.floor(available * 0.38)));
}

function reviewChartNodeWidthFor(node: ReviewGraphNode): number {
  const base = reviewChartNodeWidth();
  switch (reviewChartShape(node.kind)) {
    case "join": return 116;
    case "start": return Math.min(base, 214);
    case "end":
    case "throw-end": return Math.min(base, 190);
    case "return": return Math.min(base, 196);
    default: return base;
  }
}

function reviewChartNodeDisplayTitle(node: ReviewGraphNode): string {
  const raw = (node.title || node.business || reviewChartLabel(node.kind)).trim();
  if (!["decision", "loop", "switch"].includes(node.kind)) return raw;
  // 后端把 `if (` 和末尾 `)` 去掉了，遗留的前导括号会让条件看起来
  // 像被截断；这种情况优先回退到节点详情里的完整条件，避免节点里出现
  // 一个语法不完整的表达式。正常的 `foo()` 不会被改动。
  let display = raw;
  if (raw.endsWith("…") || (raw.startsWith("(") && !raw.endsWith(")"))) {
    const full = (node.detail || "").replace(/^(条件判断|循环条件) · /, "").trim();
    if (full) display = full;
  }
  // 菱形越靠近上下顶点越窄；长条件在节点里只保留第一个可读分支，
  // 完整条件仍在按钮 title 和点击后的节点详情里，避免为了塞全文把字裁掉。
  if (display.length > 44) {
    const inner = display.replace(/^if\s*\(+/, "").replace(/\)+$/, "").trim();
    const firstClause = inner.split(/\s*\|\|\s*/)[0].trim();
    if (firstClause && firstClause !== inner && firstClause.length <= 38) {
      return `if (${firstClause} || …)`;
    }
    if (inner.length > 38) return `if (${inner.slice(0, 36).trim()}…)`;
  }
  return display;
}

function reviewChartNodeElement(node: ReviewGraphNode, displayStatus: string, selected: boolean, mute: boolean): HTMLElement {
  const shape = reviewChartShape(node.kind);
  const changeFlags = `${node.code_changed || node.certainty_changed ? " content-changed" : ""}${node.evidence_changed ? " evidence-changed" : ""}`;
  const button = el("button", `review-flow-chart-node shape-${shape} kind-${node.kind} status-${displayStatus} certainty-${node.certainty}${changeFlags}${selected ? " selected" : ""}${mute ? " path-muted" : ""}`);
  button.type = "button";
  button.title = [node.evidence, node.detail].filter(Boolean).join("；");
  const compactShape = shape === "join";
  if (!compactShape) {
    const top = el("div", "review-flow-chart-node-top");
    top.append(el("span", "review-flow-chart-node-kind", reviewChartLabel(node.kind)));
    if (displayStatus !== "unchanged") top.append(badge(reviewGraphStatusLabel(displayStatus), reviewGraphStatusTone(displayStatus)));
    if (node.certainty !== "confirmed") top.append(badge(reviewCertaintyLabel(node.certainty), reviewCertaintyTone(node.certainty)));
    button.append(top);
  }
  button.append(el("b", "review-flow-chart-node-title", reviewChartNodeDisplayTitle(node)));
  const redundantBusiness = shape === "decision"
    ? /^(判断条件|循环条件)$/.test(node.business || "")
    : ["end", "throw-end"].includes(shape) && /^(流程结束|异常退出)$/.test(node.business || "");
  if (!compactShape && !redundantBusiness && node.business && node.business !== node.title) {
    button.append(el("span", "review-flow-chart-node-business", node.business));
  }
  const artifact = node.artifacts?.table
    ? `表 ${node.artifacts.table}`
    : node.artifacts?.topic
      ? `Topic ${node.artifacts.topic}`
      : node.artifacts?.key
        ? `Key ${node.artifacts.key}`
        : "";
  if (artifact) button.append(el("code", "review-flow-chart-node-artifact", artifact));
  return button;
}

const reviewChartMeasureCache = new Map<string, number>();

function reviewChartMeasureNode(node: ReviewGraphNode, width: number, displayStatus: string): number {
  const title = reviewChartNodeDisplayTitle(node);
  const key = `${node.id}|${width}|${displayStatus}|${node.kind}|${title}|${node.business || ""}|${node.artifacts?.table || ""}|${node.artifacts?.topic || ""}|${node.artifacts?.key || ""}`;
  const cached = reviewChartMeasureCache.get(key);
  if (cached) return cached;
  const host = document.createElement("div");
  host.style.cssText = `position:absolute;left:-10000px;top:0;width:${width}px;height:auto;visibility:hidden;pointer-events:none;`;
  const button = reviewChartNodeElement(node, displayStatus, false, false);
  button.style.position = "relative";
  button.style.left = "0";
  button.style.top = "0";
  button.style.width = `${width}px`;
  button.style.height = "auto";
  host.append(button);
  // 必须挂在同一个审阅工作区里测量：工作区末尾有 `[class*=review-]` 的
  // 全局 14px 规则，挂到 body 会量到更小的高度，进而让连线起点落进节点。
  const hostParent = document.querySelector<HTMLElement>("#diff-related-flow")
    || document.querySelector<HTMLElement>(".diff-workspace")
    || document.body;
  hostParent.append(host);
  const height = Math.max(44, Math.ceil(button.getBoundingClientRect().height));
  host.remove();
  reviewChartMeasureCache.set(key, height);
  return height;
}

function reviewChartBounds(placements: ReviewChartPlacement[], minWidth = 0, minHeight = 0): { width: number; height: number } {
  let width = minWidth;
  let height = minHeight;
  for (const placement of placements) {
    width = Math.max(width, placement.x + placement.w + REVIEW_CHART_RIGHT_PAD);
    height = Math.max(height, placement.y + placement.h + REVIEW_CHART_BOTTOM_PAD);
  }
  return { width: Math.ceil(width), height: Math.ceil(height) };
}

function reviewChartLayoutKey(flow: ReviewFlow): string {
  const repoId = state.activeRepoId ?? "unknown";
  const commit = state.reviewCommitSha || state.review?.commit?.hash || "unknown";
  const source = state.reviewSource === "commit"
    ? `commit:${commit}`
    : state.reviewSource === "turn"
      ? `turn:${state.reviewTurnSessionId || state.review?.session?.session_id || "unknown"}:${state.reviewTurnNumber ?? state.review?.session?.turn ?? "unknown"}`
      : "live";
  return `${REVIEW_CHART_LAYOUT_PREFIX}:${repoId}:${source}:${flow.entry_id}:${state.reviewGraphMode}`;
}

function reviewChartStoredPositions(flow: ReviewFlow): Record<string, { x: number; y: number }> {
  try {
    const raw = window.localStorage.getItem(reviewChartLayoutKey(flow));
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, { x?: unknown; y?: unknown }>;
    const out: Record<string, { x: number; y: number }> = {};
    for (const [id, value] of Object.entries(parsed || {})) {
      if (!value || !Number.isFinite(value.x) || !Number.isFinite(value.y)) continue;
      out[id] = { x: Number(value.x), y: Number(value.y) };
    }
    return out;
  } catch {
    return {};
  }
}

function reviewChartSavePositions(flow: ReviewFlow, placements: ReviewChartPlacement[]) {
  try {
    const positions: Record<string, { x: number; y: number }> = {};
    for (const placement of placements) {
      positions[placement.node.id] = { x: Math.round(placement.x), y: Math.round(placement.y) };
    }
    window.localStorage.setItem(reviewChartLayoutKey(flow), JSON.stringify(positions));
  } catch {
    // 本地存储不可用时仍允许拖拽，只是不跨刷新保存。
  }
}

function reviewChartClearPositions(flow: ReviewFlow) {
  try {
    window.localStorage.removeItem(reviewChartLayoutKey(flow));
  } catch {
    // 忽略本地存储不可用。
  }
}

function reviewChartHasSavedPositions(flow: ReviewFlow): boolean {
  return Object.keys(reviewChartStoredPositions(flow)).length > 0;
}

function reviewChartView(flow: ReviewFlow, mode: "changes" | "full", showingRemoved = false): ReviewChartView {
  const graph = reviewFlowChart(flow);
  const all = graph?.nodes || [];
  const total = all.length;
  // “只看变化”只保留流程语义变化（节点/连线增删改、条件/中间件变化）。
  // 代码内容和证据行号变化在下方单独统计，避免一次提交里几十个位置变化
  // 把整张图重新铺满，掩盖真正改变的分支。
  const visible = mode === "full"
    ? all
    : all.filter((node) => node.status !== "unchanged" || node.kind === "start");
  const selected = new Set(visible.map((node) => node.id));
  const start = all.find((node) => node.kind === "start") || all[0];
  // “只看变化”保留变化节点本身和一跳上下文即可；把从开始到变化节点的
  // 整条路径都铺出来会让一个深处的 MQ 修改重新带回几十个未变化节点。
  // 想看完整上下文时切到“查看完整流程”。
  if (selected.size > 1) {
    const changed = [...selected];
    for (const nodeId of changed) {
      for (const edge of graph?.edges || []) {
        if (edge.from === nodeId) selected.add(edge.to);
        if (edge.to === nodeId) selected.add(edge.from);
      }
    }
  }
  const nodes = all.filter((node) => selected.has(node.id));
  const ids = new Set(nodes.map((node) => node.id));
  const edges = (graph?.edges || []).filter((edge) => ids.has(edge.from) && ids.has(edge.to));
  if (!nodes.length) return { placements: [], width: 0, height: 0, nodeWidth: 208, nodeHeight: 58, hidden: total, total, layout: "chart" };
  // 先在完整图上计算层级，再筛选可见节点；否则“只看变化”里远离开始的
  // MQ/DB 节点会因为失去入边全部落到第 0 层，和开始节点叠在一起。
  const ranks = new Map<string, number>();
  ranks.set(start?.id || all[0]?.id || nodes[0].id, 0);
  for (let pass = 0; pass < all.length + 2; pass += 1) {
    for (const edge of graph?.edges || []) {
      if (edge.kind === "loop" || edge.kind === "continue") continue;
      if (!ranks.has(edge.from)) continue;
      const next = (ranks.get(edge.from) || 0) + 1;
      if (!ranks.has(edge.to) || (ranks.get(edge.to) || 0) < next) ranks.set(edge.to, next);
    }
  }
  const visibleRanks = [...new Set(nodes.map((node) => ranks.get(node.id) || 0))].sort((left, right) => left - right);
  const compactRanks = new Map(visibleRanks.map((rank, index) => [rank, index]));
  const lanes = new Map<string, number>();
  lanes.set(start?.id || nodes[0].id, 0);
  const sorted = [...nodes].sort((left, right) =>
    (compactRanks.get(ranks.get(left.id) || 0) || 0) - (compactRanks.get(ranks.get(right.id) || 0) || 0));
  for (const node of sorted) {
    if (!lanes.has(node.id)) lanes.set(node.id, 0);
    const parentLane = lanes.get(node.id) || 0;
    for (const edge of edges.filter((candidate) => candidate.from === node.id)) {
      if (lanes.has(edge.to)) continue;
      let delta = 0;
      if (edge.kind === "condition") delta = /否|false/i.test(edge.title) ? 1 : -1;
      if (edge.kind === "case") delta = 0;
      if (edge.kind === "exception") delta = 2;
      lanes.set(edge.to, Math.max(-2, Math.min(2, parentLane + delta)));
    }
  }
  const laneValues = [...lanes.values()];
  const minLane = Math.min(...laneValues);
  const maxLane = Math.max(...laneValues);
  const laneCount = Math.max(1, maxLane - minLane + 1);
  // 字体继承自审阅工作区，窗口宽度/浏览器缩放变化后旧测量值会失效。
  reviewChartMeasureCache.clear();
  const sizes = new Map<string, { w: number; h: number }>();
  for (const node of nodes) {
    const w = reviewChartNodeWidthFor(node);
    sizes.set(node.id, { w, h: reviewChartMeasureNode(node, w, showingRemoved ? "removed" : node.status) });
  }
  const slotWidth = Math.max(...[...sizes.values()].map((size) => size.w));
  const laneWidth = REVIEW_CHART_PAD * 2 + laneCount * slotWidth + Math.max(0, laneCount - 1) * REVIEW_CHART_GAP_X;
  const rankGroups = new Map<number, ReviewGraphNode[]>();
  for (const node of nodes) {
    const rank = compactRanks.get(ranks.get(node.id) || 0) || 0;
    rankGroups.set(rank, [...(rankGroups.get(rank) || []), node]);
  }
  const placements: ReviewChartPlacement[] = [];
  let y = REVIEW_CHART_PAD;
  for (const rank of [...rankGroups.keys()].sort((left, right) => left - right)) {
    const group = rankGroups.get(rank) || [];
    let rowHeight = 0;
    group.sort((left, right) =>
      (lanes.get(left.id) || 0) - (lanes.get(right.id) || 0) ||
      reviewChartShape(left.kind).localeCompare(reviewChartShape(right.kind)));
    const occupied: Array<{ x: number; w: number }> = [];
    for (const node of group) {
      const size = sizes.get(node.id) || { w: slotWidth, h: 58 };
      const lane = lanes.get(node.id) || 0;
      let x = Math.max(REVIEW_CHART_PAD, Math.min(
        laneWidth - size.w - REVIEW_CHART_PAD,
        REVIEW_CHART_PAD + (lane - minLane) * (slotWidth + REVIEW_CHART_GAP_X) + (slotWidth - size.w) / 2,
      ));
      // 同一层同一泳道可能有两个节点（例如两个独立分支汇合到同一 rank）。
      // 允许横向顺延，宁可画布变宽，也不能把两个业务步骤叠在一起。
      while (occupied.some((box) => x < box.x + box.w + 10 && x + size.w + 10 > box.x)) {
        x += size.w + 10;
      }
      occupied.push({ x, w: size.w });
      placements.push({ node, x, y, w: size.w, h: size.h });
      rowHeight = Math.max(rowHeight, size.h);
    }
    y += rowHeight + REVIEW_CHART_GAP_Y;
  }
  const saved = reviewChartStoredPositions(flow);
  for (const placement of placements) {
    const stored = saved[placement.node.id];
    if (!stored) continue;
    placement.x = stored.x;
    placement.y = stored.y;
  }
  const bounds = reviewChartBounds(placements, laneWidth, Math.max(160, y));
  return {
    placements,
    width: bounds.width,
    height: bounds.height,
    nodeWidth: slotWidth,
    nodeHeight: Math.max(...placements.map((placement) => placement.h), 58),
    hidden: total - nodes.length,
    total,
    layout: "chart",
  };
}

function reviewChartEdgePath(view: ReviewChartView, edge: ReviewGraphEdge, index = 0): { d: string; mx: number; my: number; loop: boolean } {
  const byId = new Map(view.placements.map((placement) => [placement.node.id, placement]));
  const from = byId.get(edge.from);
  const to = byId.get(edge.to);
  if (!from || !to) return { d: "", mx: 0, my: 0, loop: false };
  const rightMost = Math.max(...view.placements.map((placement) => placement.x + placement.w));
  const sideX = rightMost + 28 + (index % 4) * 10;
  // 回边和跨层边不再从节点右侧横穿泳道：先从节点底边落到当前行的
  // 行间空隙，再从最右侧边距上行/下行，最后从目标节点上/下边缘进入。
  // 行间空隙没有节点矩形，回边、跳过中间行的边因此都不会切到正文。
  const gapY = REVIEW_CHART_GAP_Y / 2;
  const rowBottom = (placement: ReviewChartPlacement) => Math.max(
    ...view.placements
      .filter((candidate) => Math.abs(candidate.y - placement.y) < 1)
      .map((candidate) => candidate.y + candidate.h),
  );
  const sideRoute = (loop: boolean) => {
    const sameRow = Math.abs(from.y - to.y) < Math.max(from.h, to.h) * 0.5;
    if (from.node.id === to.node.id) {
      const sx = from.x + from.w + 2;
      const sy = from.y + from.h / 2;
      const exitY = rowBottom(from) + gapY;
      const tx = to.x + to.w / 2;
      const ty = to.y + to.h + 2;
      return {
        d: `M ${sx} ${sy} L ${sx} ${exitY} L ${sideX} ${exitY} L ${tx} ${exitY} L ${tx} ${ty}`,
        mx: sideX + 9,
        my: exitY - 7,
        loop,
      };
    }
    if (sameRow) {
      const sx = from.x + from.w / 2;
      const sy = from.y + from.h + 2;
      const exitY = rowBottom(from) + gapY;
      const tx = to.x + to.w / 2;
      const ty = to.y + to.h + 2;
      return {
        d: `M ${sx} ${sy} L ${sx} ${exitY} L ${tx} ${exitY} L ${tx} ${ty}`,
        mx: (sx + tx) / 2,
        my: exitY - 8,
        loop,
      };
    }
    const targetAbove = to.y < from.y;
    const sx = from.x + from.w / 2;
    const sy = from.y + from.h + 2;
    const exitY = rowBottom(from) + gapY;
    const entryY = targetAbove ? rowBottom(to) + gapY : to.y - gapY;
    const tx = to.x + to.w / 2;
    const ty = targetAbove ? to.y + to.h + 2 : to.y - 3;
    return {
      d: `M ${sx} ${sy} L ${sx} ${exitY} L ${sideX} ${exitY} L ${sideX} ${entryY} L ${tx} ${entryY} L ${tx} ${ty}`,
      mx: sideX + 9,
      my: (exitY + entryY) / 2,
      loop,
    };
  };
  const targetBelow = to.y >= from.y + from.h + 8;
  const gap = to.y - (from.y + from.h);
  if (!targetBelow || edge.kind === "loop" || edge.kind === "continue" || gap > REVIEW_CHART_GAP_Y * 2.1) {
    return sideRoute(edge.kind === "loop" || edge.kind === "continue");
  }
  const sx = from.x + from.w / 2;
  const sy = from.y + from.h + 2;
  const tx = to.x + to.w / 2;
  const ty = to.y - 3;
  const midY = (sy + ty) / 2;
  const hitsNode = view.placements.some((placement) => {
    if (placement.node.id === from.node.id || placement.node.id === to.node.id) return false;
    const left = placement.x - 4;
    const right = placement.x + placement.w + 4;
    const top = placement.y - 4;
    const bottom = placement.y + placement.h + 4;
    const verticalSource = sx >= left && sx <= right && sy < bottom && midY > top;
    const verticalTarget = tx >= left && tx <= right && midY < bottom && ty > top;
    const horizontal = midY >= top && midY <= bottom && Math.min(sx, tx) < right && Math.max(sx, tx) > left;
    return verticalSource || verticalTarget || horizontal;
  });
  if (hitsNode) return sideRoute(false);
  if (Math.abs(sx - tx) < 1) {
    return { d: `M ${sx} ${sy} L ${tx} ${ty}`, mx: sx + 10, my: midY, loop: false };
  }
  return {
    d: `M ${sx} ${sy} L ${sx} ${midY} L ${tx} ${midY} L ${tx} ${ty}`,
    mx: (sx + tx) / 2,
    my: midY - 8,
    loop: false,
  };
}

function reviewChartRenderEdges(
  group: SVGGElement,
  view: ReviewChartView,
  chart: ReviewGraph,
  selected: string | null,
  active: Set<string>,
) {
  group.replaceChildren();
  for (const [index, edge] of chart.edges.entries()) {
    if (!view.placements.some((placement) => placement.node.id === edge.from)) continue;
    if (!view.placements.some((placement) => placement.node.id === edge.to)) continue;
    const path = reviewChartEdgePath(view, edge, index);
    if (!path.d) continue;
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    p.setAttribute("d", path.d);
    p.setAttribute("fill", "none");
    const status = edge.status || "unchanged";
    const tone = status === "added" ? "green" : status === "removed" ? "red" : status === "modified" ? "amber" : edge.certainty !== "confirmed" ? "blue" : "default";
    p.setAttribute("class", `review-flow-chart-edge edge-${status} certainty-${edge.certainty}${path.loop ? " edge-loop" : ""}${selected && active.has(edge.from) && active.has(edge.to) ? " path-active" : selected ? " path-muted" : ""}`);
    p.setAttribute("data-edge", edge.id);
    p.setAttribute("marker-end", `url(#review-chart-arrow-${tone})`);
    const title = document.createElementNS("http://www.w3.org/2000/svg", "title");
    title.textContent = `${edge.title || edge.kind} · ${edge.evidence || ""}`;
    p.append(title);
    group.append(p);
    if (edge.title && edge.kind !== "sequence" && edge.kind !== "call") {
      const label = document.createElementNS("http://www.w3.org/2000/svg", "text");
      label.setAttribute("x", String(path.mx));
      label.setAttribute("y", String(path.my));
      label.setAttribute("text-anchor", "middle");
      label.setAttribute("dominant-baseline", "middle");
      label.setAttribute("class", `review-flow-chart-edge-label kind-${edge.kind}${selected && active.has(edge.from) ? " path-active" : ""}`);
      label.textContent = edge.title.length > 48 ? `${edge.title.slice(0, 46)}…` : edge.title;
      group.append(label);
    }
  }
}

function bindReviewChartNodeDrag(
  button: HTMLElement,
  placement: ReviewChartPlacement,
  zoom: number,
  onChange: () => void,
  onFinish: (moved: boolean) => void,
) {
  button.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || !event.isPrimary) return;
    event.stopPropagation();
    const startClientX = event.clientX;
    const startClientY = event.clientY;
    const startX = placement.x;
    const startY = placement.y;
    let moved = false;
    let done = false;
    const move = (moveEvent: PointerEvent) => {
      const dx = moveEvent.clientX - startClientX;
      const dy = moveEvent.clientY - startClientY;
      if (!moved && Math.hypot(dx, dy) < 4) return;
      moved = true;
      moveEvent.preventDefault();
      button.classList.add("dragging");
      placement.x = Math.max(8, startX + dx / zoom);
      placement.y = Math.max(8, startY + dy / zoom);
      button.style.left = `${placement.x}px`;
      button.style.top = `${placement.y}px`;
      onChange();
    };
    const finish = () => {
      if (done) return;
      done = true;
      button.removeEventListener("pointermove", move);
      button.removeEventListener("pointerup", finish);
      button.removeEventListener("pointercancel", finish);
      button.classList.remove("dragging");
      if (moved) {
        button.dataset.dragMoved = "1";
        window.setTimeout(() => {
          delete button.dataset.dragMoved;
        }, 0);
      }
      onFinish(moved);
    };
    button.addEventListener("pointermove", move);
    button.addEventListener("pointerup", finish);
    button.addEventListener("pointercancel", finish);
    try {
      button.setPointerCapture(event.pointerId);
    } catch {
      // 某些浏览器/合成事件不支持 pointer capture；仍然保留基础拖拽。
    }
  });
}

function renderReviewBusinessChart(entry: DshTurnEntrypoint, flow: ReviewFlow): HTMLElement {
  const showingRemoved = flow.before_status === "removed_entry" && !flow.chart?.nodes?.length;
  const block = el("section", "review-flow-chart");
  const head = el("div", "review-flow-chart-head");
  head.append(
    el("div", "review-entry-block-title", showingRemoved ? "业务执行流程 · 本次提交移除前" : "业务执行流程 · 本次提交影响"),
    badge(flow.relation === "direct" ? "直接" : flow.relation === "indirect" ? "间接" : "流程", flow.relation === "direct" ? "green" : "amber"),
  );
  block.append(head);
  block.append(el("div", "review-flow-chart-copy", "从 Java AST 控制流生成：判断菱形、条件出边、循环回边、返回/异常出口和中间件操作都来自源码结构；节点高度按内容自适应，点击节点看源码证据和 Diff。"));
  if (entry.impact_evidence) block.append(el("code", "review-route-impact-evidence", entry.impact_evidence));
  const chart = reviewFlowChart(flow);
  if (!chart?.nodes.length) {
    block.append(el("div", "review-empty", "当前入口没有可绘制的控制流；未伪造业务步骤。"));
    return block;
  }
  if (chart.incomplete || chart.missing?.length) {
    const missing = el("div", "review-flow-chart-incomplete");
    missing.append(badge("流程信息不完整", "amber"));
    missing.append(el("span", "", (chart.missing || []).join("；") || "部分调用目标或控制结构未解析。"));
    block.append(missing);
  }
  const mode = state.reviewGraphMode;
  const tabs = el("div", "review-route-tabs");
  for (const [value, label] of [["changes", "只看变化"], ["full", "查看完整流程"]] as const) {
    const button = el("button", `review-route-tab${mode === value ? " active" : ""}`, label);
    button.type = "button";
    button.onclick = () => {
      state.reviewGraphMode = value;
      renderReview();
    };
    tabs.append(button);
  }
  block.append(tabs);
  const zoomBar = el("div", "review-flow-chart-zoom");
  const zoom = Math.max(0.65, Math.min(1.5, state.reviewChartZoom || 1));
  for (const [label, next, title] of [
    ["−", Math.max(0.65, zoom - 0.15), "缩小流程图"],
    ["重置", 1, "恢复 100%"],
    ["+", Math.min(1.5, zoom + 0.15), "放大流程图"],
  ] as const) {
    const button = el("button", "review-route-tab", label);
    button.type = "button";
    button.title = title;
    button.disabled = label !== "重置" && zoom === next;
    button.onclick = () => {
      state.reviewChartZoom = next;
      renderReview();
    };
    zoomBar.append(button);
  }
  const restoreButton = el("button", "review-route-tab review-chart-restore", "恢复自动布局");
  restoreButton.type = "button";
  restoreButton.title = "删除当前流程保存的拖拽位置，恢复系统自动排列";
  restoreButton.disabled = !reviewChartHasSavedPositions(flow);
  restoreButton.onclick = () => {
    reviewChartClearPositions(flow);
    restoreButton.disabled = true;
    renderReview();
    toast("已恢复自动布局");
  };
  zoomBar.append(restoreButton);
  zoomBar.append(el("span", "", `${Math.round(zoom * 100)}% · 拖动节点调整，空白处平移`));
  block.append(zoomBar);
  const view = reviewChartView(flow, mode, showingRemoved);
  const coverage = el("span", "review-route-coverage",
    mode === "changes"
      ? `显示 ${view.placements.length} / ${view.total} 个节点 · 已折叠 ${view.hidden} 个未变化节点`
      : `完整流程 · ${view.total} 个节点`);
  block.append(coverage);
  if (mode === "changes" && view.placements.length <= 1) {
    block.append(el("div", "review-flow-chart-copy", "没有检测到流程结构变化；切换“查看完整流程”可查看当前执行路径。代码内容和证据位置变化在下方的统计中单独列出。"));
  }
  const canvas = el("div", "review-flow-chart-canvas");
  const plane = el("div", "review-flow-chart-plane");
  plane.style.width = `${Math.round(view.width * zoom)}px`;
  plane.style.height = `${Math.round(view.height * zoom)}px`;
  const stage = el("div", "review-flow-chart-stage");
  stage.style.width = `${view.width}px`;
  stage.style.height = `${view.height}px`;
  stage.style.transform = `scale(${zoom})`;
  stage.style.transformOrigin = "0 0";
  plane.append(stage);
  canvas.append(plane);
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "review-flow-chart-svg");
  svg.setAttribute("width", String(view.width));
  svg.setAttribute("height", String(view.height));
  svg.setAttribute("viewBox", `0 0 ${view.width} ${view.height}`);
  const defs = document.createElementNS("http://www.w3.org/2000/svg", "defs");
  for (const [id, color] of [["default", "#9eb5ad"], ["green", "#21845f"], ["red", "#c2413b"], ["amber", "#c47a16"], ["blue", "#5b7fa3"]] as const) {
    const marker = document.createElementNS("http://www.w3.org/2000/svg", "marker");
    marker.setAttribute("id", `review-chart-arrow-${id}`);
    marker.setAttribute("viewBox", "0 0 8 8");
    marker.setAttribute("refX", "7");
    marker.setAttribute("refY", "4");
    marker.setAttribute("markerWidth", "5");
    marker.setAttribute("markerHeight", "5");
    marker.setAttribute("orient", "auto-start-reverse");
    const arrow = document.createElementNS("http://www.w3.org/2000/svg", "path");
    arrow.setAttribute("d", "M 0 0 L 8 4 L 0 8 z");
    arrow.setAttribute("fill", color);
    marker.append(arrow);
    defs.append(marker);
  }
  const edgeGroup = document.createElementNS("http://www.w3.org/2000/svg", "g");
  edgeGroup.setAttribute("class", "review-flow-chart-edges");
  svg.append(defs, edgeGroup);
  const selected = state.reviewGraphNodeId;
  const active = new Set<string>();
  if (selected) {
    active.add(selected);
    // 分别向上游/下游各走 3 跳；不要把整张连通图都点亮，否则选中一个
    // 节点和没选中看起来几乎一样。
    for (const direction of ["up", "down"] as const) {
      let frontier = new Set<string>([selected]);
      for (let depth = 0; depth < 3 && frontier.size; depth += 1) {
        const next = new Set<string>();
        for (const edge of chart.edges) {
          if (direction === "down" && frontier.has(edge.from) && !active.has(edge.to)) next.add(edge.to);
          if (direction === "up" && frontier.has(edge.to) && !active.has(edge.from)) next.add(edge.from);
        }
        for (const id of next) active.add(id);
        frontier = next;
      }
    }
  }
  const updateChartGeometry = () => {
    const bounds = reviewChartBounds(view.placements, view.width, view.height);
    view.width = bounds.width;
    view.height = bounds.height;
    stage.style.width = `${view.width}px`;
    stage.style.height = `${view.height}px`;
    plane.style.width = `${Math.round(view.width * zoom)}px`;
    plane.style.height = `${Math.round(view.height * zoom)}px`;
    svg.setAttribute("width", String(view.width));
    svg.setAttribute("height", String(view.height));
    svg.setAttribute("viewBox", `0 0 ${view.width} ${view.height}`);
    reviewChartRenderEdges(edgeGroup, view, chart, selected, active);
  };
  updateChartGeometry();
  stage.append(svg);
  for (const placement of view.placements) {
    const node = placement.node;
    const isSelected = selected === node.id;
    const mute = Boolean(selected && !active.has(node.id));
    const displayStatus = showingRemoved ? "removed" : node.status || "unchanged";
    const button = reviewChartNodeElement(node, displayStatus, isSelected, mute);
    button.style.left = `${placement.x}px`;
    button.style.top = `${placement.y}px`;
    button.style.width = `${placement.w}px`;
    button.dataset.reviewNode = node.id;
    button.onclick = () => {
      if (button.dataset.dragMoved === "1") {
        delete button.dataset.dragMoved;
        return;
      }
      if (state.reviewGraphNodeId === node.id) {
        state.reviewGraphNodeId = null;
        state.reviewGraphFlowId = null;
        renderReview();
      } else {
        selectReviewGraphNode(flow.entry_id, node);
      }
    };
    bindReviewChartNodeDrag(button, placement, zoom, updateChartGeometry, (moved) => {
      if (!moved) return;
      reviewChartSavePositions(flow, view.placements);
      restoreButton.disabled = false;
    });
    stage.append(button);
  }
  // 画布本身可拖动平移；节点按钮保留点击和节点拖拽，不拦截。
  let dragging: { x: number; y: number; left: number; top: number } | null = null;
  canvas.addEventListener("pointerdown", (event) => {
    if ((event.target as HTMLElement).closest("button")) return;
    dragging = { x: event.clientX, y: event.clientY, left: canvas.scrollLeft, top: canvas.scrollTop };
    canvas.classList.add("dragging");
    canvas.setPointerCapture?.(event.pointerId);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!dragging) return;
    canvas.scrollLeft = dragging.left - (event.clientX - dragging.x);
    canvas.scrollTop = dragging.top - (event.clientY - dragging.y);
  });
  const stopPan = () => {
    dragging = null;
    canvas.classList.remove("dragging");
  };
  canvas.addEventListener("pointerup", stopPan);
  canvas.addEventListener("pointercancel", stopPan);
  block.append(canvas);
  const legend = el("div", "review-flow-chart-legend");
  for (const [shape, text] of [["start", "开始"], ["end", "结束"], ["throw-end", "异常结束"], ["process", "业务处理"], ["decision", "判断/循环"], ["db", "数据库"], ["mq", "MQ"], ["redis", "Redis"], ["external", "外部服务"], ["return", "返回/异常"]] as const) {
    legend.append(el("span", `review-flow-chart-legend-item shape-${shape}`, text));
  }
  for (const [kind, text] of [["condition", "条件边"], ["loop", "循环回边"], ["exception", "异常边"], ["call", "调用/异步交接"]] as const) {
    const item = el("span", `review-flow-chart-edge-legend edge-${kind}`, text);
    legend.append(item);
  }
  block.append(legend);
  return block;
}

function renderReviewRouteGraph(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): HTMLElement {
  if (reviewFlowChart(flow)?.nodes?.length && (flow?.chart?.nodes?.length || flow?.before_chart?.nodes?.length)) {
    return renderReviewBusinessChart(entry, flow);
  }
  const block = el("div", "review-route-block");
  const title = el("div", "review-route-head");
  title.append(
    el("div", "review-entry-block-title", "业务功能与主流程 · 本次提交影响"),
    badge(flow?.relation === "direct" ? "直接" : flow?.relation === "indirect" ? "间接" : "流程", flow?.relation === "direct" ? "green" : "amber"),
  );
  block.append(title);
  block.append(el("div", "review-route-copy", "节点和连线来自父提交/本次提交的源码快照、调用关系与异步等待/回填调用；锁、并发、Redis 看门狗会单独标记。节点状态按变更符号命中的源码行计算；实线为已确认，虚线为规则推断，点线为未解析。"));
  if (entry.impact_evidence) {
    block.append(el("code", "review-route-impact-evidence", entry.impact_evidence));
  }
  if (!flow?.graph?.nodes.length) {
    block.append(el("div", "review-empty", "当前快照没有节点级流程数据；下方仍保留步骤级流程对比和文件 Diff。"));
    return block;
  }
  const mode = state.reviewGraphMode;
  const view = reviewRouteView(flow, mode);
  const toolbar = el("div", "review-route-toolbar");
  const tabs = el("div", "review-route-tabs");
  for (const [value, label] of [["changes", "只看变化"], ["full", "查看完整流程"]] as const) {
    const button = el("button", `review-route-tab${mode === value ? " active" : ""}`, label);
    button.type = "button";
    button.onclick = () => {
      state.reviewGraphMode = value;
      renderReview();
      requestAnimationFrame(() => document.querySelector(".review-route-block")?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
    };
    tabs.append(button);
  }
  toolbar.append(tabs);
  const coverage = el("span", "review-route-coverage",
    mode === "changes"
      ? `显示 ${view.nodes.length} / ${view.total} 个节点 · 已折叠 ${view.hidden} 个未变化节点`
      : `完整流程 · ${view.total} 个节点`);
  toolbar.append(coverage);
  block.append(toolbar);

  if (view.layout === "branch" && flow.branches?.length) {
    const strip = el("div", "review-route-branch-strip");
    const branchNodes = new Set(flow.branches.flatMap((branch) => branch.steps.map((step) => step.node_id).filter(Boolean)));
    const hasExtras = flow.graph.nodes.some((node) => !branchNodes.has(node.id));
    for (const branch of flow.branches) {
      if (!branch.steps.length) continue;
      const tone = branch.kind === "agent" ? "branch-agent-label" : branch.kind === "http" ? "branch-http-label" : "branch-other-label";
      const label = branch.kind === "agent"
        ? "Agent 恢复 · 等待信号后"
        : `${reviewBranchKindLabel(branch.kind)} · ${branch.steps.length} 节点`;
      const item = el("span", `review-route-branch-label ${tone}`, label);
      item.title = branch.summary;
      strip.append(item);
    }
    if (hasExtras) strip.append(el("span", "review-route-branch-label branch-aux-label", "校验 / 数据"));
    const handoff = flow.handoffs?.[0];
    const hasAsync = Boolean(handoff) || flow.graph.nodes.some((node) =>
      ["async_wait", "async_complete", "async_tool", "agent"].includes(node.kind));
    if (hasAsync) {
      strip.append(el("span", `review-route-branch-handoff ${handoff?.certainty || "unresolved"}`,
        handoff ? (handoff.certainty === "confirmed" ? "跨线程交接" : "可能交接（待确认）") : "异步交接未确认"));
    }
    if (strip.childElementCount) block.append(strip);
  }

  const canvas = el("div", "review-route-canvas");
  canvas.dataset.layout = view.layout || "depth";
  const stage = el("div", "review-route-stage");
  stage.style.width = `${view.width}px`;
  stage.style.height = `${view.height}px`;
  canvas.append(stage);
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "review-route-svg");
  svg.setAttribute("width", String(view.width));
  svg.setAttribute("height", String(view.height));
  svg.setAttribute("viewBox", `0 0 ${view.width} ${view.height}`);
  svg.setAttribute("aria-hidden", "true");
  const defs = document.createElementNS("http://www.w3.org/2000/svg", "defs");
  for (const [id, color] of [["default", "#9eb5ad"], ["green", "#21845f"], ["red", "#c2413b"], ["amber", "#c47a16"]] as const) {
    const marker = document.createElementNS("http://www.w3.org/2000/svg", "marker");
    marker.setAttribute("id", `review-arrow-${id}`);
    marker.setAttribute("viewBox", "0 0 8 8");
    marker.setAttribute("refX", "7");
    marker.setAttribute("refY", "4");
    marker.setAttribute("markerWidth", "5");
    marker.setAttribute("markerHeight", "5");
    marker.setAttribute("orient", "auto-start-reverse");
    const arrow = document.createElementNS("http://www.w3.org/2000/svg", "path");
    arrow.setAttribute("d", "M 0 0 L 8 4 L 0 8 z");
    arrow.setAttribute("fill", color);
    marker.append(arrow);
    defs.append(marker);
  }
  svg.append(defs);
  const positionById = new Map(view.nodes.map((placement) => [placement.node.id, placement]));
  const nodeById = new Map(flow.graph.nodes.map((node) => [node.id, node]));
  for (const edge of view.edges) {
    const from = positionById.get(edge.from);
    const to = positionById.get(edge.to);
    if (!from || !to) continue;
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    const sameRow = Math.abs(from.y - to.y) < 2;
    const x1 = sameRow ? from.x + view.nodeWidth : from.x + view.nodeWidth / 2;
    const y1 = sameRow ? from.y + view.nodeHeight / 2 : from.y + view.nodeHeight;
    const x2 = sameRow ? to.x : to.x + view.nodeWidth / 2;
    const y2 = sameRow ? to.y + view.nodeHeight / 2 : to.y;
    if (sameRow) {
      path.setAttribute("d", `M ${x1} ${y1} L ${x2} ${y2}`);
    } else {
      const bend = Math.max(18, Math.abs(y2 - y1) / 2);
      path.setAttribute("d", `M ${x1} ${y1} C ${x1} ${y1 + bend}, ${x2} ${y2 - bend}, ${x2} ${y2}`);
    }
    path.setAttribute("fill", "none");
    const edgeFlags = `${edge.code_changed || edge.certainty_changed ? " content-changed" : ""}${edge.evidence_changed ? " evidence-changed" : ""}`;
    path.setAttribute("class", `review-route-edge edge-${edge.status} certainty-${edge.certainty}${edgeFlags}`);
    path.setAttribute("data-edge", edge.id);
    const arrow = edge.status === "added" ? "green" : edge.status === "removed" ? "red" : edge.status === "modified" ? "amber" : "default";
    path.setAttribute("marker-end", `url(#review-arrow-${arrow})`);
    const edgeTitle = document.createElementNS("http://www.w3.org/2000/svg", "title");
    edgeTitle.textContent = `${edge.title} · ${nodeById.get(edge.from)?.title || edge.from} → ${nodeById.get(edge.to)?.title || edge.to} · ${edge.evidence}`;
    path.append(edgeTitle);
    svg.append(path);
  }
  stage.append(svg);
  for (const placement of view.nodes) {
    const node = placement.node;
    const selected = state.reviewGraphNodeId === node.id && state.reviewGraphFlowId === flow.entry_id;
    const changeFlags = `${node.code_changed || node.certainty_changed ? " content-changed" : ""}${node.evidence_changed ? " evidence-changed" : ""}`;
    const button = el("button", `review-route-node kind-${node.kind} status-${node.status} certainty-${node.certainty}${changeFlags}${selected ? " selected" : ""}`);
    button.type = "button";
    button.dataset.reviewNode = node.id;
    const changeNote = [
      node.code_changed ? "源码/业务标签变化（不计入结构）" : "",
      node.certainty_changed ? "置信度变化（不计入结构）" : "",
      node.evidence_changed ? "证据位置变化（不计入结构）" : "",
    ].filter(Boolean).join("；");
    button.title = [node.evidence, changeNote].filter(Boolean).join("；");
    button.style.left = `${placement.x}px`;
    button.style.top = `${placement.y}px`;
    button.style.width = `${view.nodeWidth}px`;
    button.style.height = `${view.nodeHeight}px`;
    const top = el("span", "review-route-node-top");
    top.append(el("span", "review-route-node-kind", reviewGraphKindLabel(node.kind)));
    top.append(badge(reviewGraphStatusLabel(node.status), reviewGraphStatusTone(node.status)));
    if (node.certainty !== "confirmed") {
      top.append(badge(reviewCertaintyLabel(node.certainty), reviewCertaintyTone(node.certainty)));
    }
    const name = el("b", "review-route-node-title", node.business || node.title);
    const subtitle = el("span", "review-route-node-subtitle", node.symbol || node.detail);
    const meta = el("span", "review-route-node-meta");
    meta.append(el("code", "", node.file ? `${node.file.split("/").pop()}:${node.line}` : "源码位置未解析"));
    if (node.artifacts.route) meta.append(el("span", "review-route-node-route", node.artifacts.route));
    if (node.artifacts.topic) meta.append(el("span", "", `topic: ${node.artifacts.topic}`));
    if (node.artifacts.table) meta.append(el("span", "", `表: ${node.artifacts.table}`));
    button.append(top, name, subtitle, meta);
    button.onclick = () => selectReviewGraphNode(flow.entry_id, node);
    stage.append(button);
  }
  block.append(canvas);

  const legend = el("div", "review-route-legend");
  legend.append(
    el("span", "review-route-legend-item status-added", "新增"),
    el("span", "review-route-legend-item status-removed", "删除"),
    el("span", "review-route-legend-item status-modified", "结构修改"),
    el("span", "review-route-legend-item content-changed", "代码/置信度变化"),
    el("span", "review-route-legend-item evidence-changed", "位置更新"),
    el("span", "review-route-legend-item certainty-confirmed", "已确认"),
    el("span", "review-route-legend-item certainty-inferred", "推断"),
    el("span", "review-route-legend-item certainty-unresolved", "未解析"),
  );
  block.append(legend);

  if (view.edges.length) {
    const details = el("details", "review-route-edges");
    details.open = view.edges.length <= 4;
    details.append(el("summary", "", `关系与证据 · ${view.edges.length} 条`));
    const list = el("div", "review-route-edge-list");
    for (const edge of view.edges.slice(0, 30)) {
      const rowFlags = `${edge.code_changed || edge.certainty_changed ? " content-changed" : ""}${edge.evidence_changed ? " evidence-changed" : ""}`;
      const row = el("div", `review-route-edge-row edge-${edge.status}${rowFlags}`);
      const fromTitle = nodeById.get(edge.from)?.title || edge.from;
      const toTitle = nodeById.get(edge.to)?.title || edge.to;
      row.append(
        el("span", "review-route-edge-kind", edge.title),
        el("span", "review-route-edge-path", `${fromTitle} → ${toTitle}`),
        badge(reviewCertaintyLabel(edge.certainty), reviewCertaintyTone(edge.certainty)),
        el("code", "review-route-edge-evidence", reviewEvidenceBrief(edge.evidence) || "无源码位置"),
      );
      if (edge.code_changed || edge.certainty_changed) row.append(badge("代码/置信度", "blue"));
      if (edge.evidence_changed) row.append(badge("位置更新", "blue"));
      row.title = edge.evidence || "";
      list.append(row);
    }
    if (view.edges.length > 30) list.append(el("div", "review-route-edge-more", `另有 ${view.edges.length - 30} 条连线，切换“只看变化”可缩小范围。`));
    details.append(list);
    block.append(details);
  }
  return block;
}

function selectReviewGraphNode(flowId: string, node: ReviewGraphNode) {
  state.reviewGraphFlowId = flowId;
  state.reviewGraphNodeId = node.id;
  const file = state.review?.files.find((candidate) => candidate.path === node.file);
  if (file) {
    openReviewFile(node.file);
  } else {
    renderReview();
  }
  requestAnimationFrame(() => {
    const target = [...document.querySelectorAll<HTMLElement>("[data-review-node]")]
      .find((candidate) => candidate.dataset.reviewNode === node.id);
    target?.scrollIntoView({ block: "center", behavior: "smooth" });
  });
}

function selectedReviewRouteNode(flow: ReviewFlow): ReviewGraphNode | null {
  if (state.reviewGraphFlowId !== flow.entry_id || !state.reviewGraphNodeId) return null;
  const graph = reviewFlowChart(flow);
  return graph?.nodes.find((node) => node.id === state.reviewGraphNodeId) || null;
}

function reviewSignalBadges(signals: ReviewSignal[] | undefined): HTMLElement | null {
  if (!signals?.length) return null;
  const wrap = el("div", "review-signals");
  for (const signal of signals) {
    const item = el("span", `review-signal signal-${signal.kind || "other"}`, signal.label || signal.kind);
    item.title = signal.detail || signal.label || signal.kind;
    wrap.append(item);
  }
  return wrap;
}

function reviewCodeBlock(code: ReviewCodeLine[] | undefined, className: string): HTMLElement | null {
  if (!code?.length) return null;
  const block = el("div", `review-code-block ${className}`);
  for (const line of code) {
    const row = el("div", "review-code-line");
    row.append(el("span", "review-code-line-no", String(line.line)), el("code", "", line.text));
    block.append(row);
  }
  return block;
}

function reviewEvidenceBrief(value: string): string {
  return value
    .replace(/(?:[A-Za-z0-9_.-]+\/)+([A-Za-z0-9_.-]+\.(?:java|kt|ts|tsx|js|jsx|xml|yml|yaml|properties)):(\d+)/g, "$1:$2")
    .replace(/\s{2,}/g, " ")
    .trim();
}

function renderReviewNodeEvidence(flow: ReviewFlow, node: ReviewGraphNode): HTMLElement {
  const panel = el("section", "review-node-evidence");
  const head = el("div", "review-node-evidence-head");
  head.append(
    el("div", "review-node-evidence-title", `节点证据 · ${reviewGraphKindLabel(node.kind)}`),
    badge(reviewGraphStatusLabel(node.status), reviewGraphStatusTone(node.status)),
    badge(reviewCertaintyLabel(node.certainty), reviewCertaintyTone(node.certainty)),
  );
  panel.append(head);
  panel.append(el("b", "review-node-evidence-name", node.business || node.title));
  const details = el("div", "review-node-evidence-details");
  const detailRow = (label: string, value: string) => {
    if (!value) return;
    const row = el("div", "review-node-evidence-detail");
    row.append(el("span", "", label), el("span", "", value));
    details.append(row);
  };
  detailRow("业务动作", node.business || node.title);
  detailRow("置信度", `${Math.round((node.confidence || 0) * 100)}% · ${reviewCertaintyLabel(node.certainty)}`);
  detailRow("方法 / 接口", node.symbol || node.detail);
  detailRow("为什么进入", node.reason || "");
  detailRow("产生结果", node.outcome || "");
  panel.append(details);
  const beforeNode = flow.before_chart?.nodes.find((candidate) => candidate.id === node.id);
  if (node.status === "modified" && beforeNode) {
    const compare = el("div", "review-node-before-after");
    const beforeRow = el("div", "review-node-before-row");
    beforeRow.append(el("span", "review-node-before-label", "变更前"));
    beforeRow.append(el("b", "", beforeNode.title || beforeNode.business));
    if (beforeNode.detail && beforeNode.detail !== beforeNode.title) beforeRow.append(el("span", "", beforeNode.detail));
    beforeRow.append(el("code", "", reviewEvidenceBrief(beforeNode.evidence) || "无源码位置"));
    const afterRow = el("div", "review-node-before-row after");
    afterRow.append(el("span", "review-node-before-label", "变更后"));
    afterRow.append(el("b", "", node.title || node.business));
    if (node.detail && node.detail !== node.title) afterRow.append(el("span", "", node.detail));
    afterRow.append(el("code", "", reviewEvidenceBrief(node.evidence) || "无源码位置"));
    compare.append(beforeRow, afterRow);
    panel.append(compare);
  } else if (node.status === "removed") {
    panel.append(el("div", "review-node-before-note", "该步骤在本次提交中已移除；上方是移除前证据。"));
  } else if (node.status === "added") {
    panel.append(el("div", "review-node-before-note", "该步骤是本次提交新增；父提交没有同名节点。"));
  }
  const signals = reviewSignalBadges(node.signals);
  if (signals) panel.append(signals);
  const code = reviewCodeBlock(node.code, "review-node-code");
  if (code) panel.append(code);
  if (node.evidence) {
    const raw = document.createElement("details");
    raw.className = "review-node-raw-evidence";
    const summary = document.createElement("summary");
    summary.textContent = "源码位置与原始证据";
    raw.append(summary, el("code", "", node.evidence));
    panel.append(raw);
  }
  const artifacts = Object.entries(node.artifacts || {});
  if (artifacts.length) {
    const chips = el("div", "review-node-evidence-chips");
    for (const [key, value] of artifacts) chips.append(el("span", "review-node-evidence-chip", `${key}: ${value}`));
    panel.append(chips);
  }

  const graph = reviewFlowChart(flow);
  const nodeById = new Map((graph?.nodes || []).map((candidate) => [candidate.id, candidate]));
  const relations = (graph?.edges || [])
    .filter((edge) => edge.from === node.id || edge.to === node.id)
    .slice(0, 10);
  if (relations.length) {
    const list = el("div", "review-node-evidence-relations");
    for (const edge of relations) {
      const fromTitle = nodeById.get(edge.from)?.title || edge.from;
      const toTitle = nodeById.get(edge.to)?.title || edge.to;
      const row = el("div", "review-node-evidence-relation");
      row.append(
        el("span", "review-node-evidence-relation-kind", edge.title),
        el("span", "", `${fromTitle} → ${toTitle}`),
        badge(reviewCertaintyLabel(edge.certainty), reviewCertaintyTone(edge.certainty)),
        badge(`${Math.round((edge.confidence || 0) * 100)}%`, ""),
        el("code", "", reviewEvidenceBrief(edge.evidence) || "无源码位置"),
      );
      row.title = edge.evidence || "";
      list.append(row);
    }
    panel.append(list);
  }

  const pane = state.reviewPanes.find((candidate) => candidate.path === node.file);
  const detail = pane?.detail;
  if (detail && !detail.binary) {
    const source = node.status === "removed" ? detail.old_text : detail.new_text;
    const lines = source.split("\n");
    const lineNo = Math.max(1, node.line || 1);
    const from = Math.max(1, lineNo - 4);
    const to = Math.min(lines.length, lineNo + 6);
    if (lines.length && from <= to) {
      const snippet = el("pre", "review-node-snippet");
      for (let index = from; index <= to; index += 1) {
        const row = el("span", `review-node-snippet-line${index === lineNo ? " current" : ""}`);
        row.append(el("span", "review-node-snippet-no", String(index)), el("code", "", lines[index - 1] || " "));
        snippet.append(row);
      }
      panel.append(el("div", "review-node-evidence-label", `源码片段 · ${node.file.split("/").pop()}:${lineNo}`));
      panel.append(snippet);
    }
  } else if (node.file) {
    panel.append(el("div", "review-node-evidence-empty", pane?.loading ? "正在读取文件 Diff…" : "该节点没有可用的文件 Diff；上方保留静态证据和源码位置。"));
  }

  const actions = el("div", "review-node-evidence-actions");
  if (node.file && state.review?.files.some((file) => file.path === node.file)) {
    const open = el("button", "btn btn-compact", "查看完整 Diff");
    open.type = "button";
    open.onclick = () => openReviewFile(node.file);
    actions.append(open);
  }
  const clear = el("button", "btn btn-compact btn-ghost", "关闭节点证据");
  clear.type = "button";
  clear.onclick = () => {
    state.reviewGraphNodeId = null;
    state.reviewGraphFlowId = null;
    renderReview();
  };
  actions.append(clear);
  panel.append(actions);
  return panel;
}

function reviewFlowDelta(flow: ReviewFlow | undefined): { added: number; removed: number; changed: number } | null {
  // 文件监听兜底没有任务前流程快照；此时不能把当前流程全部算作“新增”。
  if (!flow || !flow.before_steps.length) return null;
  if (flow.chart?.nodes?.length && flow.before_chart?.nodes?.length) {
    const delta = reviewFlowGraphDelta(flow, true);
    if (delta) return {
      added: delta.addedNodes.length + delta.addedEdges.length,
      removed: delta.removedNodes.length + delta.removedEdges.length,
      changed: delta.changedNodes.length + delta.changedEdges.length,
    };
  }
  const beforeKeys = reviewStepKeys(flow.before_steps);
  const afterKeys = reviewStepKeys(flow.steps);
  const before = new Map(flow.before_steps.map((step, index) => [beforeKeys[index], step]));
  const after = new Map(flow.steps.map((step, index) => [afterKeys[index], step]));
  let added = 0;
  let removed = 0;
  let changed = 0;
  for (const [key, step] of after) {
    const old = before.get(key);
    if (!old) added += 1;
    else if (reviewStepStructurallyChanged(old, step)) changed += 1;
  }
  for (const key of before.keys()) if (!after.has(key)) removed += 1;
  return { added, removed, changed };
}

function reviewChangeSymbolKindLabel(kind: string): string {
  if (kind === "doc") return "文档变化";
  if (kind === "method") return "方法";
  if (kind === "constructor") return "构造方法";
  if (kind === "field") return "字段";
  if (kind === "class") return "类";
  if (kind === "config") return "配置键";
  return kind || "符号";
}

function renderReviewChangeSymbolOverview(files: ReviewFile[]): HTMLElement {
  const total = files.reduce((count, file) => count + (file.change_symbols?.length || 0), 0);
  const unresolved = files.filter((file) => !file.change_symbols?.length && !file.binary).length;
  const unresolvedRanges = files.reduce((count, file) => count + (file.unresolved_ranges?.length || 0), 0);
  const block = el("details", "review-symbol-overview");
  block.open = files.some((file) => file.change_symbols?.some((symbol) => symbol.kind === "doc"));
  const summary = el("summary", "review-symbol-summary");
  summary.append(
    el("span", "", `变更符号 · ${total}`),
    badge(`${files.length - unresolved}/${files.length} 文件有符号映射`, unresolved ? "amber" : "green"),
    unresolvedRanges ? badge(`${unresolvedRanges} 个未解析行段`, "amber") : badge("无未解析行段", "green"),
  );
  block.append(summary);
  block.append(el("div", "review-symbol-hint", "Git hunk 行号映射到父提交/本次提交的类、方法、字段或配置键；未映射的行段保留为“未解析变更”，不会丢弃。文件列表仍是 Diff 入口。"));
  const groups = el("div", "review-symbol-groups");
  for (const file of files) {
    const symbols = file.change_symbols || [];
    const ranges = file.unresolved_ranges || [];
    if (!symbols.length && !ranges.length) continue;
    const group = el("details", "review-symbol-group");
    group.open = Boolean(symbols.length);
    const head = el("summary", "review-symbol-group-head");
    head.title = file.path;
    head.append(
      el("code", "review-symbol-file", file.path),
      badge(reviewKindLabel(file.change_kind), file.change_kind === "deleted" ? "red" : file.change_kind === "added" ? "green" : ""),
      badge(`符号 ${symbols.length}`, symbols.length ? "green" : ""),
    );
    if (ranges.length) head.append(badge(`未解析行段 ${ranges.length}`, "amber"));
    group.append(head);
    if (symbols.length) {
      const list = el("div", "review-symbol-list");
      for (const symbol of symbols.slice(0, 24)) {
        const row = el("button", "review-symbol-row");
        row.type = "button";
        row.title = symbol.evidence;
        const mark = symbol.change === "added" ? "+" : symbol.change === "removed" ? "−" : "~";
        row.append(
          el("span", `review-symbol-mark change-${symbol.change}`, mark),
          el("span", "review-symbol-name", symbol.name),
          el("span", "review-symbol-kind", reviewChangeSymbolKindLabel(symbol.kind)),
          el("code", "review-symbol-line", `${symbol.file.split("/").pop()}:${symbol.line}`),
          el("span", "review-symbol-evidence", symbol.evidence),
        );
        row.onclick = () => openReviewFile(symbol.file);
        list.append(row);
      }
      if (symbols.length > 24) list.append(el("div", "review-symbol-more", `另有 ${symbols.length - 24} 个符号；文件列表可查看完整 Diff。`));
      group.append(list);
    }
    if (ranges.length) {
      const list = el("div", "review-symbol-ranges");
      for (const range of ranges) {
        const row = el("button", "review-symbol-range");
        row.type = "button";
        const oldPart = range.old_start ? `旧 L${range.old_start}${range.old_end > range.old_start ? `–${range.old_end}` : ""}` : "";
        const newPart = range.new_start ? `新 L${range.new_start}${range.new_end > range.new_start ? `–${range.new_end}` : ""}` : "";
        row.append(el("code", "", [oldPart, newPart].filter(Boolean).join(" · ") || "空变更范围"), el("span", "", "未映射到符号，无法判断业务影响"));
        row.onclick = () => openReviewFile(file.path);
        list.append(row);
      }
      group.append(list);
    }
    groups.append(group);
  }
  block.append(groups);
  return block;
}

function renderReviewOtherEntries(entries: ReviewOtherEntry[]): HTMLElement {
  const block = el("div", "review-other-entries");
  const head = el("div", "review-section-head");
  head.append(
    el("div", "review-section-title", `其他入口 · ${entries.length}`),
    badge("非 HTTP", "blue"),
  );
  block.append(head);
  block.append(el("div", "review-symbol-hint", "定时任务、MQ 消费者等入口只在源码有明确注解时保留；没有完整 HTTP 调用链，不强行拼接流程图。"));
  for (const entry of entries) {
    const row = el("button", "review-other-entry");
    row.type = "button";
    row.append(
      badge(entry.kind === "scheduled" ? "@Scheduled" : entry.kind === "mq_consumer" ? "MQ 消费" : "内部入口", entry.kind === "scheduled" ? "amber" : "blue"),
      el("b", "", entry.title),
      entry.kind === "mq_consumer"
        ? (entry.topic ? el("code", "", `topic: ${entry.topic}`) : el("span", "", "topic 未解析"))
        : el("code", "", entry.evidence.split(" · ").slice(-1)[0] || "注解入口"),
      el("code", "review-other-evidence", entry.evidence),
    );
    row.onclick = () => {
      if (state.review?.files.some((file) => file.path === entry.file)) openReviewFile(entry.file);
      else openSource(entry.file, entry.line);
    };
    block.append(row);
  }
  return block;
}

function renderReviewImpactSummary() {
  const box = $("#review-impact-summary");
  if (!box) return;
  const report = state.review;
  box.replaceChildren();
  if (state.reviewSource === "commit" && state.reviewCommitLoading) {
    box.append(el("div", "review-loading", "正在分析提交影响…"));
    return;
  }
  if (state.reviewSource === "commit" && state.reviewCommitError) {
    box.append(el("div", "error-box", state.reviewCommitError));
    return;
  }
  if (!report || (!report.session && !report.commit)) {
    box.append(el("div", "empty", state.reviewSource === "commit" ? "选择一个 Git 提交后查看提交影响。" : "当前还没有变更基线。先让 DSH Agent 开始一轮修改，或等待文件监听生成兜底审阅。"));
    return;
  }
  const isCommit = Boolean(report.commit);
  const isHistory = state.reviewSource === "turn";
  const summary = report.summary;
  const affected = report.entrypoints;
  const flows = report.flows;
  const comparableFlows = flows.filter((flow) => flow.before_steps.length > 0);
  const flowDelta = flows.reduce((total, flow) => {
    const delta = reviewFlowDelta(flow);
    if (!delta) return total;
    total.added += delta.added;
    total.removed += delta.removed;
    total.changed += delta.changed;
    return total;
  }, { added: 0, removed: 0, changed: 0 });
  const head = el("div", "review-impact-head");
  head.append(el("h2", "", "影响范围 · 链路详情"));
  const explain = el("p", "review-impact-explain", isCommit
    ? "提交 diff 是 Git 事实；下面的业务入口和主流程变化，是基于父提交与本次提交源码快照的静态推断，需要结合测试确认。"
    : isHistory
      ? `以下内容来自第 ${state.reviewTurnNumber ?? report.session?.turn ?? "—"} 轮冻结快照；入口、流程和测试关联都是静态分析，不代表已经验证。`
      : report.session!.agent === "文件监听"
        ? state.liveConnected
          ? `文件监听实时同步中${state.lastLiveAt ? `（最近 ${fmtClock(state.lastLiveAt)}）` : ""}；下列入口是根据工作区 diff 与静态调用图推断的影响，不是 Agent 归因。`
          : "文件监听已加载当前差异；实时连接断开，恢复后会自动补同步。下列入口不是 Agent 归因。"
        : "文件差异是代码事实；下面的业务入口和主流程变化是静态分析推断，需要结合测试确认。");
  head.append(explain);
  box.append(head);
  box.append(renderReviewBrief(report));

  if (!report.files.length) {
    const empty = el("div", "review-impact-empty");
    empty.append(
      badge("无代码变更", "amber"),
      el("b", "", "本次没有检测到代码变更，暂无影响流程"),
      el("span", "", isCommit
        ? "提交没有文件差异，未生成变更符号、入口或流程；这不代表已经验证通过。"
        : "没有文件差异，未生成变更符号、入口或流程；这不代表已经验证通过。"),
    );
    box.append(empty);
    return;
  }

  const metrics = el("div", "review-impact-metrics");
  const analysisPending = state.reviewImpactPending && !affected.length;
  const coveragePartial = report.impact_coverage === "partial" && !analysisPending;
  const coverageReasons = report.impact_coverage_reasons || [];
  const docSymbolCount = report.files.reduce((count, file) => count + (file.change_symbols || []).filter((symbol) => symbol.kind === "doc").length, 0);
  const hasRuntimeSymbol = report.files.some((file) => (file.change_symbols || []).some((symbol) => symbol.kind !== "doc"));
  const relationCounts = {
    direct: affected.filter((entry) => (entry.relation || reviewEntryTrace(entry, flows.find((flow) => flow.entry_id === entry.id)).relation) === "direct").length,
    indirect: affected.filter((entry) => (entry.relation || reviewEntryTrace(entry, flows.find((flow) => flow.entry_id === entry.id)).relation) === "indirect").length,
    module: report.related_entrypoints?.length || 0,
  };
  const testsNotRun = report.tests.filter((test) => (test.result || "not_run") === "not_run").length;
  const testsCommandPassed = report.tests.filter((test) => test.result === "command_passed").length;
  const testsCommandFailed = report.tests.filter((test) => test.result === "command_failed").length;
  const testHint = report.tests.length
    ? `${testsNotRun} 未运行${testsCommandPassed ? ` · ${testsCommandPassed} 命令通过` : ""}${testsCommandFailed ? ` · ${testsCommandFailed} 命令失败` : ""}`
    : "静态未匹配到测试";
  const entries: Array<[string, string, string, string]> = [
    ["代码变更", fmt(summary.files), isCommit ? "相对父提交" : "文件事实", "fact"],
    ["受影响入口", analysisPending ? "…" : coveragePartial && !affected.length ? "待确认" : fmt(affected.length), analysisPending ? "分析中" : coveragePartial && !affected.length ? "链路未解析，不能判定为 0" : `直接 ${relationCounts.direct} · 间接 ${relationCounts.indirect} · 同模块不计入 ${relationCounts.module}`, "infer"],
    ["变更符号", fmt(summary.symbols || 0), summary.unresolved_files ? `${summary.unresolved_files} 个文件未解析` : docSymbolCount ? `文档 ${docSymbolCount} · hunk → 符号` : "hunk → 符号", "fact"],
    ["主流程变化", comparableFlows.length ? fmt(flowDelta.added + flowDelta.removed + flowDelta.changed) : "—", comparableFlows.length ? `+${flowDelta.added} / −${flowDelta.removed} / ~${flowDelta.changed}` : isCommit ? "父提交无流程快照" : "无任务前流程基线", "infer"],
    ["相关测试", fmt(report.tests.length), testHint, "test"],
  ];
  for (const [label, value, hint, tone] of entries) {
    const card = el("div", `review-impact-metric ${tone}`);
    card.append(el("div", "review-impact-label", label), el("div", "review-impact-value", value), el("div", "review-impact-hint", hint));
    metrics.append(card);
  }
  box.append(metrics);
  if (state.reviewImpactPending) {
    box.append(el("div", "review-impact-pending", "文件差异已实时同步；正在分析受影响入口与主流程，完成后会自动更新…"));
  }

  const section = el("div", "review-impact-entries");
  const sectionHead = el("div", "review-section-head");
  sectionHead.append(
    el("div", "review-section-title", coveragePartial && !affected.length
      ? "可能受影响的业务功能与入口 · 链路未解析"
      : `受影响的业务功能与入口 · ${affected.length}`),
    badge(`直接 ${relationCounts.direct}`, relationCounts.direct ? "green" : ""),
    badge(`间接 ${relationCounts.indirect}`, relationCounts.indirect ? "amber" : ""),
    badge(`同模块不计入 ${relationCounts.module}`, relationCounts.module ? "blue" : ""),
  );
  section.append(sectionHead);
  if (!affected.length) {
    if (!state.reviewImpactPending) {
      if (coveragePartial) {
        const warning = el("div", "review-impact-unresolved");
        warning.append(el("b", "", "可能受影响但链路未解析"));
        warning.append(el("span", "", "不能据此判定为 0 影响；请检查下列未解析边界和文件 Diff。"));
        for (const reason of coverageReasons.slice(0, 4)) warning.append(el("code", "", reason));
        section.append(warning);
      } else if (summary.symbols && !hasRuntimeSymbol) {
        section.append(el("div", "review-impact-empty", isCommit
          ? "本次变更只有 Javadoc/注释变化，属于文档变化，不改变运行时行为；没有受影响 HTTP 入口。"
          : "本次变更只有 Javadoc/注释变化，属于文档变化，不改变运行时行为；没有受影响 HTTP 入口。"));
      } else if (summary.symbols) {
        section.append(el("div", "review-impact-empty", isCommit
          ? "未发现受影响 HTTP 入口；正向流程与反向调用可达性均已覆盖，但仍不排除运行时配置、跨仓库调用和外部依赖影响。"
          : "未发现受影响 HTTP 入口；内部任务、定时任务或非 Spring 代码仍可能未覆盖。"));
      } else {
        section.append(el("div", "review-impact-empty", "已找到变更文件，但未能映射到变更符号或 HTTP 入口；未解析行段已保留在下方，不能据此判定没有影响。"));
      }
    }
  }
  for (const entry of affected) section.append(renderReviewImpactEntry(report, entry));
  box.append(section);

  const otherEntries = report.other_entries || [];
  if (otherEntries.length) box.append(renderReviewOtherEntries(otherEntries));

  const related = report.related_entrypoints || [];
  if (related.length) {
    const details = el("details", "review-related-entries");
    details.append(el("summary", "", `同模块相关但无调用证据 · ${related.length}（不计入受影响流程）`));
    details.append(el("div", "review-symbol-hint", "这些入口与变更文件处于同一叶子目录，但流程节点和连线都没有命中变更符号；仅凭目录关系不能断言业务受影响。"));
    for (const entry of related.slice(0, 8)) {
      const row = el("div", "review-related-entry");
      row.append(
        el("span", `http-method method-${(entry.http_method || "get").toLowerCase()}`, entry.http_method || "HTTP"),
        el("code", "", entry.route),
        el("span", "", entry.impact_evidence || entry.reason),
      );
      details.append(row);
    }
    box.append(details);
  }

  box.append(renderReviewChangeSymbolOverview(report.files));
  box.append(renderFlowGraphOverview(flows, isCommit, isHistory));

  const codeRisks = reviewCodeRisks(report);
  if (codeRisks.length) {
    const risks = el("div", "review-impact-risks");
    risks.append(el("div", "review-section-title", "有代码证据的风险"));
    for (const risk of codeRisks.slice(0, 4)) {
      const row = el("div", "review-impact-risk");
      row.append(badge(risk.level === "high" ? "高" : risk.level === "medium" ? "中" : "提示", risk.level === "high" ? "red" : risk.level === "medium" ? "amber" : ""));
      row.append(el("span", "", risk.title));
      risks.append(row);
    }
    box.append(risks);
  }
}

function activeDiffPane(): DiffPane | null {
  return state.reviewPanes.find((pane) => pane.key === state.reviewActivePane) || null;
}

function activateDiffPane(key: string) {
  const pane = state.reviewPanes.find((candidate) => candidate.key === key);
  if (!pane) return;
  state.reviewActivePane = key;
  state.reviewOpenEntry = null;
  state.reviewActivePath = pane.info ? (pane.info.filePath || null) : pane.path;
  state.reviewDetail = pane.detail;
  if (pane.info) {
    state.reviewRelatedEntries = [];
  } else {
    syncReviewFileRelation(pane.path);
  }
  renderReview();
  if (!pane.info) scrollToRelatedEntry();
}

function closeDiffPane(key: string) {
  state.reviewPanes = state.reviewPanes.filter((pane) => pane.key !== key);
  if (state.reviewActivePane === key) {
    state.reviewActivePane = state.reviewPanes.length ? state.reviewPanes[state.reviewPanes.length - 1].key : null;
  }
  const active = activeDiffPane();
  state.reviewActivePath = active ? (active.info ? (active.info.filePath || null) : active.path) : null;
  state.reviewDetail = active?.detail || null;
  state.reviewRelatedEntries = active && !active.info ? relatedReviewEntryIds(active.path) : [];
  if (state.reviewPanes.length === 1) state.reviewLayout = "single";
  if (state.reviewPanes.length === 2 && state.reviewLayout === "grid") state.reviewLayout = "columns";
  renderReview();
}

function closeReviewFile() {
  state.reviewPanes = [];
  state.reviewActivePane = null;
  state.reviewOpenEntry = null;
  state.reviewActivePath = null;
  state.reviewDetail = null;
  state.reviewRelatedEntries = [];
  renderReview();
}

function dockMinLeft(): number {
  return window.innerWidth <= 1180 ? 360 : 460;
}

function clampDockWidth(width: number): number {
  const sidebar = window.innerWidth <= 1180 ? 200 : 248;
  const max = window.innerWidth - sidebar - 6 - dockMinLeft();
  return Math.max(340, Math.min(max, Math.round(width)));
}

function applyDockWidth() {
  const app = document.querySelector(".app") as HTMLElement | null;
  if (!app) return;
  if (state.reviewDockWidth == null) {
    app.style.removeProperty("--diff-width");
    return;
  }
  const width = clampDockWidth(state.reviewDockWidth);
  state.reviewDockWidth = width;
  app.style.setProperty("--diff-width", `${width}px`);
}

function bindDiffResizer() {
  const resizer = $("#diff-resizer") as HTMLElement | null;
  if (!resizer) return;
  let moving = false;
  const move = (event: PointerEvent) => {
    if (!moving) return;
    event.preventDefault();
    state.reviewDockWidth = clampDockWidth(window.innerWidth - event.clientX);
    applyDockWidth();
  };
  const stop = () => {
    if (!moving) return;
    moving = false;
    document.body.classList.remove("diff-resizing");
  };
  resizer.addEventListener("pointerdown", (event) => {
    if (state.reviewPanes.length === 0 && !state.reviewOpenEntry) return;
    event.preventDefault();
    moving = true;
    document.body.classList.add("diff-resizing");
    resizer.setPointerCapture?.(event.pointerId);
  });
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
  resizer.addEventListener("dblclick", () => {
    state.reviewDockWidth = null;
    applyDockWidth();
  });
  resizer.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const current = state.reviewDockWidth ?? window.innerWidth * 0.42;
    state.reviewDockWidth = clampDockWidth(current + (event.key === "ArrowLeft" ? 24 : -24));
    applyDockWidth();
  });
  window.addEventListener("resize", () => applyDockWidth(), { passive: true });
}

function bindDiffFlowSplitter() {
  const splitter = $("#diff-flow-splitter") as HTMLElement | null;
  const workspace = $("#diff-workspace") as HTMLElement | null;
  const related = $("#diff-related-flow") as HTMLElement | null;
  if (!splitter || !workspace || !related) return;
  let moving = false;
  const move = (event: PointerEvent) => {
    if (!moving) return;
    event.preventDefault();
    const rect = workspace.getBoundingClientRect();
    if (rect.height <= 0) return;
    const percent = ((event.clientY - rect.top) / rect.height) * 100;
    state.reviewFlowHeight = Math.min(76, Math.max(34, percent));
    related.style.setProperty("--review-flow-height", `${state.reviewFlowHeight}%`);
  };
  const stop = () => {
    if (!moving) return;
    moving = false;
    document.body.classList.remove("diff-flow-resizing");
  };
  splitter.addEventListener("pointerdown", (event) => {
    if (splitter.hidden) return;
    event.preventDefault();
    moving = true;
    document.body.classList.add("diff-flow-resizing");
    splitter.setPointerCapture?.(event.pointerId);
  });
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
  splitter.addEventListener("dblclick", () => {
    state.reviewFlowHeight = 72;
    related.style.setProperty("--review-flow-height", "72%");
  });
  splitter.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    state.reviewFlowHeight = Math.min(
      76,
      Math.max(34, state.reviewFlowHeight + (event.key === "ArrowUp" ? 5 : -5)),
    );
    related.style.setProperty("--review-flow-height", `${state.reviewFlowHeight}%`);
  });
}

function focusReviewDiffLine() {
  const line = state.reviewTargetLine;
  const paneKey = state.reviewActivePane;
  if (!line || !paneKey) return;
  requestAnimationFrame(() => {
    const article = [...document.querySelectorAll<HTMLElement>(".diff-pane")]
      .find((node) => node.dataset.paneKey === paneKey);
    if (!article || !article.isConnected) return;
    const rows = [...article.querySelectorAll<HTMLElement>(".review-diff-line")];
    const exact = rows.find((row) => Number(row.dataset.newLine) === line)
      || rows.find((row) => Number(row.dataset.oldLine) === line);
    // 方法起点可能在 hunk 外（diff 只展示改动上下文）。精确命中失败时
    // 定位最近的可见行，至少把用户带到包含该方法的 diff 片段。
    const target = exact || rows
      .filter((row) => row.dataset.newLine || row.dataset.oldLine)
      .sort((left, right) => {
        const leftLine = Number(left.dataset.newLine || left.dataset.oldLine);
        const rightLine = Number(right.dataset.newLine || right.dataset.oldLine);
        return Math.abs(leftLine - line) - Math.abs(rightLine - line);
      })[0];
    if (!target) return;
    rows.forEach((row) => row.classList.remove("review-diff-target"));
    target.classList.add("review-diff-target");
    target.scrollIntoView({ block: "center", behavior: "smooth" });
    // 给异步 render 一点时间复用高亮，随后释放目标行，避免后续滚动反复跳回。
    setTimeout(() => {
      if (state.reviewTargetLine === line) state.reviewTargetLine = null;
    }, 1200);
  });
}


function renderReviewDiff() {
  const workspace = $("#diff-workspace");
  const grid = $("#diff-workspace-grid");
  const related = $("#diff-related-flow");
  const resizer = $("#diff-resizer");
  const splitter = $("#diff-flow-splitter");
  const flowToggle = $("#diff-flow-toggle") as HTMLButtonElement | null;
  const app = document.querySelector(".app") as HTMLElement | null;
  if (!workspace || !grid || !related || !resizer || !app) return;
  const pane = activeDiffPane();
  const flowEntry = state.reviewOpenEntry
    ? state.review?.entrypoints.find((entry) => entry.id === state.reviewOpenEntry)
    : null;
  if (!pane && !flowEntry) {
    workspace.hidden = true;
    workspace.classList.remove("flow-expanded");
    app.classList.remove("workspace-open");
    resizer.hidden = true;
    if (splitter) splitter.hidden = true;
    if (flowToggle) {
      flowToggle.disabled = true;
      flowToggle.textContent = "展开流程";
    }
    state.reviewFlowExpanded = false;
    grid.replaceChildren();
    grid.hidden = true;
    related.hidden = true;
    related.classList.remove("has-diffs");
    related.replaceChildren();
    return;
  }
  workspace.hidden = false;
  app.classList.add("workspace-open");
  resizer.hidden = false;
  applyDockWidth();

  const canSplit = Boolean(flowEntry && pane);
  if (!canSplit) state.reviewFlowExpanded = false;
  related.hidden = !flowEntry;
  related.classList.toggle("has-diffs", canSplit);
  related.style.setProperty("--review-flow-height", `${state.reviewFlowHeight}%`);
  workspace.classList.toggle("flow-expanded", state.reviewFlowExpanded && canSplit);
  if (splitter) splitter.hidden = !canSplit || state.reviewFlowExpanded;
  if (flowToggle) {
    flowToggle.disabled = !canSplit;
    flowToggle.textContent = state.reviewFlowExpanded ? "恢复 Diff" : "展开流程";
    flowToggle.title = state.reviewFlowExpanded ? "恢复流程图与 Diff 分屏" : "展开流程图并暂时收起下方 Diff";
  }
  if (flowEntry) {
    const flow = state.review?.flows.find((candidate) => candidate.entry_id === flowEntry.id);
    const selected = flow ? selectedReviewRouteNode(flow) : null;
    related.replaceChildren(
      ...(flow && selected ? [renderReviewNodeEvidence(flow, selected)] : []),
      renderReviewEntryDetail(flowEntry, flow),
    );
  } else {
    related.replaceChildren();
  }

  if (pane) {
    grid.hidden = false;
    grid.className = `diff-workspace-grid layout-${state.reviewLayout}`;
    grid.replaceChildren(...state.reviewPanes.map((item, index) => renderDiffPane(item, index)));
  } else {
    grid.hidden = true;
    grid.replaceChildren();
  }

  const title = $("#diff-workspace-title");
  const meta = $("#diff-workspace-meta");
  if (title) title.textContent = pane ? pane.path : `${flowEntry!.http_method} ${flowEntry!.route}`;
  focusReviewDiffLine();
  if (meta) {
    meta.replaceChildren();
    if (pane) {
      meta.append(badge(pane.context, state.reviewSource === "commit" ? "green" : ""));
      const file = state.review?.files.find((candidate) => candidate.path === pane.path);
      if (file?.old_path) meta.append(el("span", "", `${file.old_path} → ${pane.path}`));
      if (file) meta.append(el("span", "", `+${fmt(file.added)} / -${fmt(file.deleted)}`));
      meta.append(el("span", "", `${state.reviewPanes.length} / 4 个窗格`));
      if (flowEntry) meta.append(el("span", "diff-meta-flow", `流程 · ${flowEntry.http_method} ${flowEntry.route}`));
    } else if (flowEntry) {
      meta.append(badge("接口流程", "green"));
      if (flowEntry.feature) meta.append(el("span", "", reviewFeatureName(flowEntry)));
      if (flowEntry.controller) meta.append(el("span", "", flowEntry.controller));
      meta.append(el("span", "", "点关联文件查看 diff"));
    }
  }

  document.querySelectorAll<HTMLButtonElement>("[data-diff-layout]").forEach((button) => {
    if (!pane) {
      button.disabled = true;
      button.classList.remove("active");
      return;
    }
    button.classList.toggle("active", button.dataset.diffLayout === state.reviewLayout);
    button.disabled = state.reviewPanes.length < 2 && button.dataset.diffLayout !== "single";
  });
}

function renderDiffInfo(info: DiffInfo): HTMLElement {
  const box = el("div", "diff-info");
  box.append(el("div", "diff-info-title", info.title));
  const table = el("div", "diff-info-grid");
  for (const line of info.lines) {
    if (!line.value) continue;
    const row = el("div", "diff-info-row");
    row.append(el("span", "diff-info-label", line.label), el("span", "diff-info-value", line.value));
    table.append(row);
  }
  if (table.childElementCount) box.append(table);
  if (info.note) box.append(el("div", "diff-info-note", info.note));
  if (info.source) {
    const source = el("button", "btn btn-compact", "查看源码位置");
    source.type = "button";
    source.onclick = () => openSource(info.source!.path, info.source!.line);
    box.append(source);
  }
  return box;
}
function openInfoPane(info: DiffInfo, context: string) {
  const key = `info:${context}:${info.title}`;
  let pane = state.reviewPanes.find((candidate) => candidate.key === key);
  if (!pane) {
    if (state.reviewPanes.length >= 4) {
      toast("最多同时看 4 个窗格，请先关闭一个", true);
      return;
    }
    pane = {
      key,
      path: info.title,
      context,
      turnKey: null,
      detail: null,
      error: "",
      loading: false,
      info,
    };
    state.reviewPanes.push(pane);
  } else {
    pane.info = info;
  }
  state.reviewActivePane = key;
  state.reviewOpenEntry = null;
  state.reviewActivePath = info.filePath || null;
  state.reviewDetail = null;
  state.reviewRelatedEntries = info.filePath ? relatedReviewEntryIds(info.filePath) : [];
  if (state.reviewPanes.length === 1) state.reviewLayout = "single";
  if (state.reviewPanes.length === 2 && state.reviewLayout === "single") state.reviewLayout = "columns";
  if (state.reviewPanes.length >= 3) state.reviewLayout = "grid";
  renderReview();
}

function renderDiffPane(pane: DiffPane, index: number): HTMLElement {
  const article = el("article", `diff-pane${pane.key === state.reviewActivePane ? " active" : ""}`);
  article.dataset.paneKey = pane.key;
  const head = el("div", "diff-pane-head");
  const heading = el("div", "diff-pane-heading");
  const path = el("b", "diff-pane-path", `${String(index + 1).padStart(2, "0")}  ${pane.path}`);
  path.title = pane.path;
  const meta = el("div", "diff-pane-meta");
  meta.append(el("span", "", pane.context));
  const file = state.review?.files.find((candidate) => candidate.path === pane.path);
  if (file) meta.append(el("span", "", `+${fmt(file.added)} / -${fmt(file.deleted)}`));
  if (pane.loading) meta.append(el("span", "", "加载中…"));
  heading.append(path, meta);
  const close = el("button", "diff-pane-close", "×");
  close.type = "button";
  close.title = "关闭这个 diff";
  close.onclick = (event: Event) => {
    event.stopPropagation();
    closeDiffPane(pane.key);
  };
  head.append(heading, close);
  article.append(head);

  const body = el("div", "diff-pane-body");
  body.scrollTop = pane.scrollTop || 0;
  body.addEventListener("scroll", () => { pane.scrollTop = body.scrollTop; }, { passive: true });
  if (pane.info) {
    body.append(renderDiffInfo(pane.info));
  } else if (pane.error) body.append(el("div", "error-box", `diff 加载失败：${pane.error}`));
  if (pane.detail) {
    if (pane.detail.binary) {
      body.append(el("div", "review-empty", "二进制文件，无法显示文本 diff。"));
    } else if (!pane.detail.patch) {
      body.append(el("div", "review-empty", "没有可显示的文本 diff。"));
    } else {
      body.append(reviewPatchElement(pane.detail.patch));
      if (pane.detail.truncated) body.append(el("div", "review-empty", "diff 已截断。"));
    }
  } else if (!pane.error) {
    body.append(el("div", "diff-pane-loading", pane.loading ? "正在读取该文件差异…" : "等待打开文件。"));
  }
  article.append(body);
  const restoreScroll = pane.scrollTop || 0;
  if (restoreScroll) {
    requestAnimationFrame(() => {
      if (body.isConnected) body.scrollTop = restoreScroll;
    });
  }
  article.onclick = () => activateDiffPane(pane.key);
  return article;
}

function openDiffPane(
  path: string,
  context: string,
  turnKey: string | null,
  load: () => Promise<ReviewFileDetail>,
  associate = true,
) {
  const key = `${turnKey || context}:${path}`;
  let pane = state.reviewPanes.find((candidate) => candidate.key === key);
  if (!pane) {
    if (state.reviewPanes.length >= 4) {
      toast("最多同时看 4 个 diff，请先关闭一个窗格", true);
      return;
    }
    pane = { key, path, context, turnKey, detail: null, error: "", loading: true };
    state.reviewPanes.push(pane);
    if (state.reviewPanes.length === 1) state.reviewLayout = "single";
    if (state.reviewPanes.length === 2 && state.reviewLayout === "single") state.reviewLayout = "columns";
    if (state.reviewPanes.length >= 3) state.reviewLayout = "grid";
  }
  state.reviewActivePane = key;
  state.reviewActivePath = path;
  state.reviewDetail = pane.detail;
  if (associate) syncReviewFileRelation(path);
  else state.reviewRelatedEntries = [];
  renderReview();
  if (associate) scrollToRelatedEntry();

  pane.loading = true;
  pane.error = "";
  renderReviewDiff();
  load()
    .then((detail) => {
      const target = state.reviewPanes.find((candidate) => candidate.key === key);
      if (!target) return;
      target.detail = detail;
      target.error = "";
      target.loading = false;
      if (state.reviewActivePane === key) {
        state.reviewDetail = detail;
      }
      renderReviewDiff();
      if (state.reviewActivePane === key && state.reviewTargetLine) {
        requestAnimationFrame(focusReviewDiffLine);
      }
    })
    .catch((error: any) => {
      const target = state.reviewPanes.find((candidate) => candidate.key === key);
      if (!target) return;
      target.error = error?.message || String(error);
      target.loading = false;
      renderReviewDiff();
    });
}

function reviewPatchElement(patch: string): HTMLElement {
  const pre = el("pre", "review-diff");
  let oldLine = 0;
  let newLine = 0;
  for (const line of patch.split("\n")) {
    let tone = "context";
    let oldNo = "";
    let newNo = "";
    if (line.startsWith("@@")) {
      tone = "hunk";
      const hunk = line.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/);
      if (hunk) {
        oldLine = Number(hunk[1]);
        newLine = Number(hunk[2]);
      }
    } else if (line.startsWith("+++") || line.startsWith("---") || line.startsWith("\\")) {
      tone = "meta";
    } else if (line.startsWith("+")) {
      tone = "add";
      newNo = String(newLine++);
    } else if (line.startsWith("-")) {
      tone = "del";
      oldNo = String(oldLine++);
    } else {
      oldNo = String(oldLine++);
      newNo = String(newLine++);
    }
    const row = el("span", `review-diff-line review-diff-${tone}`);
    if (tone === "context" || tone === "add" || tone === "del") {
      if (oldNo) row.dataset.oldLine = oldNo;
      if (newNo) row.dataset.newLine = newNo;
    }
    row.append(
      el("span", "review-diff-no", oldNo),
      el("span", "review-diff-no", newNo),
      el("span", "review-diff-text", line || " "),
    );
    pre.append(row);
  }
  return pre;
}

function reviewEntryFiles(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): ReviewFile[] {
  const report = state.review;
  if (!report) return [];
  const evidence = (flow?.steps || []).map((step) => step.evidence).join(" ");
  const related = report.files.filter((file) => file.path === entry.file || evidence.includes(file.path));
  return related.length ? related : report.files;
}

function reviewEvidenceMatchesFile(evidence: string, path: string): boolean {
  if (!evidence || !path) return false;
  const normalized = evidence.replace(/\\/g, "/");
  const target = path.replace(/\\/g, "/");
  const escaped = target.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`(^|[\\s(])${escaped}(?=[:\\s)]|$)`).test(normalized);
}

function reviewEntryRelatedPaths(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): string[] {
  const paths = new Set<string>();
  if (entry.file) paths.add(entry.file);
  for (const step of [...(flow?.before_steps || []), ...(flow?.steps || [])]) {
    if (!step.evidence) continue;
    for (const file of state.review?.files || []) {
      if (reviewEvidenceMatchesFile(step.evidence, file.path)) paths.add(file.path);
    }
  }
  const graph = flow?.graph;
  for (const node of graph?.nodes || []) {
    if (node.file && state.review?.files.some((file) => file.path === node.file)) paths.add(node.file);
  }
  for (const edge of graph?.edges || []) {
    if (edge.file && state.review?.files.some((file) => file.path === edge.file)) paths.add(edge.file);
  }
  return [...paths];
}

function relatedReviewEntryIds(path: string | null): string[] {
  if (!path || !state.review) return [];
  const result: string[] = [];
  for (const entry of state.review.entrypoints) {
    const flow = state.review.flows.find((candidate) => candidate.entry_id === entry.id);
    if (reviewEntryRelatedPaths(entry, flow).includes(path)) result.push(entry.id);
  }
  return result;
}

function syncReviewFileRelation(path: string | null) {
  state.reviewRelatedEntries = relatedReviewEntryIds(path);
}

function scrollToRelatedEntry() {
  requestAnimationFrame(() => {
    document.querySelector(".review-entry.is-related")?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  });
}

function openReviewEntry(entry: DshTurnEntrypoint) {
  if (state.reviewOpenEntry === entry.id) {
    // 收起入口详情时保留右侧 diff，避免历史轮次的代码证据被一起清空。
    state.reviewOpenEntry = null;
    state.reviewRelatedEntries = [];
    state.reviewGraphFlowId = null;
    state.reviewGraphNodeId = null;
    renderReview();
    return;
  }
  state.reviewGraphFlowId = entry.id;
  state.reviewGraphNodeId = null;
  state.reviewGraphMode = "changes";
  state.reviewFlowExpanded = false;
  const flow = state.review?.flows.find((candidate) => candidate.entry_id === entry.id);
  const relatedPaths = reviewEntryRelatedPaths(entry, flow);
  const relatedFiles = (state.review?.files || []).filter((file) => relatedPaths.includes(file.path));
  // 没有直接关联文件时，不要清空用户已经在看的历史 diff；影响入口可能
  // 只能按同模块推断，右侧代码证据仍应保留。
  const preserveCurrent = !relatedFiles.length && state.reviewPanes.length > 0;
  const keepCurrent = preserveCurrent || Boolean(state.reviewActivePath && relatedPaths.includes(state.reviewActivePath));
  state.reviewOpenEntry = entry.id;
  state.reviewRelatedEntries = relatedToEntryIds(entry.id);
  if (!preserveCurrent) {
    state.reviewPanes = [];
    state.reviewActivePane = null;
    state.reviewDetail = null;
  }
  if (!keepCurrent) state.reviewActivePath = null;
  renderReview();
  if (preserveCurrent) return;
  const target = keepCurrent ? state.reviewActivePath : relatedFiles[0]?.path || null;
  if (target) openReviewFile(target);
}

function relatedToEntryIds(entryId: string): string[] {
  const path = state.reviewActivePath;
  if (!path) return [entryId];
  const related = relatedReviewEntryIds(path);
  return related.includes(entryId) ? related : [entryId];
}

type ReviewFlowMark = "added" | "removed" | "changed" | "code" | "evidence" | "hit" | "selected" | "same";

function reviewStepKey(step: ReviewFlowStep, occurrence = 0): string {
  // 新报告优先用后端节点 ID；只有旧缓存没有 node_id 时才退回同名序号。
  if (step.node_id) return `node:${step.node_id}`;
  return `${step.phase}|${step.kind}|${occurrence}`;
}

function reviewStepKeys(steps: ReviewFlowStep[]): string[] {
  const counts = new Map<string, number>();
  return steps.map((step) => {
    const base = `${step.phase}|${step.kind}`;
    const occurrence = counts.get(base) || 0;
    counts.set(base, occurrence + 1);
    return reviewStepKey(step, occurrence);
  });
}

function reviewStepStructurallyChanged(before: ReviewFlowStep, after: ReviewFlowStep): boolean {
  return before.phase !== after.phase || before.kind !== after.kind;
}

function reviewStepCodeChanged(before: ReviewFlowStep, after: ReviewFlowStep): boolean {
  return before.title !== after.title
    || before.detail !== after.detail
    || before.certainty !== after.certainty
    || JSON.stringify(before.code || []) !== JSON.stringify(after.code || []);
}

function reviewStepEvidenceChanged(before: ReviewFlowStep, after: ReviewFlowStep): boolean {
  return before.evidence !== after.evidence;
}

interface ReviewFlowEdge {
  from: string;
  to: string;
  fromKey: string;
  toKey: string;
  key: string;
  detail?: string;
  evidence?: string;
}

interface ReviewFlowGraphNodeChange {
  before: ReviewFlowStep;
  after: ReviewFlowStep;
}

interface ReviewFlowGraphDelta {
  addedNodes: ReviewFlowStep[];
  removedNodes: ReviewFlowStep[];
  /// 只统计拓扑/关系类型变化。
  changedNodes: ReviewFlowGraphNodeChange[];
  addedEdges: ReviewFlowEdge[];
  removedEdges: ReviewFlowEdge[];
  /// 只统计拓扑/关系类型变化。
  changedEdges: ReviewFlowEdge[];
  /// 源码、业务标签或置信度变化，不进入结构统计。
  contentNodes: ReviewFlowGraphNodeChange[];
  contentEdges: ReviewFlowEdge[];
  /// 文件/行号/证据文本变化，不进入结构统计。
  evidenceNodes: ReviewFlowGraphNodeChange[];
  evidenceEdges: ReviewFlowEdge[];
}

function reviewFlowEdges(steps: ReviewFlowStep[], keys = reviewStepKeys(steps)): ReviewFlowEdge[] {
  const edges: ReviewFlowEdge[] = [];
  for (let index = 0; index < steps.length - 1; index += 1) {
    const from = steps[index];
    const to = steps[index + 1];
    const fromKey = keys[index];
    const toKey = keys[index + 1];
    edges.push({
      from: from.title,
      to: to.title,
      fromKey,
      toKey,
      key: `${fromKey} -> ${toKey}`,
    });
  }
  return edges;
}

function reviewGraphNodeAsStep(node: ReviewGraphNode): ReviewFlowStep {
  return {
    phase: node.kind,
    kind: node.kind,
    title: node.business || node.title,
    detail: node.symbol || node.detail,
    evidence: node.evidence,
    risk: node.status !== "unchanged",
    code: node.code,
    signals: node.signals,
    node_id: node.id,
    certainty: node.certainty,
  };
}

function reviewNodeCodeChanged(before: ReviewGraphNode, after: ReviewGraphNode): boolean {
  return Boolean(after.code_changed || after.certainty_changed)
    || after.title !== before.title
    || after.detail !== before.detail
    || after.business !== before.business
    || after.symbol !== before.symbol
    || after.certainty !== before.certainty
    || (after.line === before.line
      && JSON.stringify((after.code || []).map((line) => line.text)) !== JSON.stringify((before.code || []).map((line) => line.text)));
}

function reviewNodeEvidenceChanged(before: ReviewGraphNode, after: ReviewGraphNode): boolean {
  return Boolean(after.evidence_changed)
    || after.file !== before.file
    || after.line !== before.line
    || after.evidence !== before.evidence;
}

function reviewEdgeCodeChanged(before: ReviewGraphEdge, after: ReviewGraphEdge): boolean {
  return Boolean(after.code_changed || after.certainty_changed)
    || after.title !== before.title
    || after.certainty !== before.certainty;
}

function reviewEdgeEvidenceChanged(before: ReviewGraphEdge, after: ReviewGraphEdge): boolean {
  return Boolean(after.evidence_changed)
    || after.file !== before.file
    || after.line !== before.line
    || after.evidence !== before.evidence;
}

function reviewFlowGraphDelta(flow: ReviewFlow | undefined, chart = false): ReviewFlowGraphDelta | null {
  const before = chart ? flow?.before_chart : flow?.before_graph;
  const after = chart ? flow?.chart : flow?.graph;
  if (!flow || !before?.nodes?.length || !after) return null;
  const beforeNodes = new Map(before.nodes.map((node) => [node.id, node]));
  const afterNodes = new Map(after.nodes.map((node) => [node.id, node]));
  const addedNodes = after.nodes
    .filter((node) => !beforeNodes.has(node.id))
    .map(reviewGraphNodeAsStep);
  const removedNodes = before.nodes
    .filter((node) => !afterNodes.has(node.id))
    .map(reviewGraphNodeAsStep);
  const existingNodes = after.nodes
    .map((node) => ({ after: node, before: beforeNodes.get(node.id) }))
    .filter((item): item is { after: ReviewGraphNode; before: ReviewGraphNode } => Boolean(item.before));
  const changedNodes = existingNodes
    .filter((item) => item.after.status === "modified" || item.after.kind !== item.before.kind)
    .map((item) => ({ before: reviewGraphNodeAsStep(item.before), after: reviewGraphNodeAsStep(item.after) }));
  const contentNodes = existingNodes
    .filter((item) => item.after.status !== "modified" && item.after.kind === item.before.kind)
    .filter((item) => reviewNodeCodeChanged(item.before, item.after))
    .map((item) => ({ before: reviewGraphNodeAsStep(item.before), after: reviewGraphNodeAsStep(item.after) }));
  const evidenceNodes = existingNodes
    .filter((item) => item.after.status !== "modified" && item.after.kind === item.before.kind)
    .filter((item) => reviewNodeEvidenceChanged(item.before, item.after))
    .map((item) => ({ before: reviewGraphNodeAsStep(item.before), after: reviewGraphNodeAsStep(item.after) }));
  const beforeEdges = new Map(before.edges.map((edge) => [edge.id, edge]));
  const afterEdges = new Map(after.edges.map((edge) => [edge.id, edge]));
  const edgeLabel = (edge: ReviewGraphEdge) =>
    `${afterNodes.get(edge.from)?.business || afterNodes.get(edge.from)?.title || beforeNodes.get(edge.from)?.title || edge.from} → ${afterNodes.get(edge.to)?.business || afterNodes.get(edge.to)?.title || beforeNodes.get(edge.to)?.title || edge.to}`;
  const beforeEdgeLabel = (edge: ReviewGraphEdge) =>
    `${beforeNodes.get(edge.from)?.business || beforeNodes.get(edge.from)?.title || edge.from} → ${beforeNodes.get(edge.to)?.business || beforeNodes.get(edge.to)?.title || edge.to}`;
  const addedEdges = after.edges
    .filter((edge) => !beforeEdges.has(edge.id))
    .map((edge) => ({
      from: edgeLabel(edge),
      to: "",
      fromKey: edge.from,
      toKey: edge.to,
      key: edge.id,
      evidence: edge.file ? `${edge.file}:${edge.line}` : edge.evidence,
    }));
  const removedEdges = before.edges
    .filter((edge) => !afterEdges.has(edge.id))
    .map((edge) => ({
      from: beforeEdgeLabel(edge),
      to: "",
      fromKey: edge.from,
      toKey: edge.to,
      key: edge.id,
      evidence: edge.file ? `${edge.file}:${edge.line}` : edge.evidence,
    }));
  const existingEdges = after.edges
    .map((edge) => ({ after: edge, before: beforeEdges.get(edge.id) }))
    .filter((item): item is { after: ReviewGraphEdge; before: ReviewGraphEdge } => Boolean(item.before));
  const changedEdges = existingEdges
    .filter((item) => item.after.status === "modified"
      || item.after.from !== item.before.from
      || item.after.to !== item.before.to
      || item.after.kind !== item.before.kind)
    .map((item) => ({
      from: edgeLabel(item.after),
      to: "",
      fromKey: item.after.from,
      toKey: item.after.to,
      key: item.after.id,
      detail: "连线两端或关系类型变化",
      evidence: item.after.file ? `${item.after.file}:${item.after.line}` : item.after.evidence,
    }));
  const contentEdges = existingEdges
    .filter((item) => !(item.after.status === "modified"
      || item.after.from !== item.before.from
      || item.after.to !== item.before.to
      || item.after.kind !== item.before.kind))
    .filter((item) => reviewEdgeCodeChanged(item.before, item.after))
    .map((item) => ({
      from: edgeLabel(item.after),
      to: "",
      fromKey: item.after.from,
      toKey: item.after.to,
      key: item.after.id,
      detail: "关系说明或置信度变化",
      evidence: item.after.file ? `${item.after.file}:${item.after.line}` : item.after.evidence,
    }));
  const evidenceEdges = existingEdges
    .filter((item) => !(item.after.status === "modified"
      || item.after.from !== item.before.from
      || item.after.to !== item.before.to
      || item.after.kind !== item.before.kind))
    .filter((item) => reviewEdgeEvidenceChanged(item.before, item.after))
    .map((item) => ({
      from: edgeLabel(item.after),
      to: "",
      fromKey: item.after.from,
      toKey: item.after.to,
      key: item.after.id,
      detail: `证据位置 ${item.before.file}:${item.before.line} → ${item.after.file}:${item.after.line}`,
      evidence: item.after.file ? `${item.after.file}:${item.after.line}` : item.after.evidence,
    }));
  return {
    addedNodes, removedNodes, changedNodes, addedEdges, removedEdges, changedEdges,
    contentNodes, contentEdges, evidenceNodes, evidenceEdges,
  };
}

function reviewGraphCount(graph: ReviewFlowGraphDelta): number {
  return (
    graph.addedNodes.length +
    graph.removedNodes.length +
    graph.changedNodes.length +
    graph.addedEdges.length +
    graph.removedEdges.length +
    graph.changedEdges.length
  );
}

interface FlowDeltaItem {
  group: string;
  tone: "green" | "red" | "amber" | "blue";
  title: string;
  detail?: string;
  evidence?: string;
  file: string;
}

interface FlowDeltaDir {
  name: string;
  dirs: Map<string, FlowDeltaDir>;
  files: Array<{ name: string; path: string }>;
}

function flowDeltaEvidenceFile(evidence: string | undefined): string {
  if (!evidence) return "";
  const location = evidence.split(" · ")[0]?.trim() || "";
  const located = storyLocation(location);
  if (located) return located.file;
  const withoutLine = location.replace(/:\d+$/, "");
  if (/\.[A-Za-z0-9]+$/.test(withoutLine)) return withoutLine;
  return "";
}

function flowDeltaDir(): FlowDeltaDir {
  return { name: "", dirs: new Map(), files: [] };
}

function flowDeltaTree(paths: string[]): FlowDeltaDir {
  const root = flowDeltaDir();
  for (const path of paths) {
    const parts = path.split("/").filter(Boolean);
    if (!parts.length) continue;
    let node = root;
    for (const part of parts.slice(0, -1)) {
      let child = node.dirs.get(part);
      if (!child) {
        child = { name: part, dirs: new Map(), files: [] };
        node.dirs.set(part, child);
      }
      node = child;
    }
    node.files.push({ name: parts[parts.length - 1], path });
  }
  return root;
}

function flowDeltaCommonDir(paths: string[]): string {
  if (!paths.length) return "";
  const dirs = paths.map((path) => path.split("/").slice(0, -1));
  let common = dirs[0];
  for (const dir of dirs.slice(1)) {
    let end = 0;
    while (end < common.length && end < dir.length && common[end] === dir[end]) end += 1;
    common = common.slice(0, end);
  }
  return common.join("/");
}

function compactFlowDeltaDir(source: FlowDeltaDir): FlowDeltaDir {
  const result: FlowDeltaDir = { name: source.name, dirs: new Map(), files: source.files };
  for (const child of source.dirs.values()) {
    let compacted = compactFlowDeltaDir(child);
    while (!compacted.files.length && compacted.dirs.size === 1) {
      const only = [...compacted.dirs.values()][0];
      compacted = { name: `${compacted.name}/${only.name}`, dirs: only.dirs, files: only.files };
    }
    result.dirs.set(compacted.name, compacted);
  }
  return result;
}

function reviewFlowChangedPaths(flow: ReviewFlow): string[] {
  const report = state.review;
  if (!report) return [];
  const evidence: string[] = [];
  const push = (value: string | undefined) => {
    if (value) evidence.push(value);
  };
  for (const step of [...(flow.before_steps || []), ...(flow.steps || [])]) push(step.evidence);
  for (const graph of [flow.before_graph, flow.graph, flow.before_chart, flow.chart]) {
    if (!graph) continue;
    for (const node of graph.nodes || []) push(node.evidence);
    for (const edge of graph.edges || []) push(edge.evidence);
  }
  return report.files
    .filter((file) => evidence.some((item) => reviewEvidenceMatchesFile(item, file.path)))
    .map((file) => file.path);
}

function renderFlowDeltaBrowser(
  groups: Array<{ label: string; tone: "green" | "red" | "amber" | "blue"; items: Array<{ title: string; detail?: string; evidence?: string }> }>,
  flowChangedPaths: string[] = [],
): HTMLElement {
  const items: FlowDeltaItem[] = groups.flatMap((group) =>
    group.items.map((item) => ({
      group: group.label,
      tone: group.tone,
      title: item.title,
      detail: item.detail,
      evidence: item.evidence,
      file: flowDeltaEvidenceFile(item.evidence),
    })),
  );
  const files = [...new Set(items.map((item) => item.file).filter(Boolean))].sort();
  const unlocated = items.filter((item) => !item.file);
  const browser = el("div", "flow-delta-browser");
  const tree = el("aside", "flow-delta-tree");
  const code = el("section", "flow-delta-code");
  const evidence = el("aside", "flow-delta-evidence");
  browser.append(tree, code, evidence);

  const treeHead = el("div", "flow-delta-pane-head");
  treeHead.append(el("b", "", "变更文件"), el("span", "", `${files.length}`));
  tree.append(treeHead);
  const treeBody = el("div", "flow-delta-tree-body");
  tree.append(treeBody);

  const evidenceHead = el("div", "flow-delta-pane-head");
  evidenceHead.append(el("b", "", "证据定位"), el("span", "", `${items.length}`));
  evidence.append(evidenceHead);
  const evidenceBody = el("div", "flow-delta-evidence-body");
  evidence.append(evidenceBody);

  let activeFile: string | null = files[0] || (unlocated.length ? "" : null);
  let activeKey = "";
  let request = 0;
  const cache = new Map<string, ReviewFileDetail>();
  const fileButtons = new Map<string, HTMLButtonElement>();
  const evidenceButtons = new Map<string, HTMLButtonElement>();

  const showEmpty = (message: string) => {
    code.replaceChildren(el("div", "flow-delta-code-empty", message));
  };

  const showDiff = async (item: FlowDeltaItem) => {
    activeKey = `${item.group}:${item.title}:${item.evidence || ""}`;
    for (const [key, button] of evidenceButtons) button.classList.toggle("active", key === activeKey);
    if (!item.file) {
      code.replaceChildren(
        el("div", "flow-delta-code-head", item.group),
        el("div", "flow-delta-code-empty", item.detail || "这条证据没有可定位的文件。"),
      );
      return;
    }
    const current = ++request;
    const repoId = state.activeRepoId;
    if (!repoId) {
      showEmpty("当前没有打开的仓库。");
      return;
    }
    const changedFile = state.review?.files.some((file) => file.path === item.file);
    if (!changedFile) {
      const location = storyLocation(item.evidence || "");
      if (flowChangedPaths.length) {
        await renderFlowDeltaRelated(item, location, current);
      } else {
        await renderFlowDeltaSource(item, location, current);
      }
      return;
    }
    const cached = cache.get(item.file);
    if (cached) {
      renderFlowDeltaDiff(item, cached);
      return;
    }
    code.replaceChildren(
      el("div", "flow-delta-code-head", item.group),
      el("div", "flow-delta-code-empty", "正在读取代码变更…"),
    );
    try {
      const detail = await api<ReviewFileDetail>(reviewFileEndpoint(repoId, item.file));
      cache.set(item.file, detail);
      if (current === request) renderFlowDeltaDiff(item, detail);
    } catch (error) {
      if (current === request) {
        code.replaceChildren(
          el("div", "flow-delta-code-head", item.group),
          el("div", "flow-delta-code-error", `代码变更加载失败：${error.message}`),
        );
      }
    }
  };

  const renderFlowDeltaDiff = (item: FlowDeltaItem, detail: ReviewFileDetail) => {
    const head = el("div", "flow-delta-code-head");
    head.append(el("b", "", "代码变更"), badge(item.group, item.tone));
    if (detail.binary) {
      code.replaceChildren(head, el("div", "flow-delta-code-empty", "二进制文件，无法展示文本差异。"));
      return;
    }
    if (!detail.patch) {
      code.replaceChildren(head, el("div", "flow-delta-code-empty", "该文件没有可展示的文本差异。"));
      return;
    }
    const hunk = detail.patch.indexOf("@@");
    const pre = reviewPatchElement(hunk > 0 ? detail.patch.slice(hunk) : detail.patch);
    pre.classList.add("flow-delta-diff");
    code.replaceChildren(head, pre);
    if (detail.truncated) code.append(el("div", "flow-delta-code-note", "diff 已截断。"));
  };

  const renderFlowDeltaRelated = async (
    item: FlowDeltaItem,
    location: { file: string; line: number } | null,
    current: number,
  ) => {
    const head = el("div", "flow-delta-code-head");
    head.append(el("b", "", "代码变更"), badge(item.group, item.tone));
    const note = el("div", "flow-delta-related-note");
    note.append(el("span", "", `证据位置在未改动文件中；下面展示同一流程内的 ${Math.min(flowChangedPaths.length, 3)} 个代码改动。`));
    if (location) {
      const source = el("button", "flow-delta-source-link", "查看原证据源码");
      source.type = "button";
      source.onclick = () => void openSource(item.file, location.line);
      note.append(source);
    }
    code.replaceChildren(head, note, el("div", "flow-delta-code-empty", "正在读取关联代码改动…"));
    const loaded: Array<{ path: string; detail: ReviewFileDetail }> = [];
    for (const path of flowChangedPaths.slice(0, 3)) {
      try {
        let detail = cache.get(path);
        if (!detail) {
          detail = await api<ReviewFileDetail>(reviewFileEndpoint(state.activeRepoId!, path));
          cache.set(path, detail);
        }
        loaded.push({ path, detail });
      } catch {
        // A related file may not be readable in this review context; keep the others.
      }
      if (current !== request) return;
    }
    if (current !== request) return;
    if (!loaded.length) {
      await renderFlowDeltaSource(item, location, current);
      return;
    }
    const chunks = loaded.map(({ path, detail }) => {
      const section = el("div", "flow-delta-related-file");
      section.append(el("div", "flow-delta-related-title", path.split("/").pop() || path));
      if (detail.binary) {
        section.append(el("div", "flow-delta-code-empty", "二进制文件，无法展示文本差异。"));
      } else if (!detail.patch) {
        section.append(el("div", "flow-delta-code-empty", "该文件没有可展示的文本差异。"));
      } else {
        const hunk = detail.patch.indexOf("@@");
        const pre = reviewPatchElement(hunk > 0 ? detail.patch.slice(hunk) : detail.patch);
        pre.classList.add("flow-delta-diff");
        section.append(pre);
      }
      return section;
    });
    const children: HTMLElement[] = [head, note, ...chunks];
    if (flowChangedPaths.length > 3) {
      children.push(el("div", "flow-delta-code-note", `另有 ${flowChangedPaths.length - 3} 个关联文件，请在左侧文件树查看。`));
    }
    code.replaceChildren(...children);
  };

  const renderFlowDeltaSource = async (
    item: FlowDeltaItem,
    location: { file: string; line: number } | null,
    current: number,
  ) => {
    const head = el("div", "flow-delta-code-head");
    head.append(el("b", "", "源码定位"), badge(item.group, item.tone));
    const target = Math.max(1, location?.line || 1);
    code.replaceChildren(head, el("div", "flow-delta-code-empty", "正在读取证据行附近源码…"));
    try {
      const query = new URLSearchParams({ path: item.file, line: String(target) });
      const data = await api<SourceSnippet>(`/api/repositories/${state.activeRepoId}/source?${query}`);
      if (current !== request) return;
      const pre = el("pre", "flow-delta-source");
      for (const raw of data.excerpt.split("\n")) {
        const line = el("span", "source-line");
        const match = raw.match(/^\s*(\d+)\s{2}/);
        if (match && Number(match[1]) === data.line) line.classList.add("is-target");
        line.textContent = raw || " ";
        pre.append(line);
      }
      code.replaceChildren(
        head,
        el("div", "flow-delta-related-note", "该文件本次没有改动，以下为证据行附近的源码上下文。"),
        pre,
      );
    } catch (error) {
      if (current !== request) return;
      code.replaceChildren(head, el("div", "flow-delta-code-error", `源码读取失败：${error.message}`));
    }
  };

  const renderEvidence = () => {
    evidenceBody.replaceChildren();
    evidenceButtons.clear();
    if (activeFile === null) {
      evidenceBody.append(el("div", "flow-delta-code-empty", "先在左侧选择文件。"));
      return;
    }
    const list = items.filter((item) => item.file === activeFile);
    if (!list.length) {
      evidenceBody.append(el("div", "flow-delta-code-empty", "没有可定位的证据。"));
      return;
    }
    for (const item of list) {
      const key = `${item.group}:${item.title}:${item.evidence || ""}`;
      const button = el("button", "flow-delta-evidence-button");
      button.type = "button";
      button.append(
        el("span", `flow-delta-evidence-kind ${item.tone}`, item.group),
        el("b", "", item.title),
      );
      button.classList.toggle("active", key === activeKey);
      button.onclick = () => void showDiff(item);
      evidenceButtons.set(key, button);
      evidenceBody.append(button);
    }
  };

  const selectFile = (path: string) => {
    activeFile = path;
    activeKey = "";
    request += 1;
    for (const [file, button] of fileButtons) button.classList.toggle("active", file === path);
    renderEvidence();
    showEmpty("点击右侧“证据定位”查看对应代码变更。");
  };

  const common = flowDeltaCommonDir(files);
  const relative = (path: string) => common && path.startsWith(`${common}/`) ? path.slice(common.length + 1) : path;
  const absolute = (path: string) => common && !path.startsWith("/") ? `${common}/${path}` : path;
  if (common) treeBody.append(el("div", "flow-delta-tree-root", common.split("/").filter(Boolean).pop() || common));
  const root = compactFlowDeltaDir(flowDeltaTree(files.map(relative)));
  const renderDir = (dir: FlowDeltaDir, holder: HTMLElement, depth: number) => {
    for (const child of [...dir.dirs.values()].sort((left, right) => left.name.localeCompare(right.name))) {
      const folder = el("details", "flow-delta-folder");
      folder.open = true;
      const summary = el("summary", "flow-delta-folder-head");
      summary.style.paddingLeft = `${6 + depth * 10}px`;
      summary.append(el("span", "flow-delta-folder-name", child.name));
      folder.append(summary);
      const body = el("div", "flow-delta-folder-body");
      folder.append(body);
      renderDir(child, body, depth + 1);
      holder.append(folder);
    }
    for (const file of dir.files.sort((left, right) => left.name.localeCompare(right.name))) {
      const fullPath = absolute(file.path);
      const button = el("button", "flow-delta-file", file.name);
      button.type = "button";
      button.style.paddingLeft = `${6 + depth * 10}px`;
      button.classList.toggle("active", fullPath === activeFile);
      button.onclick = () => selectFile(fullPath);
      fileButtons.set(fullPath, button);
      holder.append(button);
    }
  };
  renderDir(root, treeBody, 0);
  if (unlocated.length) {
    const button = el("button", "flow-delta-file flow-delta-file-unlocated", "未定位证据");
    button.type = "button";
    button.classList.toggle("active", activeFile === "");
    button.onclick = () => selectFile("");
    fileButtons.set("", button);
    treeBody.append(button);
  }

  if (activeFile === null) {
    treeBody.append(el("div", "flow-delta-code-empty", "没有可定位的变更文件。"));
    evidenceBody.append(el("div", "flow-delta-code-empty", "没有证据位置。"));
    showEmpty("没有可展示的流程变更证据。");
  } else {
    selectFile(activeFile);
  }
  return browser;
}

function renderFlowGraphDelta(flow: ReviewFlow | undefined, open = false, chart = false): HTMLElement {
  const block = el("div", "review-flow-graph");
  const graph = reviewFlowGraphDelta(flow, chart);
  if (!flow || !graph) {
    block.append(el("div", "review-flow-hit-note", "没有变更前流程快照，无法判断节点或连线的增删改；只能查看当前流程。"));
    return block;
  }
  const structural = reviewGraphCount(graph);
  const contentCount = graph.contentNodes.length + graph.contentEdges.length;
  const evidenceCount = graph.evidenceNodes.length + graph.evidenceEdges.length;
  const total = structural + contentCount + evidenceCount;
  const summary = el("div", "review-flow-graph-summary");
  summary.append(
    badge(`流程结构 · 节点 +${graph.addedNodes.length} / −${graph.removedNodes.length} / ~${graph.changedNodes.length}`, graph.addedNodes.length || graph.removedNodes.length || graph.changedNodes.length ? "amber" : ""),
    badge(`流程结构 · 连线 +${graph.addedEdges.length} / −${graph.removedEdges.length} / ~${graph.changedEdges.length}`, graph.addedEdges.length || graph.removedEdges.length || graph.changedEdges.length ? "amber" : ""),
    badge(`代码/置信度 · 节点 ${graph.contentNodes.length} · 连线 ${graph.contentEdges.length}`, contentCount ? "blue" : ""),
    badge(`证据位置 · 节点 ${graph.evidenceNodes.length} · 连线 ${graph.evidenceEdges.length}`, evidenceCount ? "blue" : ""),
  );
  block.append(summary);
  if (total === 0) {
    block.append(el("div", "review-flow-delta-empty", "没有检测到流程结构或代码/证据变化；文件内容变化仍需查看代码 diff。"));
    return block;
  }
  const details = el("details", "review-flow-graph-details");
  details.open = open;
  details.append(el("summary", "", `展开流程结构与代码/证据变化 · ${total} 项`));
  const changedNodeItems = graph.changedNodes.map((item) => {
    const fields: string[] = [];
    if (item.before.phase !== item.after.phase) fields.push("阶段");
    if (item.before.kind !== item.after.kind) fields.push("节点类型");
    return {
      title: item.after.title,
      detail: `· ${fields.length ? fields.join("、") : "结构状态"}`,
      evidence: item.after.evidence || "",
    };
  });
  const contentNodeItems = graph.contentNodes.map((item) => {
    const fields: string[] = [];
    if (item.before.title !== item.after.title) fields.push("业务标签");
    if (item.before.detail !== item.after.detail) fields.push("方法/说明");
    if (item.before.certainty !== item.after.certainty) fields.push("置信度");
    if (JSON.stringify(item.before.code || []) !== JSON.stringify(item.after.code || [])) fields.push("源码");
    return {
      title: item.after.title,
      detail: `· ${fields.length ? fields.join("、") : "代码证据"}`,
      evidence: item.after.evidence || "",
    };
  });
  const evidenceNodeItems = graph.evidenceNodes.map((item) => ({
    title: item.after.title,
    detail: "· 文件/行号或证据文本更新",
    evidence: item.after.evidence || "",
  }));
  const groups = [
    { label: "新增节点", tone: "green" as const, items: graph.addedNodes },
    { label: "删除节点", tone: "red" as const, items: graph.removedNodes },
    { label: "结构修改节点", tone: "amber" as const, items: changedNodeItems },
    { label: "新增连线", tone: "green" as const, items: graph.addedEdges.map((edge) => ({ title: edge.to ? `${edge.from} → ${edge.to}` : edge.from, evidence: edge.evidence })) },
    { label: "删除连线", tone: "red" as const, items: graph.removedEdges.map((edge) => ({ title: edge.to ? `${edge.from} → ${edge.to}` : edge.from, evidence: edge.evidence })) },
    { label: "结构修改连线", tone: "amber" as const, items: graph.changedEdges.map((edge) => ({ title: edge.to ? `${edge.from} → ${edge.to}` : edge.from, detail: edge.detail, evidence: edge.evidence })) },
    { label: "代码/置信度变化节点", tone: "blue" as const, items: contentNodeItems },
    { label: "代码/置信度变化连线", tone: "blue" as const, items: graph.contentEdges.map((edge) => ({ title: edge.to ? `${edge.from} → ${edge.to}` : edge.from, detail: edge.detail, evidence: edge.evidence })) },
    { label: "证据位置更新节点", tone: "blue" as const, items: evidenceNodeItems },
    { label: "证据位置更新连线", tone: "blue" as const, items: graph.evidenceEdges.map((edge) => ({ title: edge.to ? `${edge.from} → ${edge.to}` : edge.from, detail: edge.detail, evidence: edge.evidence })) },
  ];
  details.append(renderFlowDeltaBrowser(groups, reviewFlowChangedPaths(flow)));

  block.append(details);
  return block;
}

function renderFlowGraphOverview(
  flows: ReviewFlow[],
  isCommit: boolean,
  isHistory: boolean,
): HTMLElement {
  const section = el("div", "review-section review-flow-overview");
  const head = el("div", "review-section-head");
  head.append(el("div", "review-section-title", `主流程前后对比 · ${flows.length} 个入口`), badge("结构 / 代码 / 证据", "amber"));
  section.append(head);
  const comparable = flows.filter((flow) => flow.before_steps.length > 0);
  if (!comparable.length) {
    section.append(el("div", "review-empty", flows.length
      ? `有 ${flows.length} 个入口，但没有变更前流程快照（${isCommit ? "父提交无流程或旧版本未构建" : isHistory ? "该轮开始前未保存流程" : "旧会话或未收到 turn_start"}），无法判断节点/连线增删改。`
      : "这一轮没有构建出业务入口主流程，暂无前后对比。"));
    return section;
  }
  let nodeChanges = 0;
  let edgeChanges = 0;
  let contentChanges = 0;
  let evidenceChanges = 0;
  let changedFlows = 0;
  for (const flow of comparable) {
    const graph = reviewFlowGraphDelta(flow, true) || reviewFlowGraphDelta(flow);
    if (!graph) continue;
    const graphCount = reviewGraphCount(graph);
    nodeChanges += graph.addedNodes.length + graph.removedNodes.length + graph.changedNodes.length;
    edgeChanges += graph.addedEdges.length + graph.removedEdges.length + graph.changedEdges.length;
    contentChanges += graph.contentNodes.length + graph.contentEdges.length;
    evidenceChanges += graph.evidenceNodes.length + graph.evidenceEdges.length;
    if (graphCount) changedFlows += 1;
  }
  const summary = el("div", "review-flow-overview-summary");
  summary.append(
    badge(`可比入口 ${comparable.length}`, "blue"),
    badge(`结构变化 · 节点 ${nodeChanges} / 连线 ${edgeChanges}`, nodeChanges || edgeChanges ? "amber" : ""),
    badge(`代码/置信度变化 ${contentChanges}`, contentChanges ? "blue" : ""),
    badge(`证据位置更新 ${evidenceChanges}`, evidenceChanges ? "blue" : ""),
    badge(`有结构变化的入口 ${changedFlows}`, changedFlows ? "amber" : ""),
  );
  section.append(summary);
  if (!changedFlows && !contentChanges && !evidenceChanges) {
    section.append(el("div", "review-flow-delta-empty", `已逐入口比对 ${comparable.length} 个入口，没有检测到流程结构或代码/证据变化；文件内容变化仍需查看右侧 diff。`));
    return section;
  }
  if (!changedFlows) {
    section.append(el("div", "review-flow-delta-empty", `已逐入口比对 ${comparable.length} 个入口，没有检测到流程结构变化；另有 ${contentChanges} 项代码/置信度变化、${evidenceChanges} 项证据位置更新，未计入结构统计。展开下方入口可查看具体代码与证据。`));
  } else if (contentChanges || evidenceChanges) {
    section.append(el("div", "review-flow-delta-empty", `代码/置信度变化 ${contentChanges} 项、证据位置更新 ${evidenceChanges} 项未计入结构变化，已在上方展开区按变更类型列出。`));
  }
  const detailed = flows.filter((flow) => {
    const graph = reviewFlowGraphDelta(flow, true) || reviewFlowGraphDelta(flow);
    if (!graph) return false;
    return reviewGraphCount(graph) > 0
      || graph.contentNodes.length > 0 || graph.contentEdges.length > 0
      || graph.evidenceNodes.length > 0 || graph.evidenceEdges.length > 0;
  });
  for (const flow of detailed.slice(0, 6)) {
    const block = el("div", "review-flow-overview-entry");
    block.append(el("div", "review-flow-overview-route", `${flow.http_method} ${flow.route}`));
    block.append(renderFlowGraphDelta(flow, true, Boolean(flow.chart?.nodes?.length)));
    section.append(block);
  }
  if (detailed.length > 6) section.append(el("div", "map-more", `还有 ${detailed.length - 6} 个入口有流程或证据变化。`));
  return section;
}

function reviewFlowColumn(
  title: string,
  steps: ReviewFlowStep[],
  marks: Map<string, ReviewFlowMark>,
  keys = reviewStepKeys(steps),
): HTMLElement {
  const column = el("div", "review-flow-column");
  column.append(el("div", "review-flow-column-title", title));
  const map = el("div", "review-flow-map");
  steps.forEach((step, index) => {
    const mark = marks.get(keys[index]) || "same";
    const node = el("div", `review-flow-node ${mark}`);
    node.append(
      el("span", "review-flow-node-no", String(index + 1).padStart(2, "0")),
      el("span", "review-flow-node-title", step.title),
    );
    if (mark === "added") node.append(badge("新增", "green"));
    else if (mark === "removed") node.append(badge("删除", "red"));
    else if (mark === "changed") node.append(badge("结构变化", "amber"));
    else if (mark === "code") node.append(badge("代码变化", "blue"));
    else if (mark === "evidence") node.append(badge("位置更新", "blue"));
    else if (mark === "hit") node.append(badge("命中文件", "amber"));
    else if (mark === "selected") node.append(badge("当前文件", "green"));
    map.append(node);
    if (index < steps.length - 1) map.append(el("span", "review-flow-arrow", "→"));
  });
  column.append(map);
  return column;
}

function reviewBranchNode(flow: ReviewFlow, step: ReviewFlowStep): ReviewGraphNode | undefined {
  if (!step.node_id) return undefined;
  return flow.graph?.nodes.find((node) => node.id === step.node_id);
}

function reviewBranchStepState(
  flow: ReviewFlow,
  step: ReviewFlowStep,
  changedPaths: string[],
  selectedPath: string | null,
): { label: string; tone: string; className: string } {
  const node = reviewBranchNode(flow, step);
  const selected = Boolean(
    (node && state.reviewGraphFlowId === flow.entry_id && state.reviewGraphNodeId === node.id)
    || (selectedPath && reviewEvidenceMatchesFile(step.evidence, selectedPath)),
  );
  if (selected) return { label: "当前文件", tone: "green", className: "selected" };
  if (node?.status === "added") return { label: "新增", tone: "green", className: "added" };
  if (node?.status === "removed") return { label: "删除", tone: "red", className: "removed" };
  if (node?.status === "modified") return { label: "修改", tone: "amber", className: "changed" };
  if (changedPaths.some((path) => reviewEvidenceMatchesFile(step.evidence, path))) {
    return { label: "命中文件", tone: "amber", className: "hit" };
  }
  return { label: "未变化", tone: "", className: "same" };
}

function renderReviewBranchStep(
  flow: ReviewFlow,
  step: ReviewFlowStep,
  index: number,
  changedPaths: string[],
  selectedPath: string | null,
): HTMLElement {
  const node = reviewBranchNode(flow, step);
  const stateBadge = reviewBranchStepState(flow, step, changedPaths, selectedPath);
  const row = el("div", `review-flow-step review-branch-step ${stateBadge.className}`);
  row.setAttribute("role", "button");
  row.tabIndex = 0;
  const top = el("div", "review-flow-step-top");
  top.append(
    el("span", "review-flow-step-no", String(index + 1).padStart(2, "0")),
    el("span", "review-flow-step-title", step.title),
    badge(stateBadge.label, stateBadge.tone),
  );
  if (node?.code_changed || node?.certainty_changed) {
    top.append(badge("代码/置信度", "blue"));
  }
  if (node?.evidence_changed) top.append(badge("位置更新", "blue"));
  if (node && node.certainty !== "confirmed") {
    top.append(badge(reviewCertaintyLabel(node.certainty), reviewCertaintyTone(node.certainty)));
  }
  if (step.risk) top.append(badge("未解析", "amber"));
  row.append(top);
  if (step.detail) row.append(el("div", "review-flow-step-detail", step.detail));
  const signals = reviewSignalBadges(step.signals);
  if (signals) row.append(signals);
  const code = reviewCodeBlock(step.code, "review-step-code");
  if (code) row.append(code);
  if (step.evidence) row.title = step.evidence;
  if (node) {
    const activate = () => selectReviewGraphNode(flow.entry_id, node);
    row.onclick = activate;
    row.onkeydown = (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate();
      }
    };
  }
  return row;
}

function reviewBranchKindLabel(kind: string): string {
  if (kind === "http") return "HTTP 请求线程";
  if (kind === "agent") return "Agent 恢复";
  return "未归类路径";
}

function renderReviewBranch(
  flow: ReviewFlow,
  branch: ReviewFlowBranch,
  changedPaths: string[],
  selectedPath: string | null,
): HTMLElement {
  const card = el("section", `review-flow-branch branch-${branch.kind}`);
  const head = el("div", "review-flow-branch-head");
  const heading = el("div", "review-flow-branch-heading");
  heading.append(
    el("div", "review-flow-branch-kicker", branch.kind === "http" ? "请求线程" : branch.kind === "agent" ? "异步恢复" : "未分类"),
    el("b", "review-flow-branch-title", branch.title),
  );
  head.append(heading, badge(`${branch.steps.length} 个节点`, branch.kind === "http" ? "blue" : "amber"));
  card.append(head);
  if (branch.summary) card.append(el("div", "review-flow-branch-summary", branch.summary));
  const steps = el("div", "review-flow-branch-steps");
  branch.steps.forEach((step, index) => {
    steps.append(renderReviewBranchStep(flow, step, index, changedPaths, selectedPath));
  });
  card.append(steps);
  return card;
}

function renderReviewHandoff(
  flow: ReviewFlow,
  handoff: ReviewFlowHandoff,
): HTMLElement {
  const wrap = el("div", `review-flow-handoff certainty-${handoff.certainty}`);
  const line = el("div", "review-flow-handoff-line");
  line.append(el("span", "review-flow-handoff-dot"), el("span", "review-flow-handoff-arrow", "⇣"));
  const body = el("div", "review-flow-handoff-body");
  const head = el("div", "review-flow-handoff-head");
  head.append(
    el("b", "", handoff.title || "异步交接"),
    badge(handoff.certainty === "inferred" ? "待确认" : reviewCertaintyLabel(handoff.certainty), reviewCertaintyTone(handoff.certainty)),
    badge("跨线程 / 异步", "amber"),
  );
  if (handoff.status && handoff.status !== "unchanged") {
    head.append(badge(`关系${reviewGraphStatusLabel(handoff.status)}`, reviewGraphStatusTone(handoff.status)));
  }
  if (handoff.code_changed || handoff.certainty_changed) head.append(badge("代码/置信度", "blue"));
  if (handoff.evidence_changed) head.append(badge("位置更新", "blue"));
  body.append(head, el("div", "review-flow-handoff-detail", handoff.detail));
  if (handoff.evidence) {
    const evidence = el("code", "review-flow-handoff-evidence", reviewEvidenceBrief(handoff.evidence));
    evidence.title = handoff.evidence;
    body.append(evidence);
  }
  wrap.append(line, body);
  const fromNode = flow.graph?.nodes.find((node) => node.id === handoff.from_node);
  if (fromNode) {
    const activate = () => selectReviewGraphNode(flow.entry_id, fromNode);
    body.onclick = activate;
    body.setAttribute("role", "button");
    body.tabIndex = 0;
    body.onkeydown = (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate();
      }
    };
  }
  return wrap;
}

function renderReviewBranches(
  flow: ReviewFlow,
  changedPaths: string[],
  selectedPath: string | null,
): HTMLElement {
  const block = el("div", "review-flow-branches");
  const branches = flow.branches || [];
  const handoffs = flow.handoffs || [];
  const hasAgent = branches.some((branch) => branch.kind === "agent");
  let insertedMissingHandoff = false;
  for (const branch of branches) {
    block.append(renderReviewBranch(flow, branch, changedPaths, selectedPath));
    if (branch.kind !== "http") continue;
    const outgoing = handoffs.filter((handoff) => handoff.from_branch === branch.id);
    outgoing.forEach((handoff) => block.append(renderReviewHandoff(flow, handoff)));
    if (!outgoing.length && hasAgent && !insertedMissingHandoff) {
      insertedMissingHandoff = true;
      const missing = el("div", "review-flow-handoff missing");
      missing.append(
        el("b", "", "未找到可靠的异步交接证据"),
        el("span", "", "Agent 路径存在，但当前静态分析没有证明完成信号与 Future.get 属于同一等待对象；不画成已确认调用。"),
      );
      block.append(missing);
    }
  }
  return block;
}

function renderReviewFlowCompare(flow: ReviewFlow | undefined, changedPaths: string[], selectedPath: string | null = null): HTMLElement {
  if (flow?.chart?.nodes?.length) {
    const block = el("div", "review-entry-block review-flow-chart-delta");
    block.append(el("div", "review-entry-block-title", "业务流程图变化 · 结构 / 代码 / 证据分开统计"));
    if (flow.before_status === "new_entry" || !flow.before_chart?.nodes?.length) {
      block.append(el("div", "review-flow-before-banner new-entry", flow.before_status === "removed_entry"
        ? "这个入口在本次提交中被移除；上方保留移除前的业务流程图。"
        : "父提交没有这个入口的业务流程图；上方展示本次提交的实际执行路径，不把整张图算作结构变化。"));
    } else {
      block.append(renderFlowGraphDelta(flow, true, true) || el("div", "review-flow-delta-empty", "没有检测到流程结构变化。"));
    }
    return block;
  }
  const isCommit = state.reviewSource === "commit" || Boolean(state.review?.commit);
  const isHistory = state.reviewSource === "turn";
  const block = el("div", "review-entry-block");
  block.append(el("div", "review-entry-block-title", isCommit
    ? "完整主流程对比 · 变更前 / 本次提交"
    : isHistory
      ? "完整主流程对比 · 本轮前 / 这一轮"
      : "完整主流程对比 · 任务前 / 现在"));
  if (!flow || (!flow.steps.length && !flow.before_steps.length)) {
    block.append(el("div", "review-empty", "这个入口暂时没有可展示的主流程步骤。"));
    return block;
  }
  const appendBeforeStatus = () => {
    if (flow.before_status === "new_entry") {
      block.append(el("div", "review-flow-before-banner new-entry", "新增入口，父提交无此流程。这里只展示本次提交的实际路径，不伪造变更前执行步骤。"));
    } else if (flow.before_status === "missing_snapshot") {
      block.append(el("div", "review-flow-before-banner missing", "父提交没有可用的流程快照；无法比较节点/连线增删改，只能查看本次提交路径。"));
    } else if (flow.before_status === "removed_entry") {
      block.append(el("div", "review-flow-before-banner removed", "这个入口在本次提交中被移除；下方保留的是移除前路径。"));
    }
  };
  if (flow.branches?.length) {
    block.replaceChildren();
    const isCommit = state.reviewSource === "commit" || Boolean(state.review?.commit);
    block.append(el("div", "review-entry-block-title", isCommit ? "业务执行路径 · 本次提交" : "业务执行路径 · 当前流程"));
    const hasAgentBranch = flow.branches.some((branch) => branch.kind === "agent");
    const hasAsyncNode = flow.graph.nodes.some((node) => ["async_wait", "async_complete", "async_tool", "agent"].includes(node.kind));
    const branchNote = hasAgentBranch
      ? "HTTP 请求线程与 Agent 恢复是两条独立路径；异步交接单独标出，不按串行箭头排列。上方画布可切换“只看变化/查看完整流程”，下方分支始终保留完整生命周期。"
      : hasAsyncNode
        ? "该入口存在异步节点，但当前没有识别到独立的 Agent 恢复分支；异步交接只在证据足够时标出，不按串行箭头补造路径。"
        : "该入口在当前快照中只有 HTTP 请求线程；没有识别到独立的 Agent 恢复路径，不补造异步分支。";
    block.append(el("div", "review-flow-branch-note", branchNote));
    appendBeforeStatus();
    block.append(renderReviewBranches(flow, changedPaths, selectedPath));
    if (flow.before_steps.length || flow.before_graph?.nodes?.length) {
      block.append(renderFlowGraphDelta(flow, true));
      const removed = (flow.before_steps || []).filter((step) =>
        !(flow.steps || []).some((current) => current.node_id && current.node_id === step.node_id),
      );
      if (removed.length) {
        block.append(el("div", "review-flow-removed", `父提交存在、本次提交已移除：${removed.map((step) => step.title).join("、")}`));
      }
    }
    return block;
  }
  appendBeforeStatus();
  if (!flow.branches?.length && flow.graph.nodes.some((node) =>
    ["async_wait", "async_complete", "async_tool", "agent"].includes(node.kind))) {
    block.append(el("div", "review-flow-branch-note", "检测到异步节点，但没有完整的“完成信号 → Future.get”关系证据；这里保留单条流程并标为异步关系未确认，不补造 Agent 分支，也不把 Agent 恢复放到 HTTP 响应之前。"));
  }
  const before = flow.before_steps || [];
  const beforeKeys = reviewStepKeys(before);
  const afterKeys = reviewStepKeys(flow.steps);
  const beforeByKey = new Map(before.map((step, index) => [beforeKeys[index], step]));
  const currentByKey = new Map(flow.steps.map((step, index) => [afterKeys[index], step]));
  const added = flow.steps.filter((_step, index) => !beforeByKey.has(afterKeys[index]));
  const removed = before.filter((_step, index) => !currentByKey.has(beforeKeys[index]));
  const changed = flow.steps.filter((step, index) => {
    const previous = beforeByKey.get(afterKeys[index]);
    return previous ? reviewStepStructurallyChanged(previous, step) : false;
  });
  const codeChanged = flow.steps.filter((step, index) => {
    const previous = beforeByKey.get(afterKeys[index]);
    return previous && !reviewStepStructurallyChanged(previous, step)
      ? reviewStepCodeChanged(previous, step)
      : false;
  });
  const evidenceChanged = flow.steps.filter((step, index) => {
    const previous = beforeByKey.get(afterKeys[index]);
    return previous && !reviewStepStructurallyChanged(previous, step)
      ? reviewStepEvidenceChanged(previous, step)
      : false;
  });
  const hit = flow.steps.filter((step, index) =>
    !beforeByKey.has(afterKeys[index]) && changedPaths.some((path) => step.evidence.includes(path)),
  );
  const marks = new Map<string, ReviewFlowMark>();
  const selectedKey = (step: ReviewFlowStep) =>
    Boolean(selectedPath && reviewEvidenceMatchesFile(step.evidence, selectedPath));
  flow.steps.forEach((step, index) => {
    const key = afterKeys[index];
    const previous = beforeByKey.get(key);
    if (selectedKey(step)) marks.set(key, "selected");
    else if (!previous) marks.set(key, "added");
    else if (reviewStepStructurallyChanged(previous, step)) marks.set(key, "changed");
    else if (reviewStepCodeChanged(previous, step)) marks.set(key, "code");
    else if (reviewStepEvidenceChanged(previous, step)) marks.set(key, "evidence");
    else if (changedPaths.some((path) => reviewEvidenceMatchesFile(step.evidence, path))) marks.set(key, "hit");
    else marks.set(key, "same");
  });
  const beforeMarks = new Map<string, ReviewFlowMark>();
  before.forEach((step, index) => {
    const key = beforeKeys[index];
    if (marks.get(key) === "selected") beforeMarks.set(key, "selected");
    else if (!currentByKey.has(key)) beforeMarks.set(key, "removed");
    else if (marks.get(key) === "changed") beforeMarks.set(key, "changed");
    else if (marks.get(key) === "code") beforeMarks.set(key, "code");
    else if (marks.get(key) === "evidence") beforeMarks.set(key, "evidence");
    else if (marks.get(key) === "hit") beforeMarks.set(key, "hit");
    else beforeMarks.set(key, "same");
  });

  if (before.length) {
    const summary = el("div", "review-flow-diff-summary");
    summary.append(
      badge(`结构新增 ${added.length}`, added.length ? "green" : ""),
      badge(`结构删除 ${removed.length}`, removed.length ? "red" : ""),
      badge(`结构修改 ${changed.length}`, changed.length ? "amber" : ""),
      badge(`代码变化 ${codeChanged.length}`, codeChanged.length ? "blue" : ""),
      badge(`位置更新 ${evidenceChanged.length}`, evidenceChanged.length ? "blue" : ""),
      el("span", "review-flow-hit-note", hit.length
        ? `另有 ${hit.length} 个新增步骤命中${isCommit ? "本次提交" : "本轮"}改动文件；代码/位置变化不计入结构统计。`
        : isCommit ? "按节点身份/阶段比对父提交和本次提交；标题、源码和行号变化单独标记，不计入结构变化。" : "按节点身份/阶段比对；标题、源码和行号变化单独标记，不计入结构变化。"),
    );
    block.append(summary);
    block.append(renderFlowGraphDelta(flow));
    const compare = el("div", "review-flow-compare");
    compare.append(
      reviewFlowColumn(isCommit ? `变更前 · ${before.length} 步` : isHistory ? `本轮前 · ${before.length} 步` : `任务前 · ${before.length} 步`, before, beforeMarks, beforeKeys),
      reviewFlowColumn(isCommit ? `本次提交 · ${flow.steps.length} 步` : isHistory ? `这一轮 · ${flow.steps.length} 步` : `现在 · ${flow.steps.length} 步`, flow.steps, marks, afterKeys),
    );
    block.append(compare);
  } else {
    block.append(el("div", "review-flow-hit-note", selectedPath
      ? `已按当前文件高亮关联节点；没有变更前流程快照（${isCommit ? "父提交为空，或旧版本未构建出该入口" : "旧会话，或这一轮没有先收到 turn_start"}）。`
      : isCommit ? "没有变更前流程快照（父提交为空，或旧版本未构建出该入口）；展示本次提交的完整流程并标出命中文件。" : "没有任务前流程快照（旧会话，或这一轮没有先收到 turn_start）；现在展示当前完整流程并标出命中文件。"));
    block.append(reviewFlowColumn(`当前流程 · ${flow.steps.length} 步`, flow.steps, marks, afterKeys));
  }

  if (removed.length) {
    block.append(el("div", "review-flow-removed", `${isCommit ? "变更前存在、本次提交已移除" : "任务前存在、现在已移除"}：${removed.map((step) => step.title).join("、")}`));
  }
  const steps = el("div", "review-flow-steps");
  flow.steps.forEach((step, index) => {
    const key = afterKeys[index];
    const mark = marks.get(key) || "same";
    const row = el("div", `review-flow-step ${mark}`);
    const top = el("div", "review-flow-step-top");
    top.append(el("span", "review-flow-step-no", String(index + 1).padStart(2, "0")), el("span", "review-flow-step-title", step.title));
    if (mark === "added") top.append(badge("新增步骤", "green"));
    else if (mark === "changed") top.append(badge("步骤变化", "amber"));
    else if (mark === "hit") top.append(badge("命中文件", "amber"));
    else if (mark === "selected") top.append(badge("当前文件", "green"));
    if (step.risk) top.append(badge("未解析", "amber"));
    row.append(top);
    if (step.detail) row.append(el("div", "review-flow-step-detail", step.detail));
    const signals = reviewSignalBadges(step.signals);
    if (signals) row.append(signals);
    const code = reviewCodeBlock(step.code, "review-step-code");
    if (code) row.append(code);
    if (step.evidence) row.title = step.evidence;
    steps.append(row);
  });
  block.append(steps);
  return block;
}

function reviewTestResult(test: DshTurnTest): { label: string; tone: string; detail: string } {
  const detail = test.result_detail || "没有观察到测试执行结果。";
  switch (test.result) {
    case "command_passed":
      return { label: "命令通过", tone: "green", detail };
    case "command_failed":
      return { label: "命令失败", tone: "red", detail };
    case "command_unknown":
      return { label: "结果未知", tone: "amber", detail };
    default:
      return { label: "未运行", tone: "amber", detail };
  }
}

function renderReviewTest(test: DshTurnTest): HTMLElement {
  const card = el("div", "review-test");
  const head = el("div", "review-test-head");
  const name = el("button", "review-test-name");
  name.type = "button";
  name.textContent = `${test.class || test.file.split("/").pop() || "测试"}${test.method ? `.${test.method}` : ""}`;
  name.title = "在源码中打开测试方法";
  name.onclick = () => openSource(test.file, test.line);
  const result = reviewTestResult(test);
  head.append(name, badge(result.label, result.tone));
  card.append(head);

  const caseName = test.case || test.method;
  if (caseName) {
    const caseRow = el("div", "review-test-case");
    caseRow.append(el("span", "review-test-label", "测试用例"), el("span", "", caseName));
    card.append(caseRow);
  }

  const assertions = test.assertions || [];
  const assertionBox = el("div", "review-test-assertions");
  assertionBox.append(el("span", "review-test-label", `断言 · ${assertions.length}`));
  if (assertions.length) {
    const list = el("div", "review-test-assertion-list");
    for (const assertion of assertions.slice(0, 6)) {
      const row = el("div", "review-test-assertion");
      row.append(el("span", "review-test-line", `${test.file}:${assertion.line}`), el("code", "", assertion.expression));
      list.append(row);
    }
    assertionBox.append(list);
    if (assertions.length > 6) assertionBox.append(el("span", "review-test-more", `另有 ${assertions.length - 6} 条断言`));
  } else {
    assertionBox.append(el("span", "review-test-empty", "未解析到常见断言；这不代表测试没有断言。"));
  }
  card.append(assertionBox);

  const resultRow = el("div", "review-test-result");
  resultRow.append(el("span", "review-test-label", "测试结果"), el("span", "", result.detail));
  if (test.command) resultRow.append(el("code", "review-test-command", test.command));
  card.append(resultRow);
  card.append(el("div", "review-test-path", `${test.file}:${test.line} · ${test.reason || "静态关联"}${test.command ? " · 命令级结果，非用例级" : ""}`));
  return card;
}

type ReviewTraceRelation = "direct" | "indirect" | "inferred" | "module";

interface ReviewEntryTrace {
  relation: ReviewTraceRelation;
  confidence: string;
  evidence: string;
  changedFile: string;
  changedSymbols: string[];
  hops: ReviewFlowStep[];
}

function reviewGraphTraceHops(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): ReviewFlowStep[] {
  const graph = flow?.graph;
  if (!graph?.nodes.length || !entry.impact_evidence) return [];
  const target = graph.nodes.find((node) => node.evidence && entry.impact_evidence!.includes(node.evidence))
    || graph.nodes.find((node) => node.file && entry.impact_evidence!.includes(node.file) && node.kind !== "entry");
  if (!target) return [];
  const entryNode = graph.nodes.find((node) => node.kind === "entry") || graph.nodes[0];
  const outgoing = new Map<string, string[]>();
  for (const edge of graph.edges) outgoing.set(edge.from, [...(outgoing.get(edge.from) || []), edge.to]);
  const parent = new Map<string, string>();
  const seen = new Set<string>([entryNode.id]);
  const queue = [entryNode.id];
  while (queue.length && !seen.has(target.id)) {
    const id = queue.shift()!;
    for (const next of outgoing.get(id) || []) {
      if (seen.has(next)) continue;
      seen.add(next);
      parent.set(next, id);
      queue.push(next);
    }
  }
  if (!seen.has(target.id)) return [];
  const ordered: string[] = [];
  let cursor = target.id;
  while (cursor !== entryNode.id) {
    ordered.push(cursor);
    const previous = parent.get(cursor);
    if (!previous || ordered.length > 12) break;
    cursor = previous;
  }
  ordered.push(entryNode.id);
  return ordered.slice(0, 8).map((id) => {
    const node = graph.nodes.find((candidate) => candidate.id === id)!;
    return {
      phase: "graph",
      kind: node.kind,
      title: node.title,
      detail: node.detail || node.evidence,
      evidence: node.evidence,
      risk: node.status !== "unchanged",
    };
  });
}

function reviewEntryTrace(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): ReviewEntryTrace {
  const files = state.review?.files || [];
  const directFile = files.find((file) => file.path === entry.file);
  const evidenceFile = files.find((file) => entry.impact_evidence?.includes(file.path));
  let matching: ReviewFile | undefined;
  let changedIndex = -1;
  if (flow) {
    flow.steps.forEach((step, index) => {
      const file = files.find((candidate) => reviewEvidenceMatchesFile(step.evidence, candidate.path));
      if (file) {
        matching = file;
        if (changedIndex < 0 || !directFile) changedIndex = index;
      }
    });
  }
  const relation: ReviewTraceRelation = (entry.relation || (directFile ? "direct" : matching ? "indirect" : "inferred")) as ReviewTraceRelation;
  const primary = evidenceFile || directFile || matching || files[0];
  const directSymbol = relation === "direct" && entry.method
    ? `${entry.controller}#${entry.method}`
    : "";
  const symbols = (primary?.change_symbols || []).filter((symbol) => !directSymbol || symbol.name === directSymbol);
  return {
    relation,
    confidence: entry.impact_confidence || "",
    evidence: entry.impact_evidence || "",
    // 推断/同模块关系没有可证实的变更文件，不能拿本轮第一个文件冒充关联证据。
    changedFile: relation === "inferred" || relation === "module" ? (evidenceFile?.path || "") : primary?.path || entry.file || "",
    changedSymbols: relation === "inferred" || relation === "module"
      ? []
      : symbols.map((symbol) => symbol.name).filter(Boolean).slice(0, 3),
    hops: (() => {
      const graphHops = reviewGraphTraceHops(entry, flow);
      if (graphHops.length) return graphHops;
      return flow && changedIndex >= 0 ? flow.steps.slice(0, changedIndex + 1).reverse() : [];
    })(),
  };
}

function reviewTraceLabel(relation: ReviewTraceRelation): string {
  return relation === "direct" ? "直接" : relation === "indirect" ? "间接" : relation === "module" ? "同模块" : "推断";
}

function reviewTraceTone(relation: ReviewTraceRelation): string {
  return relation === "direct" ? "green" : relation === "indirect" ? "amber" : "blue";
}

function reviewTraceCompact(trace: ReviewEntryTrace, entry: DshTurnEntrypoint): string {
  const file = trace.changedFile.split("/").pop() || trace.changedFile;
  const nodes = trace.hops.slice(0, -1).map((hop) => hop.title).slice(0, 2);
  const start = file || (trace.relation === "inferred" ? "未定位直接变更文件" : "变更文件");
  return `${start}${nodes.length ? ` → ${nodes.join(" → ")}` : ""} → ${entry.http_method} ${entry.route}`;
}

function renderReviewEntryTrace(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): HTMLElement {
  const trace = reviewEntryTrace(entry, flow);
  const block = el("div", "review-entry-block review-trace");
  block.append(el("div", "review-entry-block-title", "影响追踪 · 变更 → 调用路径 → 入口"));
  const head = el("div", "review-trace-head");
  head.append(
    el("span", `review-trace-badge ${trace.relation}`, reviewTraceLabel(trace.relation)),
    el("span", "", trace.evidence
      ? `分析依据：${trace.evidence}`
      : trace.relation === "direct"
        ? "入口文件本身就是变更文件"
        : trace.relation === "indirect"
          ? "变更符号出现在该入口的主流程节点或连线中"
          : "没有直接调用证据，只能按同模块/入口索引推断"),
  );
  block.append(head);
  const start = el("div", "review-trace-node review-trace-changed");
  start.append(
    el("span", "review-trace-node-label", "变更文件 / 方法"),
    el("code", "", trace.changedFile || "未定位到直接关联的变更文件"),
    el("span", "", trace.changedFile
      ? (trace.changedSymbols.length ? trace.changedSymbols.join("、") : "文件整体变更")
      : "没有可证实的变更文件；这是同模块/入口索引关系"),
  );
  block.append(start);
  if (trace.relation !== "direct") {
    for (const hop of trace.hops.slice(1, -1)) {
      block.append(el("div", "review-trace-arrow", "↓"));
      const node = el("div", "review-trace-node");
      node.append(el("span", "review-trace-node-label", "调用路径"), el("b", "", hop.title));
      if (hop.detail) node.append(el("span", "", hop.detail));
      if (hop.evidence) node.append(el("code", "", hop.evidence));
      block.append(node);
    }
    if (!trace.hops.length) {
      block.append(el("div", "review-trace-arrow", "↓"));
      block.append(el("div", "review-trace-missing", "没有可用的调用步骤证据；这是推断关系，不是已证实的调用链。"));
    }
  }
  block.append(el("div", "review-trace-arrow", "↓"));
  const end = el("div", "review-trace-node review-trace-entry");
  end.append(
    el("span", "review-trace-node-label", "入口"),
    el("b", "", `${entry.http_method} ${entry.route}`),
    el("span", "", entry.controller),
  );
  block.append(end);
  return block;
}

function renderReviewEntryDetail(entry: DshTurnEntrypoint, flow: ReviewFlow | undefined): HTMLElement {
  const report = state.review;
  const panel = el("section", "review-entry-detail");
  const title = el("div", "review-entry-detail-head");
  const isCommit = state.reviewSource === "commit" || Boolean(state.review?.commit);
  const isHistory = state.reviewSource === "turn";
  title.append(
    el("b", "", isCommit ? "本次提交影响" : isHistory ? "这一轮变更影响" : "本轮变更影响"),
    el("span", "", "主流程、接口关联和文件 Diff 在右侧工作区"),
  );
  panel.append(title);
  panel.append(renderReviewRouteGraph(entry, flow));

  const relatedPaths = reviewEntryRelatedPaths(entry, flow);
  const files = (report?.files || []).filter((file) => relatedPaths.includes(file.path));
  panel.append(renderReviewFlowCompare(flow, files.map((file) => file.path), state.reviewActivePath));
  panel.append(renderReviewEntryTrace(entry, flow));
  const code = el("div", "review-entry-block");
  code.append(el("div", "review-entry-block-title", `关联文件 · ${files.length} 个`));
  const symbols = files.flatMap((file) => file.symbols);
  if (symbols.length) {
    const row = el("div", "review-entry-symbols");
    for (const symbol of symbols.slice(0, 10)) {
      const mark = symbol.change === "added" ? "+" : symbol.change === "removed" ? "-" : "~";
      row.append(el("span", `dsh-symbol dsh-symbol-${symbol.change}`, `${mark}${reviewSymbolName(symbol.name)}`));
    }
    code.append(row);
  }
  if (files.length) {
    const tabs = el("div", "review-entry-files");
    for (const file of files) {
      const tab = el("button", `review-entry-file${state.reviewActivePath === file.path ? " active" : ""}`);
      tab.type = "button";
      tab.append(
        el("span", "", file.path),
        el("b", "diff-add", `+${file.added}`),
        el("b", "diff-del", `-${file.deleted}`),
      );
      tab.onclick = () => openReviewFile(file.path);
      tabs.append(tab);
    }
    code.append(tabs);
    code.append(el("div", "review-entry-hint", "点击文件在右侧工作区查看完整 diff；流程图中同色节点表示当前文件关联位置。"));
  } else {
    code.append(el("div", "review-empty", "这个入口暂时没有可关联的变更文件。"));
  }
  panel.append(code);

  const actions = el("div", "review-entry-actions");
  const full = el("button", "btn btn-compact", "在完整功能链路中打开");
  full.type = "button";
  full.onclick = () => {
    if (!report) return;
    if (state.entries.some((item) => item.id === entry.id)) {
      void selectEntry(entry.id);
      showView("chains");
    } else {
      toast("完整链路尚未加载，请先在功能链路中刷新入口", true);
    }
  };
  actions.append(full);
  panel.append(actions);
  return panel;
}

async function focusReviewEntry(entryId: string) {
  showView("changes");
  if (state.reviewSource === "live") await loadReview();
  const entry = state.review?.entrypoints.find((candidate) => candidate.id === entryId);
  if (entry) {
    state.reviewOpenEntry = null;
    await openReviewEntry(entry);
  }
}

async function openDshTurnFile(turn: DshTurn, path: string) {
  if (!state.activeRepoId) return;
  if (
    state.reviewSource === "turn" &&
    state.reviewTurnSessionId === turn.session_id &&
    state.reviewTurnNumber === turn.turn &&
    state.review?.files.some((file) => file.path === path)
  ) {
    showView("changes");
    openReviewFile(path);
    return;
  }
  await openReviewTurn(turn, path);
}

async function focusReviewFile(path: string) {
  showView("changes");
  if (state.reviewSource === "live") await loadReview();
  if (!state.review?.files.some((file) => file.path === path)) {
    toast("该文件不在最近一次审阅会话中", true);
    return;
  }
  openReviewFile(path);
}

function reviewFileEndpoint(repoId: number, path: string): string {
  if (state.reviewSource === "commit" && state.reviewCommitSha) {
    const query = new URLSearchParams({ sha: state.reviewCommitSha, path });
    return `/api/repositories/${repoId}/reviews/commit/file?${query}`;
  }
  if (
    state.reviewSource === "turn" &&
    state.reviewTurnSessionId &&
    state.reviewTurnNumber !== null
  ) {
    const query = new URLSearchParams({
      session_id: state.reviewTurnSessionId,
      turn: String(state.reviewTurnNumber),
      path,
    });
    return `/api/repositories/${repoId}/reviews/turn/file?${query}`;
  }
  const query = new URLSearchParams({ path });
  return `/api/repositories/${repoId}/review/file?${query}`;
}

function openReviewFile(path: string, line = 0) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  state.reviewTargetLine = line || null;
  if (state.reviewOpenEntry && !relatedReviewEntryIds(path).includes(state.reviewOpenEntry)) {
    state.reviewOpenEntry = null;
  }
  const commit = state.reviewSource === "commit" && state.reviewCommitSha;
  const historical = state.reviewSource === "turn" && state.reviewTurnNumber !== null;
  const context = commit
    ? `Git Commit · ${state.reviewCommitSha!.slice(0, 8)}`
    : historical
      ? `历史轮次 · 第 ${state.reviewTurnNumber} 轮`
      : "实时变更";
  openDiffPane(path, context, null, () =>
    api<ReviewFileDetail>(reviewFileEndpoint(repoId, path)),
  );
  setTimeout(focusReviewDiffLine, 120);
}

/* ---------- DSH hooks feed ---------- */

let dshReloadTimer: number | null = null;

async function loadDshFeed() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const [feed, status] = await Promise.all([
      api<DshTurns>(`/api/repositories/${repoId}/dsh-turns?limit=12`),
      api<DshStatus>("/api/dsh/status"),
    ]);
    if (state.activeRepoId !== repoId) return;
    state.dshTurns = feed.turns || [];
    state.dshLastAt = feed.last_event_at;
    state.dshStatus = status;
    renderDshFeed();
    if (!state.review?.session) renderReview();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#dsh-events").replaceChildren(el("div", "error-box", `DSH 事件加载失败：${error.message}`));
  }
}

function redactSensitive(text: string): string {
  return (text || "")
    .replace(/(authorization\s*:\s*bearer\s+)[^\s]+/gi, "$1[已脱敏]")
    .replace(/((?:access[_-]?token|refresh[_-]?token|token|secret|password|passwd|api[_-]?key|cookie)\s*[=:]\s*)[^\s,;]+/gi, "$1[已脱敏]")
    .replace(/\bsk-[A-Za-z0-9_-]{8,}\b/g, "[已脱敏]")
    .replace(/\b(?:ghp|github_pat)_[A-Za-z0-9_]{10,}\b/g, "[已脱敏]")
    .replace(/\bAKIA[A-Z0-9]{12,}\b/g, "[已脱敏]");
}

function reviewTurnDerivedSummary(turn: DshTurn): string {
  const goals = turn.entrypoints
    .map((entry) => reviewEntryGoalLabel(entry))
    .filter((value) => value && !value.startsWith("未命名"));
  if (goals.length) {
    return `覆盖 ${[...new Set(goals)].slice(0, 2).join("、")}（由变更入口归纳，非用户原话）`;
  }
  const files = turn.files.map((file) => file.path.split("/").pop() || file.path).slice(0, 2);
  return files.length
    ? `修改 ${files.join("、")}${turn.files.length > files.length ? " 等文件" : ""}（由文件变更归纳，非用户原话）`
    : "本轮没有捕获到文件写入，无法归纳变更内容";
}

function renderDshFeed() {
  const box = $("#dsh-events");
  if (!box) return;
  const last = state.dshLastAt || state.dshTurns[0]?.ended_at || state.dshTurns[0]?.started_at || "";
  const status = $("#dsh-status");
  const age = last ? Date.now() - new Date(`${last.replace(" ", "T")}Z`).getTime() : Number.POSITIVE_INFINITY;
  const watch = state.dshTurns.some((turn) => turn.source === "watch");
  if (!last) {
    status.textContent = "等待 Hook";
    status.className = "badge";
  } else if (watch) {
    status.textContent = age < 5 * 60 * 1000 ? "文件监听中" : "最近有变更";
    status.className = age < 5 * 60 * 1000 ? "badge green" : "badge amber";
  } else if (age < 5 * 60 * 1000) {
    status.textContent = "DSH 已连接";
    status.className = "badge green";
  } else {
    status.textContent = "最近有事件";
    status.className = "badge amber";
  }
  box.replaceChildren();
  const turns = reviewExecutionTurns(state.review);
  const review = state.review;
  const feed = box.closest(".dsh-feed") as HTMLElement | null;
  if (feed) feed.hidden = !turns.length;
  if (!turns.length) return;
  document.querySelector("#review-agent-summary")?.remove();
  if (review) {
    const note = review.commit
      ? "未关联 Agent 会话：Git 提交没有可验证的 DSH 会话关联；不展示未关联轮次、工具调用或虚构执行过程。"
      : review.session?.agent === "文件监听"
        ? "当前是文件监听视图，没有 DSH 工具事件可归因；下面是可核对的文件变化，不会伪装成 Agent 轮次。"
        : review.session
          ? `展示当前审阅会话 ${shortSessionId(review.session.session_id)} 的可关联轮次（当前第 ${review.session.turn} 轮）；只展开最新一轮，原始工具调用仍折叠。`
          : "当前审阅没有可关联的 DSH 会话；以下不展示未归因轮次。";
    box.append(el("div", "dsh-feed-context", note));
  }
  for (const [index, turn] of turns.entries()) box.append(renderDshTurn(turn, index));
}

function openTurnDetailInfo(turn: DshTurn) {
  const watch = turn.source === "watch";
  openInfoPane({
    title: watch ? "最近文件变更" : `第 ${turn.turn || "—"} 轮`,
    lines: [
      { label: "来源", value: watch ? "文件监听" : "DSH 会话" },
      { label: "状态", value: turn.status === "active" ? "进行中" : "已完成" },
      { label: "工具调用", value: String(turn.summary.operations) },
      { label: "变更文件", value: `${turn.summary.files} 个 · +${fmt(turn.summary.added)} / -${fmt(turn.summary.deleted)}` },
      { label: "思考", value: String(turn.summary.thoughts || (turn.thoughts || []).length) },
      { label: "可能入口", value: String(turn.summary.entrypoints) },
      { label: "相关测试", value: `${turn.summary.tests} 个（静态匹配）` },
      { label: "验证命令", value: turn.summary.verified ? "检测到测试/构建命令" : "未检测到" },
      { label: "开始", value: turn.started_at ? fmtTime(turn.started_at) : "" },
      { label: "结束", value: turn.ended_at ? fmtTime(turn.ended_at) : "" },
    ],
    note: "轮次详情来自 DSH 事件；文件 diff 请在左侧变更文件中点击，工具明细可在下方列表中逐条查看。",
  }, watch ? "文件监听轮次" : `第 ${turn.turn} 轮 · 轮次`);
}

function openTurnDetail(turn: DshTurn) {
  if (turn.source === "watch" || !turn.turn) {
    openTurnDetailInfo(turn);
    return;
  }
  void openReviewTurn(turn);
}

function openToolDetail(turn: DshTurn, op: DshTurnOperation) {
  const labels: Record<string, string> = {
    tool_start: "开始",
    tool_end: "结束",
    turn_start: "轮次开始",
    turn_end: "轮次结束",
    workspace_change: "文件变更",
    reasoning: "思考",
  };
  const kind = labels[op.kind] || op.kind || "工具";
  const filePath = op.path && turn.files.some((file) => file.path === op.path) ? op.path : undefined;
  openInfoPane({
    title: `${kind}${op.tool ? ` · ${redactSensitive(op.tool)}` : ""}`,
    lines: [
      { label: "轮次", value: turn.turn ? `第 ${turn.turn} 轮` : "未编号" },
      { label: "类型", value: op.kind || "" },
      { label: "工具", value: redactSensitive(op.tool || "") },
      { label: "结果", value: op.ok === true ? "成功" : op.ok === false ? "失败" : "未记录" },
      { label: "文件", value: op.path || "" },
      { label: "摘要", value: redactSensitive(op.summary || "") },
      { label: "时间", value: op.created_at ? fmtTime(op.created_at) : "" },
    ],
    note: "这是 DSH 工具事件明细。若要看这个文件这一轮的真实改动，请点击文件中对应的 diff。",
    source: op.path ? { path: op.path, line: 1 } : undefined,
    filePath,
  }, `第 ${turn.turn || "—"} 轮 · 工具明细`);
}

function renderDshTurn(turn: DshTurn, index = 0): HTMLElement {
  const details = el("details", "dsh-turn");
  // 时间线默认展开当前轮；更早轮次保留摘要，避免整页命令铺满。
  const current = Boolean(state.review?.session
    && state.review.session.session_id === turn.session_id
    && state.review.session.turn === turn.turn);
  details.open = index === 0 || current;
  const head = el("summary", "dsh-turn-head");
  const heading = el("div", "dsh-turn-heading");
  const watch = turn.source === "watch";
  heading.append(el("span", "dsh-turn-caret", "▸"));
  heading.append(el("b", "dsh-turn-no", watch ? "最近文件变更" : turn.turn ? `第 ${turn.turn} 轮` : "未编号轮次"));
  if (watch) heading.append(el("span", "dsh-turn-watch", "文件监听"));
  else heading.append(el("span", turn.status === "active" ? "dsh-turn-live" : "dsh-turn-done", turn.status === "active" ? "进行中" : "已完成"));
  if (current) heading.append(badge("当前审阅", "green"));
  const meta = el("div", "dsh-turn-meta");
  const chips = el("div", "dsh-turn-chips");
  const addChip = (text: string, className = "") => {
    chips.append(el("span", `dsh-chip ${className}`.trim(), text));
  };
  addChip(`${turn.summary.operations} ${watch ? "变更" : "工具"}`, "strong");
  addChip(`${turn.summary.files} 文件`);
  if (turn.summary.added || turn.summary.deleted) {
    if (turn.summary.added) addChip(`+${fmt(turn.summary.added)}`, "added");
    if (turn.summary.deleted) addChip(`-${fmt(turn.summary.deleted)}`, "deleted");
  }
  if (turn.summary.thoughts || (turn.thoughts || []).length) {
    addChip(`${turn.summary.thoughts || (turn.thoughts || []).length} 思考`, "thought");
  }
  if (turn.summary.entrypoints) addChip(`${turn.summary.entrypoints} 入口`);
  if (turn.summary.tests) addChip(`${turn.summary.tests} 测试`);
  addChip(turn.summary.verified ? "有验证命令" : "无验证命令", turn.summary.verified ? "verified" : "unverified");
  if (!watch) addChip("原始任务未上报", "source-missing");
  meta.append(chips, el("time", "dsh-turn-time", fmtTime(turn.ended_at || turn.started_at)));
  head.append(heading, meta);
  details.append(head);

  const body = el("div", "dsh-turn-body");
  const task = el("div", "dsh-turn-goal");
  task.append(el("b", "", "原始任务"), el("span", "", "原始任务未上报"));
  body.append(task);
  const derived = el("div", "dsh-turn-derived");
  derived.append(el("b", "", "变更摘要（系统归纳）"), el("span", "", reviewTurnDerivedSummary(turn)));
  body.append(derived);
  const completed = el("div", "dsh-turn-completed");
  completed.append(
    el("b", "", "本轮完成"),
    el("span", "", `修改 ${turn.summary.files} 个文件（+${fmt(turn.summary.added)} / -${fmt(turn.summary.deleted)}），涉及 ${turn.summary.entrypoints} 个入口；${turn.summary.verified ? "观察到构建/测试命令" : "未观察到构建/测试命令"}`),
  );
  body.append(completed);
  const turnActions = el("div", "dsh-turn-actions");
  const turnDetail = el("button", "btn btn-compact", watch ? "查看最近变更" : "查看这一轮完整审阅");
  turnDetail.type = "button";
  turnDetail.onclick = () => openTurnDetail(turn);
  turnActions.append(turnDetail);
  if (!watch) {
    const scope = el("button", "btn btn-compact", "查看影响范围");
    scope.type = "button";
    scope.onclick = () => {
      void openReviewTurn(turn).then(() => {
        document.querySelector("#review-impact-scope")?.scrollIntoView({ block: "start", behavior: "smooth" });
      });
    };
    turnActions.append(scope);
  }
  if (turn.files.length) {
    const first = el("button", "btn btn-compact", "打开首个 Diff");
    first.type = "button";
    first.onclick = () => void openDshTurnFile(turn, turn.files[0].path);
    turnActions.append(first);
  }
  body.append(turnActions);
  const thoughts = renderDshThoughts(turn);
  if (thoughts) body.append(thoughts);

  const files = el("div", "dsh-turn-block");
  files.append(el("div", "dsh-block-label", `变更文件 · ${turn.files.length}`));
  if (turn.files.length) {
    const list = el("div", "dsh-file-list");
    for (const file of turn.files.slice(0, 20)) list.append(renderDshFile(file, turn));
    files.append(list);
    if (turn.files.length > 20) files.append(el("div", "dsh-block-empty", `仅展示最近 20 个文件，另有 ${turn.files.length - 20} 个。`));
  } else {
    files.append(el("div", "dsh-block-empty", "本轮没有捕获到文件写入。"));
  }
  body.append(files);

  const impact = el("div", "dsh-turn-columns");
  const entries = el("div", "dsh-turn-block");
  entries.append(el("div", "dsh-block-label", "可能影响入口"));
  if (turn.entrypoints.length) {
    for (const entry of turn.entrypoints) {
      const button = el("button", "dsh-entry");
      button.type = "button";
      const route = el("span", "dsh-entry-route", `${entry.http_method} ${entry.route}`);
      const feature = el("span", "dsh-entry-feature", reviewEntryGoalLabel(entry));
      const reason = el("span", "dsh-entry-reason", entry.reason);
      button.append(route, feature, reason);
      button.onclick = () => {
        void openReviewTurn(turn).then(() => focusReviewEntry(entry.id));
      };
      entries.append(button);
    }
  } else {
    entries.append(el("div", "dsh-block-empty", "未匹配到 HTTP 入口；可能是内部模块或非 Spring 代码。"));
  }
  impact.append(entries);

  const tests = el("div", "dsh-turn-block");
  tests.append(el("div", "dsh-block-label", "相关测试"));
  if (turn.tests.length) {
    for (const test of turn.tests.slice(0, 8)) {
      const button = el("button", "dsh-test");
      button.type = "button";
      button.append(
        el("span", "dsh-test-name", `${test.class}.${test.method}`),
        el("span", "dsh-test-path", `${test.file}:${test.line}`),
      );
      button.onclick = () => openSource(test.file, test.line);
      const result = reviewTestResult(test);
      button.append(el("span", `dsh-test-result ${result.tone}`, result.label));
      tests.append(button);
    }
    if (turn.tests.length > 8) tests.append(el("div", "dsh-block-empty", `另有 ${turn.tests.length - 8} 个测试。`));
  } else {
    tests.append(el("div", "dsh-block-empty", "静态分析没有匹配到测试类；这不表示已有覆盖，也不表示无需测试。"));
  }
  impact.append(tests);
  body.append(impact);

  if (!watch) {
    const commands = el("div", "dsh-turn-block");
    commands.append(el("div", "dsh-block-label", "执行与验证"));
    if (turn.commands.length) {
      const commandRow = (command: DshTurnCommand): HTMLElement => {
        const row = el("div", "dsh-command");
        const mark = command.ok === false ? "✗" : command.ok === true ? "✓" : "·";
        row.append(
          el("span", command.ok === false ? "dsh-command-fail" : "dsh-command-ok", mark),
          el("code", "dsh-command-text", redactSensitive(command.command)),
          el("span", `dsh-command-status ${command.ok === false ? "failed" : command.ok === true ? "passed" : "unknown"}`, command.ok === false ? "失败" : command.ok === true ? "成功" : "未记录"),
          command.verification ? el("span", "dsh-command-tag", "构建/测试") : el("span", "dsh-command-tag muted", "命令"),
        );
        return row;
      };
      const ordered = [...turn.commands].sort((left, right) => {
        const score = (command: DshTurnCommand) => command.ok === false ? 0 : command.verification ? 1 : 2;
        return score(left) - score(right);
      });
      for (const command of ordered.slice(0, 4)) commands.append(commandRow(command));
      if (ordered.length > 4) {
        const more = el("details", "dsh-command-more");
        more.append(el("summary", "", `其余 ${ordered.length - 4} 条命令（展开）`));
        for (const command of ordered.slice(4)) more.append(commandRow(command));
        commands.append(more);
      }
    } else {
      commands.append(el("div", "dsh-block-empty", "本轮没有执行命令。"));
    }
    body.append(commands);
  }

  if (turn.notes.length) {
    const notes = el("div", "dsh-notes");
    for (const note of turn.notes) notes.append(el("span", "dsh-note", note));
    body.append(notes);
  }

  if (turn.operations.length) {
    const raw = el("details", "dsh-raw");
    raw.append(el("summary", "dsh-raw-head", `工具调用明细 · ${turn.operations.length}（展开查看）`));
    const list = el("div", "dsh-raw-list");
    for (const op of turn.operations.slice(0, 80)) {
      const row = el("div", "dsh-raw-row");
      row.tabIndex = 0;
      row.setAttribute("role", "button");
      row.title = "在右侧查看工具调用详情";
      row.onclick = () => openToolDetail(turn, op);
      row.onkeydown = (event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        event.preventDefault();
        openToolDetail(turn, op);
      };
      const labels: Record<string, string> = {
        tool_start: "开始",
        tool_end: "结束",
        turn_start: "轮次",
        turn_end: "轮次",
        workspace_change: "文件",
        reasoning: "思考",
      };
      const title = el("span", "dsh-raw-tool", `${labels[op.kind] || op.kind}${op.tool ? ` · ${redactSensitive(op.tool)}` : ""}`);
      const text = el("span", "dsh-raw-summary", redactSensitive(op.summary || op.path || "—"));
      const mark = op.ok === false ? "✗" : op.ok === true ? "✓" : "";
      row.append(title, text, el("span", op.ok === false ? "dsh-raw-fail" : "dsh-raw-ok", mark), el("span", "dsh-raw-time", fmtTime(op.created_at)));
      list.append(row);
    }
    raw.append(list);
    if (turn.operations.length > 80) raw.append(el("div", "dsh-block-empty", `仅展示前 80 条，另有 ${turn.operations.length - 80} 条。`));
    body.append(raw);
  }
  details.append(body);
  return details;
}

function needsTranslation(text: string): boolean {
  const cjk = (text.match(/[\u3400-\u9fff]/g) || []).length;
  if (!cjk) return true;
  return cjk / Math.max(1, text.length) < 0.12;
}

function translationSource(text: string): string {
  if (/[\u3040-\u30ff]/.test(text)) return "ja";
  if (/[\uac00-\ud7af]/.test(text)) return "ko";
  if (/[\u0400-\u04ff]/.test(text)) return "ru";
  if (/[\u0600-\u06ff]/.test(text)) return "ar";
  return "en";
}

function translationChunks(text: string, limit = 420): string[] {
  const chunks: string[] = [];
  let rest = text;
  while (rest && chunks.length < 6) {
    if (rest.length <= limit) {
      chunks.push(rest);
      break;
    }
    let cut = rest.lastIndexOf("\n", limit);
    if (cut < limit * 0.45) cut = rest.lastIndexOf(" ", limit);
    if (cut < limit * 0.45) cut = limit;
    chunks.push(rest.slice(0, cut));
    rest = rest.slice(cut).replace(/^\s+/, "");
  }
  return chunks;
}

async function translateThought(text: string): Promise<{ text: string; truncated: boolean }> {
  const limited = text.slice(0, 2_400);
  const chunks = translationChunks(limited);
  const output: string[] = [];
  for (let index = 0; index < chunks.length; index += 1) {
    if (index > 0) await new Promise((resolve) => window.setTimeout(resolve, 250));
    const query = new URLSearchParams({
      client: "gtx",
      sl: translationSource(limited),
      tl: "zh-CN",
      dt: "t",
      q: chunks[index],
    });
    const response = await fetch(`https://translate.googleapis.com/translate_a/single?${query}`, {
      signal: AbortSignal.timeout(20_000),
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const data: any = await response.json();
    const translated = Array.isArray(data?.[0])
      ? data[0].map((part: any) => (Array.isArray(part) ? String(part[0] || "") : "")).join("")
      : "";
    if (!translated.trim()) throw new Error("翻译服务没有返回结果");
    output.push(translated);
  }
  return { text: output.join("\n"), truncated: text.length > limited.length };
}

function renderDshThoughts(turn: DshTurn): HTMLElement | null {
  const thoughts = (turn.thoughts || []).filter((thought) => (thought.text || "").trim());
  if (!thoughts.length) return null;
  const wrapper = el("details", "dsh-thoughts-wrap");
  wrapper.append(el("summary", "dsh-thoughts-summary", `分析思考 · ${thoughts.length} 段（展开查看原始 reasoning）`));
  const section = el("div", "dsh-thoughts");
  const head = el("div", "dsh-thoughts-head");
  head.append(
    el("span", "dsh-thoughts-title", `分析思考 · 原文 ${thoughts.length} 段`),
    el("span", "dsh-thoughts-hint", "DSH 模型原始 reasoning；非中文可点翻译"),
  );
  section.append(head);
  for (const thought of thoughts) {
    const item = el("div", "dsh-thought");
    const row = el("div", "dsh-thought-head");
    row.append(
      el("span", "dsh-thought-step", thought.step ? `步骤 ${thought.step}` : "思考"),
      el("span", "dsh-thought-time", thought.created_at ? fmtTime(thought.created_at) : ""),
    );
    const text = el("pre", "dsh-thought-text", redactSensitive(thought.text));
    const translation = el("div", "dsh-thought-translation");
    translation.hidden = true;
    if (needsTranslation(thought.text)) {
      const translate = el("button", "dsh-translate", "翻译");
      translate.type = "button";
      translate.title = "使用 Google 翻译，文本会发送到外部翻译服务";
      translate.onclick = async () => {
        translate.disabled = true;
        translate.textContent = "翻译中…";
        translation.hidden = false;
        translation.replaceChildren(el("b", "", "翻译 · Google"), el("span", "", "正在翻译…"));
        try {
          const result = await translateThought(thought.text);
          translation.replaceChildren(el("b", "", "翻译 · Google"));
          translation.append(el("span", "", result.text || "翻译服务没有返回结果。"));
          if (result.truncated) translation.append(el("div", "dsh-thought-note", "原文较长，仅翻译了前 2400 个字符。"));
          translate.textContent = "重新翻译";
        } catch (error: any) {
          translation.replaceChildren(el("b", "", "翻译失败："), el("span", "", error?.message || String(error)));
          translate.textContent = "重试翻译";
        } finally {
          translate.disabled = false;
        }
      };
      row.append(translate);
    }
    item.append(row, text, translation);
    section.append(item);
  }
  wrapper.append(section);
  return wrapper;
}

function renderDshFile(file: DshTurnFile, turn?: DshTurn): HTMLElement {
  const button = el("button", "dsh-file");
  button.type = "button";
  const head = el("span", "dsh-file-head");
  head.append(el("span", "dsh-file-path", file.path));
  const meta = el("span", "dsh-file-meta");
  if (file.module) meta.append(el("span", "dsh-file-module", file.module));
  else if (file.language) meta.append(el("span", "dsh-file-module", file.language));
  if (file.added || file.deleted) {
    const diff = el("span", "dsh-file-diff");
    diff.append(el("b", "diff-add", `+${file.added}`), el("b", "diff-del", `-${file.deleted}`));
    meta.append(diff);
  }
  head.append(meta);
  button.append(head);
  if (file.symbols.length) {
    const symbols = el("span", "dsh-symbols");
    for (const symbol of file.symbols) {
      const mark = symbol.change === "added" ? "+" : symbol.change === "removed" ? "-" : "~";
      symbols.append(el("span", `dsh-symbol dsh-symbol-${symbol.change}`, `${mark}${symbol.name}`));
    }
    button.append(symbols);
  }
  button.onclick = () => {
    if (turn) void openDshTurnFile(turn, file.path);
    else void focusReviewFile(file.path);
  };
  return button;
}


const AGENT_LOGOS: Record<AgentSetupItem["id"], string> = {
  dsh: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M23.748 4.651c-.254-.124-.364.113-.512.233-.051.04-.094.09-.137.137-.372.397-.806.657-1.373.626-.829-.046-1.537.214-2.163.848-.133-.782-.575-1.248-1.247-1.548-.352-.155-.708-.311-.955-.65-.172-.24-.219-.509-.305-.774-.055-.16-.11-.323-.293-.35-.2-.031-.278.136-.356.276-.313.572-.434 1.202-.422 1.84.027 1.436.633 2.58 1.838 3.393.137.094.172.187.129.323-.082.28-.18.553-.266.833-.055.179-.137.218-.328.14a5.5 5.5 0 0 1-1.737-1.179c-.857-.828-1.631-1.743-2.597-2.46a12 12 0 0 0-.689-.47c-.985-.957.13-1.743.387-1.836.27-.098.094-.433-.778-.428-.872.003-1.67.295-2.687.685a3 3 0 0 1-.465.136 9.6 9.6 0 0 0-2.883-.101c-1.885.21-3.39 1.1-4.497 2.622C.082 8.776-.231 10.854.152 13.02c.403 2.284 1.568 4.175 3.36 5.653 1.857 1.533 3.997 2.284 6.438 2.14 1.482-.085 3.132-.284 4.994-1.86.47.234.962.328 1.78.398.629.058 1.235-.031 1.705-.129.735-.155.684-.836.418-.961-2.155-1.004-1.682-.595-2.112-.926 1.095-1.295 2.768-3.598 3.284-6.733.05-.346.115-.834.108-1.114-.004-.171.035-.238.23-.257a4.2 4.2 0 0 0 1.545-.475c1.397-.763 1.96-2.016 2.093-3.517.02-.23-.004-.467-.247-.588M11.58 18.168c-2.088-1.642-3.101-2.183-3.52-2.16-.39.024-.32.472-.234.763.09.288.207.487.371.74.114.167.192.416-.113.603-.673.416-1.842-.14-1.897-.168-1.361-.801-2.5-1.86-3.301-3.306-.775-1.393-1.225-2.888-1.299-4.482-.02-.385.094-.522.477-.592a4.7 4.7 0 0 1 1.53-.038c2.131.311 3.946 1.264 5.467 2.774.868.86 1.525 1.887 2.202 2.89.72 1.066 1.494 2.082 2.48 2.915.348.291.626.513.892.677-.802.09-2.14.109-3.055-.615zm1.001-6.44a.306.306 0 0 1 .415-.287.3.3 0 0 1 .113.074.3.3 0 0 1 .086.214c0 .17-.136.307-.308.307a.303.303 0 0 1-.306-.307m3.11 1.596c-.2.081-.4.151-.591.16a1.25 1.25 0 0 1-.798-.254c-.274-.23-.47-.358-.551-.758a1.7 1.7 0 0 1 .015-.588c.07-.327-.007-.537-.238-.727-.188-.156-.426-.199-.689-.199a.6.6 0 0 1-.254-.078.253.253 0 0 1-.114-.358 1 1 0 0 1 .192-.21c.356-.202.767-.136 1.146.016.352.144.618.408 1.001.782.392.451.462.576.685.915.176.264.336.536.446.848.066.194-.02.353-.25.45"/></svg>`,
  claude: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m4.7144 15.9555 4.7174-2.6471.079-.2307-.079-.1275h-.2307l-.7893-.0486-2.6956-.0729-2.3375-.0971-2.2646-.1214-.5707-.1215-.5343-.7042.0546-.3522.4797-.3218.686.0608 1.5179.1032 2.2767.1578 1.6514.0972 2.4468.255h.3886l.0546-.1579-.1336-.0971-.1032-.0972L6.973 9.8356l-2.55-1.6879-1.3356-.9714-.7225-.4918-.3643-.4614-.1578-1.0078.6557-.7225.8803.0607.2246.0607.8925.686 1.9064 1.4754 2.4893 1.8336.3643.3035.1457-.1032.0182-.0728-.164-.2733-1.3539-2.4467-1.445-2.4893-.6435-1.032-.17-.6194c-.0607-.255-.1032-.4674-.1032-.7285L6.287.1335 6.6997 0l.9957.1336.419.3642.6192 1.4147 1.0018 2.2282 1.5543 3.0296.4553.8985.2429.8318.091.255h.1579v-.1457l.1275-1.706.2368-2.0947.2307-2.6957.0789-.7589.3764-.9107.7468-.4918.5828.2793.4797.686-.0668.4433-.2853 1.8517-.5586 2.9021-.3643 1.9429h.2125l.2429-.2429.9835-1.3053 1.6514-2.0643.7286-.8196.85-.9046.5464-.4311h1.0321l.759 1.1293-.34 1.1657-1.0625 1.3478-.8804 1.1414-1.2628 1.7-.7893 1.36.0729.1093.1882-.0183 2.8535-.607 1.5421-.2794 1.8396-.3157.8318.3886.091.3946-.3278.8075-1.967.4857-2.3072.4614-3.4364.8136-.0425.0304.0486.0607 1.5482.1457.6618.0364h1.621l3.0175.2247.7892.522.4736.6376-.079.4857-1.2142.6193-1.6393-.3886-3.825-.9107-1.3113-.3279h-.1822v.1093l1.0929 1.0686 2.0035 1.8092 2.5075 2.3314.1275.5768-.3218.4554-.34-.0486-2.2039-1.6575-.85-.7468-1.9246-1.621h-.1275v.17l.4432.6496 2.3436 3.5214.1214 1.0807-.17.3521-.6071.2125-.6679-.1214-1.3721-1.9246L14.38 17.959l-1.1414-1.9428-.1397.079-.674 7.2552-.3156.3703-.7286.2793-.6071-.4614-.3218-.7468.3218-1.4753.3886-1.9246.3157-1.53.2853-1.9004.17-.6314-.0121-.0425-.1397.0182-1.4328 1.9672-2.1796 2.9446-1.7243 1.8456-.4128.164-.7164-.3704.0667-.6618.4008-.5889 2.386-3.0357 1.4389-1.882.929-1.0868-.0062-.1579h-.0546l-6.3385 4.1164-1.1293.1457-.4857-.4554.0608-.7467.2307-.2429 1.9064-1.3114Z"/></svg>`,
  codex: `<svg viewBox="-1 -0.1 949.1 959.8" aria-hidden="true"><path d="m925.8 456.3c10.4 23.2 17 48 19.7 73.3 2.6 25.3 1.3 50.9-4.1 75.8-5.3 24.9-14.5 48.8-27.3 70.8-8.4 14.7-18.3 28.5-29.7 41.2-11.3 12.6-23.9 24-37.6 34-13.8 10-28.5 18.4-44.1 25.3-15.5 6.8-31.7 12-48.3 15.4-7.8 24.2-19.4 47.1-34.4 67.7-14.9 20.6-33 38.7-53.6 53.6-20.6 15-43.4 26.6-67.6 34.4-24.2 7.9-49.5 11.8-75 11.8-16.9.1-33.9-1.7-50.5-5.1-16.5-3.5-32.7-8.8-48.2-15.7s-30.2-15.5-43.9-25.5c-13.6-10-26.2-21.5-37.4-34.2-25 5.4-50.6 6.7-75.9 4.1-25.3-2.7-50.1-9.3-73.4-19.7-23.2-10.3-44.7-24.3-63.6-41.4s-35-37.1-47.7-59.1c-8.5-14.7-15.5-30.2-20.8-46.3s-8.8-32.7-10.6-49.6c-1.8-16.8-1.7-33.8.1-50.7 1.8-16.8 5.5-33.4 10.8-49.5-17-18.9-31-40.4-41.4-63.6-10.3-23.3-17-48-19.6-73.3-2.7-25.3-1.3-50.9 4-75.8s14.5-48.8 27.3-70.8c8.4-14.7 18.3-28.6 29.6-41.2s24-24 37.7-34 28.5-18.5 44-25.3c15.6-6.9 31.8-12 48.4-15.4 7.8-24.3 19.4-47.1 34.3-67.7 15-20.6 33.1-38.7 53.7-53.7 20.6-14.9 43.4-26.5 67.6-34.4 24.2-7.8 49.5-11.8 75-11.7 16.9-.1 33.9 1.6 50.5 5.1s32.8 8.7 48.3 15.6c15.5 7 30.2 15.5 43.9 25.5 13.7 10.1 26.3 21.5 37.5 34.2 24.9-5.3 50.5-6.6 75.8-4s50 9.3 73.3 19.6c23.2 10.4 44.7 24.3 63.6 41.4 18.9 17 35 36.9 47.7 59 8.5 14.6 15.5 30.1 20.8 46.3 5.3 16.1 8.9 32.7 10.6 49.6 1.8 16.9 1.8 33.9-.1 50.8-1.8 16.9-5.5 33.5-10.8 49.6 17.1 18.9 31 40.3 41.4 63.6zm-333.2 426.9c21.8-9 41.6-22.3 58.3-39s30-36.5 39-58.4c9-21.8 13.7-45.2 13.7-68.8v-223q-.1-.3-.2-.7-.1-.3-.3-.6-.2-.3-.5-.5-.3-.3-.6-.4l-80.7-46.6v269.4c0 2.7-.4 5.5-1.1 8.1-.7 2.7-1.7 5.2-3.1 7.6s-3 4.6-5 6.5a32.1 32.1 0 0 1 -6.5 5l-191.1 110.3c-1.6 1-4.3 2.4-5.7 3.2 7.9 6.7 16.5 12.6 25.5 17.8 9.1 5.2 18.5 9.6 28.3 13.2 9.8 3.5 19.9 6.2 30.1 8 10.3 1.8 20.7 2.7 31.1 2.7 23.6 0 47-4.7 68.8-13.8zm-455.1-151.4c11.9 20.5 27.6 38.3 46.3 52.7 18.8 14.4 40.1 24.9 62.9 31s46.6 7.7 70 4.6 45.9-10.7 66.4-22.5l193.2-111.5.5-.5q.2-.2.3-.6.2-.3.3-.6v-94l-233.2 134.9c-2.4 1.4-4.9 2.4-7.5 3.2-2.7.7-5.4 1-8.2 1-2.7 0-5.4-.3-8.1-1-2.6-.8-5.2-1.8-7.6-3.2l-191.1-110.4c-1.7-1-4.2-2.5-5.6-3.4-1.8 10.3-2.7 20.7-2.7 31.1s1 20.8 2.8 31.1c1.8 10.2 4.6 20.3 8.1 30.1 3.6 9.8 8 19.2 13.2 28.2zm-50.2-417c-11.8 20.5-19.4 43.1-22.5 66.5s-1.5 47.1 4.6 70c6.1 22.8 16.6 44.1 31 62.9 14.4 18.7 32.3 34.4 52.7 46.2l193.1 111.6q.3.1.7.2h.7q.4 0 .7-.2.3-.1.6-.3l81-46.8-233.2-134.6c-2.3-1.4-4.5-3.1-6.5-5a32.1 32.1 0 0 1 -5-6.5c-1.3-2.4-2.4-4.9-3.1-7.6-.7-2.6-1.1-5.3-1-8.1v-227.1c-9.8 3.6-19.3 8-28.3 13.2-9 5.3-17.5 11.3-25.5 18-7.9 6.7-15.3 14.1-22 22.1-6.7 7.9-12.6 16.5-17.8 25.5zm663.3 154.4c2.4 1.4 4.6 3 6.6 5 1.9 1.9 3.6 4.1 5 6.5 1.3 2.4 2.4 5 3.1 7.6.6 2.7 1 5.4.9 8.2v227.1c32.1-11.8 60.1-32.5 80.8-59.7 20.8-27.2 33.3-59.7 36.2-93.7s-3.9-68.2-19.7-98.5-39.9-55.5-69.5-72.5l-193.1-111.6q-.3-.1-.7-.2h-.7q-.3.1-.7.2-.3.1-.6.3l-80.6 46.6 233.2 134.7zm80.5-121h-.1v.1zm-.1-.1c5.8-33.6 1.9-68.2-11.3-99.7-13.1-31.5-35-58.6-63-78.2-28-19.5-61-30.7-95.1-32.2-34.2-1.4-68 6.9-97.6 23.9l-193.1 111.5q-.3.2-.5.5l-.4.6q-.1.3-.2.7-.1.3-.1.7v93.2l233.2-134.7c2.4-1.4 5-2.4 7.6-3.2 2.7-.7 5.4-1 8.1-1 2.8 0 5.5.3 8.2 1 2.6.8 5.1 1.8 7.5 3.2l191.1 110.4c1.7 1 4.2 2.4 5.6 3.3zm-505.3-103.2c0-2.7.4-5.4 1.1-8.1.7-2.6 1.7-5.2 3.1-7.6 1.4-2.3 3-4.5 5-6.5 1.9-1.9 4.1-3.6 6.5-4.9l191.1-110.3c1.8-1.1 4.3-2.5 5.7-3.2-26.2-21.9-58.2-35.9-92.1-40.2-33.9-4.4-68.3 1-99.2 15.5-31 14.5-57.2 37.6-75.5 66.4-18.3 28.9-28 62.3-28 96.5v223q.1.4.2.7.1.3.3.6.2.3.5.6.2.2.6.4l80.7 46.6zm43.8 294.7 103.9 60 103.9-60v-119.9l-103.8-60-103.9 60z"/></svg>`,
};

/* ---------- Agent onboarding ---------- */

let setupLoading = false;
let setupInstalling: string | null = null;
let setupProbe: AgentSetupProbe | null = null;

function setupAgentStatus(item: AgentSetupItem): string {
  if (item.configured) return "已接入";
  if (item.detected) return "未接入";
  return "未安装";
}

function renderAgentSetup(probe: AgentSetupProbe) {
  const box = $("#setup-agents");
  if (!box) return;
  box.replaceChildren();
  for (const item of probe.agents) {
    const row = el("div", "setup-agent");
    const identity = el("div", "setup-agent-identity");
    const mark = el("span", `setup-agent-mark ${item.id}`);
    mark.innerHTML = AGENT_LOGOS[item.id];
    mark.title = item.name;
    const copy = el("div", "setup-agent-copy");
    const title = el("div", "setup-agent-title");
    title.append(el("b", "", item.name));
    if (item.version) title.append(el("code", "", item.version));
    copy.append(title);
    identity.append(mark, copy);

    const status = el("span", `setup-agent-status ${item.configured ? "connected" : item.detected ? "detected" : "missing"}`, setupAgentStatus(item));
    const action = el("button", "btn btn-compact", item.configured ? "重新接入" : "接入");
    action.type = "button";
    action.disabled = !item.detected || setupLoading || Boolean(setupInstalling);
    if (setupInstalling === item.id) action.textContent = "接入中…";
    action.title = item.config_path || item.path || item.hint;
    action.onclick = () => void installAgent(item);

    const side = el("div", "setup-agent-side");
    side.append(status, action);
    row.append(identity, side);
    box.append(row);
  }

  const connected = probe.agents.filter((item) => item.configured).length;
  const health = $("#setup-health");
  if (health) {
    health.textContent = connected === probe.agents.length ? "全部已接入" : connected ? `已接入 ${connected}/${probe.agents.length}` : "未接入";
    health.className = `badge ${connected === probe.agents.length ? "green" : connected ? "amber" : ""}`.trim();
  }
  const refresh = $("#setup-refresh") as HTMLButtonElement | null;
  if (refresh) refresh.disabled = setupLoading || Boolean(setupInstalling);
}

function showSetupResult(kind: "ok" | "warn" | "error", title: string, copy: string) {
  const box = $("#setup-result");
  if (!box) return;
  box.hidden = false;
  box.className = `setup-auto-result ${kind === "ok" ? "" : kind === "warn" ? "is-warn" : "is-error"}`.trim();
  const head = el("div", "setup-result-head");
  head.append(
    el("span", `badge ${kind === "ok" ? "green" : kind === "warn" ? "amber" : "red"}`, kind === "ok" ? "成功" : kind === "warn" ? "待确认" : "失败"),
    el("b", "", title),
  );
  box.replaceChildren(head, el("p", "", copy));
}

async function loadAgentSetup() {
  if (setupLoading) return;
  setupLoading = true;
  const refresh = $("#setup-refresh") as HTMLButtonElement | null;
  if (refresh) refresh.disabled = true;
  try {
    setupProbe = await api<AgentSetupProbe>("/api/agents/setup");
    renderAgentSetup(setupProbe);
  } catch (error) {
    $("#setup-health").textContent = "检测失败";
    $("#setup-health").className = "badge red";
    showSetupResult("error", "无法读取本机环境", error.message);
  } finally {
    setupLoading = false;
    if (setupProbe) renderAgentSetup(setupProbe);
    if (refresh) refresh.disabled = false;
  }
}

async function installAgent(item: AgentSetupItem) {
  if (setupInstalling || !item.detected) return;
  setupInstalling = item.id;
  if (setupProbe) renderAgentSetup(setupProbe);
  try {
    const result = await api<AgentSetupResult>(`/api/agents/setup/${item.id}`, { method: "POST" });
    setupProbe = result.probe;
    renderAgentSetup(result.probe);
    showSetupResult(result.ok ? "ok" : "warn", result.ok ? `${item.name} 已接入` : `${item.name} 配置已写入`, result.message);
  } catch (error) {
    showSetupResult("error", `${item.name} 接入失败`, error.message);
  } finally {
    setupInstalling = null;
    if (setupProbe) renderAgentSetup(setupProbe);
  }
}

/* ---------- change impact ---------- */

async function loadImpact() {
  const repoId = state.activeRepoId;
  const entryId = state.activeEntryId;
  const box = $("#impact-view");
  if (!repoId || !entryId) {
    box?.replaceChildren(el("div", "empty", "先在“功能链路”选择一个入口。"));
    return;
  }
  if (state.impactLoading) return;
  state.impactLoading = true;
  box?.replaceChildren(el("div", "loading", "正在分析变更和测试…"));
  try {
    const impact = await api<Impact>(
      `/api/repositories/${repoId}/impact?entry=${encodeURIComponent(entryId)}`
    );
    if (state.activeRepoId !== repoId || state.activeEntryId !== entryId) return;
    state.impact = impact;
    renderImpact();
  } catch (error) {
    if (state.activeRepoId !== repoId || state.activeEntryId !== entryId) return;
    box?.replaceChildren(el("div", "error-box", `变更影响加载失败：${error.message}`));
  } finally {
    state.impactLoading = false;
  }
}

function renderImpact() {
  const impact = state.impact;
  const box = $("#impact-view");
  if (!impact || !box) return;
  box.replaceChildren();
  const top = el("div", "impact-top");
  top.append(
    el("span", `http-method method-${impact.entry.http_method.toLowerCase()}`, impact.entry.http_method),
    el("code", "impact-path", impact.entry.path),
    el("span", "impact-feature", reviewFeatureName(impact.entry)),
  );
  box.append(top);
  const summary = el("div", "impact-summary");
  const stats: Array<[string, string, string]> = [
    ["变更文件", fmt(impact.summary.changed_files), "当前链路涉及的源码"],
    ["相关测试", fmt(impact.summary.tests), impact.summary.tests ? "静态匹配，需执行验证" : "静态分析未匹配到测试"],
    ["涉及表", fmt(impact.summary.tables), "读/写"],
    ["未解析", fmt(impact.summary.unresolved), "静态风险"],
  ];
  for (const [label, value, hint] of stats) {
    const card = el("div", "impact-stat");
    card.append(el("div", "impact-stat-label", label), el("div", "impact-stat-value", value), el("div", "impact-stat-hint", hint));
    summary.append(card);
  }
  box.append(summary);
  box.append(el("div", "brief-section-head", "最近变更"));
  if (!impact.changed_files.length) {
    box.append(el("div", "empty", "没有找到当前链路文件在 changes 表中的记录。"));
  } else {
    const list = el("div", "impact-changes");
    for (const change of impact.changed_files) {
      const row = el("div", "impact-change");
      row.append(
        sourceButton(change.path, 1, change.path.split("/").pop() || change.path),
        el("span", "impact-change-module", change.module),
        el("span", "impact-change-meta", `${change.kind} · ${change.symbols} 符号 · ${fmtTime(change.created_at)}`),
      );
      list.append(row);
    }
    box.append(list);
  }
  box.append(el("div", "brief-section-head", "相关测试"));
  if (!impact.tests.length) {
    box.append(el("div", "empty", "没有按 import/类名匹配到测试；这表示未知，不表示不需要测试。"));
  } else {
    const list = el("div", "impact-tests");
    for (const test of impact.tests) {
      const row = el("div", "impact-test");
      row.append(
        sourceButton(test.file, test.line, `${test.class}.${test.method}`),
        el("span", "impact-test-reason", test.reason),
      );
      list.append(row);
    }
    box.append(list);
  }
  if (impact.tables.length) {
    box.append(el("div", "brief-section-head", "涉及表"));
    const tables = el("div", "badges");
    for (const table of impact.tables) tables.append(badge(table, "green"));
    box.append(tables);
  }
}

/* ---------- JVM model ---------- */

async function loadJvmTree(reset = true) {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  const query = ($("#jvm-search").value || "").trim();
  if (reset) {
    state.jvmTree = null;
    state.jvmClass = null;
    state.jvmDetail = null;
    $("#jvm-count").textContent = "";
    $("#jvm-summary").replaceChildren();
    $("#jvm-class-list").replaceChildren(el("div", "loading", "正在加载 JVM 包树…"));
    $("#jvm-class-detail").replaceChildren(el("div", "empty", "从左侧包树选择 class，查看它的层级、字段和方法。"));
    $("#jvm-more").hidden = true;
  }
  try {
    const tree = await api<JvmTree>(
      `/api/repositories/${repoId}/jvm/tree?q=${encodeURIComponent(query)}`
    );
    if (state.activeRepoId !== repoId) return;
    state.jvmTree = tree;
    state.jvm = {
      classes: tree.classes,
      interface_count: tree.interface_count,
      method_count: tree.method_count,
      call_count: tree.call_count,
      line_count: tree.line_count,
      total: tree.total,
      page: 1,
      page_size: 0,
      items: [],
    };
    if (reset) {
      state.jvmExpanded = expandedForTree(buildPackageTree(tree.packages), query);
    }
    if (state.jvmClass) expandClassPath(state.jvmClass);
    renderJvm();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#jvm-class-list").replaceChildren(el("div", "error-box", `JVM 包树加载失败：${error.message}`));
    $("#jvm-count").textContent = "";
  }
}

function buildPackageTree(groups: JvmPackageGroup[]): PackageTreeNode[] {
  const roots: PackageTreeNode[] = [];
  for (const group of groups) {
    const parts = group.name ? group.name.split(".") : ["(default package)"];
    let level = roots;
    let prefix = "";
    let node: PackageTreeNode | null = null;
    for (const segment of parts) {
      prefix = prefix ? `${prefix}.${segment}` : segment;
      let child = level.find((item) => item.segment === segment);
      if (!child) {
        child = { segment, prefix, count: 0, classes: [], children: [] };
        level.push(child);
      }
      node = child;
      level = child.children;
    }
    if (node) node.classes.push(...group.classes);
  }
  const count = (node: PackageTreeNode): number => {
    node.children.sort((left, right) => left.segment.localeCompare(right.segment, "zh-CN"));
    node.classes.sort((left, right) => left.name.localeCompare(right.name, "zh-CN"));
    node.count = node.classes.length + node.children.reduce((sum, child) => sum + count(child), 0);
    return node.count;
  };
  for (const root of roots) count(root);
  roots.sort((left, right) => right.count - left.count || left.segment.localeCompare(right.segment, "zh-CN"));
  return roots;
}

function expandedForTree(roots: PackageTreeNode[], query: string): Set<string> {
  const expanded = new Set<string>();
  if (query.trim()) {
    const visit = (node: PackageTreeNode) => {
      if (node.count > 0) expanded.add(node.prefix || "__default");
      for (const child of node.children) visit(child);
    };
    for (const root of roots) visit(root);
    return expanded;
  }
  for (const root of roots) expanded.add(root.prefix || "__default");
  if (roots.length === 1) {
    let node = roots[0];
    for (let depth = 0; depth < 2 && node.children.length; depth += 1) {
      node = node.children[0];
      expanded.add(node.prefix || "__default");
    }
  }
  return expanded;
}

function treeKey(node: PackageTreeNode): string {
  return node.prefix || "__default";
}

function expandClassPath(name: string) {
  const parts = name.split(".").slice(0, -1);
  let prefix = "";
  for (const part of parts) {
    prefix = prefix ? `${prefix}.${part}` : part;
    state.jvmExpanded.add(prefix);
  }
}

function renderPackageNode(node: PackageTreeNode, container: HTMLElement, depth: number) {
  const expanded = state.jvmExpanded.has(treeKey(node));
  const head = el("button", "jvm-tree-package");
  head.type = "button";
  head.style.paddingLeft = `${4 + depth * 11}px`;
  head.title = node.prefix;
  head.append(
    el("span", "jvm-tree-caret", expanded ? "▾" : "▸"),
    el("span", "jvm-tree-segment", node.segment),
    el("span", "jvm-tree-count", fmt(node.count)),
  );
  head.onclick = () => {
    if (expanded) state.jvmExpanded.delete(treeKey(node));
    else state.jvmExpanded.add(treeKey(node));
    renderJvmTree();
  };
  container.append(head);
  if (!expanded) return;
  for (const child of node.children) renderPackageNode(child, container, depth + 1);
  for (const item of node.classes) {
    const button = el("button", "jvm-tree-class");
    button.type = "button";
    button.style.paddingLeft = `${18 + depth * 11}px`;
    button.title = `${item.name}\n${item.class_file}`;
    if (item.name === state.jvmClass) button.classList.add("active");
    button.append(el("span", "jvm-tree-class-name", item.name.split(".").pop() || item.name));
    if (item.is_interface) button.append(badge("I", "blue"));
    if (item.is_test) button.append(badge("T", "amber"));
    button.onclick = () => openJvmClass(item.name);
    container.append(button);
  }
}

function renderJvmTree() {
  const tree = state.jvmTree;
  const list = $("#jvm-class-list");
  if (!tree || !list) return;
  $("#jvm-more").hidden = true;
  $("#jvm-tree-count").textContent = `${fmt(tree.packages.length)} 包 / ${fmt(tree.total)} 类`;
  list.replaceChildren();
  if (!tree.total) {
    list.append(el("div", "empty",
      tree.classes
        ? "没有匹配的 class；换一个类名、包名或父类试试。"
        : "没有找到 class。请先构建 Java 模块，确认 target/classes 存在后重新扫描。"));
    return;
  }
  const roots = buildPackageTree(tree.packages);
  for (const root of roots) renderPackageNode(root, list, 0);
}

async function loadJvm(reset = true) {
  if (state.jvmMode === "tree") return loadJvmTree(reset);
  const repoId = state.activeRepoId;
  if (!repoId) return;
  const query = ($("#jvm-search").value || "").trim();
  const page = reset ? 1 : (state.jvm?.page || 1) + 1;
  if (reset) {
    state.jvmClass = null;
    state.jvmDetail = null;
    $("#jvm-count").textContent = "";
    $("#jvm-summary").replaceChildren();
    $("#jvm-class-list").replaceChildren(el("div", "loading", "正在加载 JVM class…"));
    $("#jvm-class-detail").replaceChildren(el("div", "empty", "选择左侧 class，查看它的层级、字段和方法。"));
    $("#jvm-more").hidden = true;
  }
  try {
    const data = await api<JvmOverview>(
      `/api/repositories/${repoId}/jvm?q=${encodeURIComponent(query)}` +
      `&page=${page}&page_size=80`
    );
    if (state.activeRepoId !== repoId) return;
    if (reset || !state.jvm) {
      state.jvm = data;
    } else {
      state.jvm.items.push(...data.items);
      state.jvm.page = data.page;
      state.jvm.total = data.total;
    }
    renderJvm();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    $("#jvm-class-list").replaceChildren(el("div", "error-box", `JVM 模型加载失败：${error.message}`));
    $("#jvm-count").textContent = "";
  }
}

function renderJvm() {
  const data = state.jvm;
  if (!data) return;
  $("#jvm-count").textContent = `${fmt(data.total)} / ${fmt(data.classes)} 个 class`;
  const summary = $("#jvm-summary");
  summary.replaceChildren();
  const stats: Array<[string, string, string]> = [
    ["class", fmt(data.classes), "已解析"],
    ["接口", fmt(data.interface_count), "interface"],
    ["方法", fmt(data.method_count), "含描述符"],
    ["字节码调用", fmt(data.call_count), `${fmt(data.line_count)} 个有行号`],
  ];
  for (const [label, value, hint] of stats) {
    const item = el("div", "jvm-stat");
    item.append(
      el("div", "jvm-stat-label", label),
      el("div", "jvm-stat-value", value),
      el("div", "jvm-stat-hint", hint),
    );
    summary.append(item);
  }
  if (state.jvmMode === "tree") renderJvmTree();
  else renderJvmClassList();
  if (state.jvmDetail) renderJvmClassDetail();
}

function annotationChips(annotations: AnnotationFact[] | undefined): HTMLElement | null {
  if (!annotations?.length) return null;
  const wrap = el("div", "jvm-annotations");
  for (const annotation of annotations) {
    const chip = el("span", "jvm-annotation");
    chip.title = annotation.raw || `@${annotation.name}`;
    chip.append(el("code", "jvm-annotation-name", `@${annotation.name}`));
    if (annotation.values?.length) {
      chip.append(el("span", "jvm-annotation-value", annotation.values.join(", ")));
    }
    chip.append(el("span", `jvm-annotation-source ${annotation.from_bytecode ? "bytecode" : "source"}`, annotation.from_bytecode ? "字节码" : "源码"));
    wrap.append(chip);
  }
  return wrap;
}

function compactPackage(packageName: string): string {
  if (!packageName) return "default";
  const parts = packageName.split(".").filter(Boolean);
  if (parts.length <= 3) return packageName;
  return `…${parts.slice(-3).join(".")}`;
}

function renderJvmClassList() {
  const data = state.jvm;
  const list = $("#jvm-class-list");
  if (!data) return;
  $("#jvm-tree-count").textContent = "";
  list.replaceChildren();
  if (!data.items.length) {
    list.append(el("div", "empty",
      data.classes
        ? "没有匹配的 class；换一个类名、包名或父类试试。"
        : "没有找到 class。请先构建 Java 模块，确认 target/classes 存在后重新扫描。"));
    $("#jvm-more").hidden = true;
    return;
  }
  for (const item of data.items) {
    const button = el("button", "jvm-class-item");
    button.type = "button";
    if (item.name === state.jvmClass) button.classList.add("active");
    button.title = item.class_file;
    const head = el("div", "jvm-class-item-head");
    const simple = item.name.split(".").pop() || item.name;
    head.append(
      el("span", "jvm-class-item-name", simple),
      el("span", "jvm-class-item-package", compactPackage(item.package)),
    );
    const flags = el("div", "jvm-class-item-flags");
    if (item.is_interface) flags.append(badge("interface", "blue"));
    if (item.is_test) flags.append(badge("test", "amber"));
    if (!item.has_lines) flags.append(badge("无行号", "amber"));
    flags.append(badge(`${fmt(item.method_count)} 方法`), badge(`${fmt(item.field_count)} 字段`));
    button.append(head, flags);
    button.onclick = () => openJvmClass(item.name);
    list.append(button);
  }
  $("#jvm-more").hidden = data.items.length >= data.total;
}

async function openJvmClass(name: string) {
  if (!state.activeRepoId) return;
  state.jvmClass = name;
  state.jvmDetail = null;
  const params = new URLSearchParams(location.search);
  params.set("repo", String(state.activeRepoId));
  params.set("jvm", name);
  history.replaceState(null, "", `?${params.toString()}`);
  expandClassPath(name);
  if (state.jvmMode === "tree") renderJvmTree();
  else renderJvmClassList();
  const box = $("#jvm-class-detail");
  box.replaceChildren(el("div", "loading", "正在读取 class 结构…"));
  try {
    const detail = await api<JvmClassDetail>(
      `/api/repositories/${state.activeRepoId}/jvm/class?name=${encodeURIComponent(name)}`
    );
    if (state.activeRepoId !== null && state.jvmClass !== name) return;
    state.jvmDetail = detail;
    renderJvmClassDetail();
  } catch (error) {
    box.replaceChildren(el("div", "error-box", error.message));
  }
}

function jvmClassLink(name: string): HTMLElement {
  const link = el("button", "jvm-class-link", jvmShortName(name));
  link.type = "button";
  link.title = `打开 ${name}`;
  link.onclick = () => openJvmClass(name);
  return link;
}

function renderJvmClassDetail() {
  const detail = state.jvmDetail;
  const box = $("#jvm-class-detail");
  if (!detail) return;
  box.replaceChildren();

  const head = el("div", "jvm-class-head");
  const identity = el("div", "jvm-class-identity");
  const displayName = el("div", "jvm-class-name", jvmShortName(detail.name));
  displayName.title = detail.name;
  const packageLabel = el("div", "jvm-class-package", compactPackage(detail.package));
  packageLabel.title = detail.package;
  identity.append(displayName, packageLabel);
  const flags = el("div", "badges");
  flags.append(badge(detail.is_interface ? "interface" : "class", detail.is_interface ? "blue" : ""));
  if (detail.is_test) flags.append(badge("test", "amber"));
  flags.append(badge(`${fmt(detail.methods.length)} 方法`), badge(`${fmt(detail.fields.length)} 字段`));
  if (detail.source_file) flags.append(badge("源码可定位", "green"));
  else flags.append(badge("仅 class", "amber"));
  if (detail.modified) {
    const built = new Date(detail.modified).toLocaleString();
    const node = badge("class 时间", "");
    node.title = `class 文件修改时间：${built}`;
    flags.append(node);
  }
  identity.append(flags);
  const actions = el("div", "jvm-class-actions");
  if (detail.source_file) {
    const open = el("button", "btn btn-primary", "打开源码");
    open.type = "button";
    open.onclick = () => openSource(detail.source_file!, 1);
    actions.append(open);
  }
  head.append(identity, actions);
  box.append(head);

  const file = el("div", "jvm-class-file");
  file.title = detail.class_file;
  file.append(el("span", "jvm-label", "class "), detail.class_file.split("/").pop() || detail.class_file);
  box.append(file);
  const classAnnotations = annotationChips(detail.annotations);
  if (classAnnotations) {
    const section = el("section", "jvm-detail-section");
    section.append(el("div", "jvm-detail-title", `类注解 · ${detail.annotations?.length || 0}`), classAnnotations);
    box.append(section);
  }

  const hierarchy = el("div", "jvm-hierarchy");
  if (detail.super_name) {
    const row = el("div", "jvm-hierarchy-row");
    row.append(el("span", "jvm-hierarchy-label", "继承"), jvmClassLink(detail.super_name));
    hierarchy.append(row);
  }
  if (detail.interfaces.length) {
    const row = el("div", "jvm-hierarchy-row");
    row.append(el("span", "jvm-hierarchy-label", "实现"));
    for (const name of detail.interfaces) row.append(jvmClassLink(name));
    hierarchy.append(row);
  }
  if (detail.implementations.length) {
    const row = el("div", "jvm-hierarchy-row");
    row.append(el("span", "jvm-hierarchy-label", "子类 / 实现"));
    for (const name of detail.implementations.slice(0, 40)) row.append(jvmClassLink(name));
    if (detail.implementations.length > 40) row.append(el("span", "muted", `+${detail.implementations.length - 40}`));
    hierarchy.append(row);
  }
  if (hierarchy.childElementCount) box.append(hierarchy);

  const fields = el("section", "jvm-detail-section");
  fields.append(el("div", "jvm-detail-title", `字段 · ${detail.fields.length}`));
  if (!detail.fields.length) {
    fields.append(el("div", "jvm-muted", "没有字段"));
  } else {
    const list = el("div", "jvm-field-list");
    for (const field of detail.fields) {
      const row = el("div", "jvm-field");
      row.append(
        el("span", "jvm-field-name", field.name),
        el("code", "jvm-field-signature", field.signature),
        el("code", "jvm-field-descriptor", field.descriptor),
      );
      const annotations = annotationChips(field.annotations);
      if (annotations) row.append(annotations);
      list.append(row);
    }
    fields.append(list);
  }
  box.append(fields);

  const methods = el("section", "jvm-detail-section");
  methods.append(el("div", "jvm-detail-title", `方法 · ${detail.methods.length}`));
  if (!detail.methods.length) {
    methods.append(el("div", "jvm-muted", "没有可展示的方法"));
  } else {
    const list = el("div", "jvm-method-list");
    for (const method of detail.methods) {
      const card = el("div", "jvm-method");
      const methodHead = el("div", "jvm-method-head");
      const methodName = el("code", "jvm-method-name", `${method.name}${method.signature}`);
      methodName.title = method.descriptor;
      methodHead.append(methodName);
      if (method.line) {
        if (detail.source_file) {
          const line = el("button", "jvm-method-line", `:${method.line}`);
          line.type = "button";
          line.onclick = () => openSource(detail.source_file!, method.line || 1);
          methodHead.append(line);
        } else {
          methodHead.append(el("span", "jvm-method-line", `:${method.line}`));
        }
      }
      const annotations = annotationChips(method.annotations);
      if (annotations) methodHead.append(annotations);
      card.append(methodHead);
      const descriptor = el("div", "jvm-method-descriptor");
      descriptor.append(el("span", "jvm-label", "描述符 "), method.descriptor);
      card.append(descriptor);
      const parameterAnnotations = (method.param_annotations || []).flat();
      const parameterEvidence = annotationChips(parameterAnnotations);
      if (parameterEvidence) {
        const row = el("div", "jvm-param-annotations");
        row.append(el("span", "jvm-label", "参数注解 "), parameterEvidence);
        card.append(row);
      }
      if (method.calls.length) {
        const calls = el("div", "jvm-calls");
        for (const call of method.calls) {
          const row = el("div", "jvm-call");
          row.append(
            el("span", "jvm-opcode", call.opcode),
            el("code", "jvm-call-target", `${call.owner}.${call.name}${call.descriptor}`),
          );
          if (call.line) row.append(el("span", "jvm-call-line", `:${call.line}`));
          calls.append(row);
        }
        card.append(calls);
      } else {
        card.append(el("div", "jvm-muted", "没有字节码调用"));
      }
      list.append(card);
    }
    methods.append(list);
  }
  box.append(methods);
}


/* ---------- JVM execution projection ---------- */

function setJvmMode(mode: "tree" | "list") {
  if (state.jvmMode === mode) return;
  state.jvmMode = mode;
  state.jvm = null;
  state.jvmTree = null;
  state.jvmExpanded = new Set<string>();
  $("#jvm-view-tree").classList.toggle("active", mode === "tree");
  $("#jvm-view-list").classList.toggle("active", mode === "list");
  void loadJvm();
}

function setJvmView(view: "classes" | "execution") {
  state.jvmView = view;
  $("#jvm-tab-classes").classList.toggle("active", view === "classes");
  $("#jvm-tab-execution").classList.toggle("active", view === "execution");
  $("#jvm-classes-view").hidden = view !== "classes";
  $("#jvm-execution-view").hidden = view !== "execution";
  if (view === "execution") {
    renderJvmTraceEntries();
    if (!state.jvmTrace && !state.jvmTraceLoading && state.entries.length) {
      void loadJvmTrace(state.jvmTraceEntry || state.entries[0].id);
    }
  }
}

function renderJvmTraceEntries() {
  const select = $("#jvm-trace-entry") as HTMLSelectElement;
  if (!select) return;
  const previous = select.value || state.jvmTraceEntry || "";
  select.replaceChildren();
  if (!state.entries.length) {
    select.append(new Option("当前仓库没有可用入口", ""));
    select.disabled = true;
    return;
  }
  select.disabled = false;
  for (const entry of state.entries) {
    select.append(new Option(`${entry.http_method} ${entry.path} · ${entry.feature}`, entry.id));
  }
  const preferred = [previous, state.jvmTraceEntry, state.activeEntryId]
    .find((value) => value && state.entries.some((entry) => entry.id === value));
  select.value = preferred || state.entries[0].id;
  state.jvmTraceEntry = select.value;
}

async function loadJvmTrace(entryId?: string) {
  const repoId = state.activeRepoId;
  const entry = entryId || ($("#jvm-trace-entry") as HTMLSelectElement).value;
  if (!repoId || !entry) return;
  state.jvmTraceEntry = entry;
  state.jvmTraceLoading = true;
  $("#jvm-trace-status").textContent = "正在按字节码推演栈帧、堆和元空间…";
  $("#jvm-trace-view").replaceChildren(el("div", "loading", "正在生成 JVM 执行推演…"));
  const run = $("#jvm-trace-run") as HTMLButtonElement | null;
  if (run) run.disabled = true;
  try {
    const trace = await api<JvmTrace>(
      `/api/repositories/${repoId}/jvm/trace?entry=${encodeURIComponent(entry)}`
    );
    if (state.activeRepoId !== repoId) return;
    state.jvmTrace = trace;
    state.jvmTraceStep =
      trace.steps.find((step) => step.kind === "allocate" && step.stack_depth > 0)?.seq ||
      trace.steps.find((step) => step.kind === "push")?.seq ||
      1;
    renderJvmTrace();
  } catch (error) {
    if (state.activeRepoId !== repoId) return;
    state.jvmTrace = null;
    $("#jvm-trace-status").textContent = `推演失败：${error.message}`;
    $("#jvm-trace-view").replaceChildren(el("div", "error-box", error.message));
  } finally {
    state.jvmTraceLoading = false;
    if (run) run.disabled = false;
  }
}

function traceStepLabel(kind: string): string {
  const labels: Record<string, string> = {
    push: "入栈",
    pop: "出栈",
    allocate: "堆分配",
    field_write: "写字段",
    class_load: "元空间加载",
    cycle: "递归/环",
    table: "表访问",
    cache: "缓存",
    external: "外部调用",
    unresolved: "未解析",
    side_effect: "副作用",
  };
  return labels[kind] || kind;
}

function jvmShortName(name: string): string {
  return name.split(".").pop() || name;
}

function fmtBytes(value: number | null | undefined): string {
  if (value === null || value === undefined || value === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size >= 10 || unit === 0 ? size.toFixed(0) : size.toFixed(1)} ${units[unit]}`;
}

function setJvmTraceStep(seq: number) {
  const total = state.jvmTrace?.steps.length || 1;
  state.jvmTraceStep = Math.max(1, Math.min(total, seq));
  renderJvmTrace();
}

function renderJvmTrace() {
  const trace = state.jvmTrace;
  const box = $("#jvm-trace-view");
  if (!trace || !box) return;
  const steps = trace.steps;
  if (!steps.length) {
    $("#jvm-trace-status").textContent = `${trace.entry.path} · 没有可推演的方法`;
    box.replaceChildren(el("div", "empty", "该入口没有生成栈帧。请确认 target/classes 已编译，或换一个入口。"));
    return;
  }
  const step = steps.find((item) => item.seq === state.jvmTraceStep) || steps[0];
  $("#jvm-trace-status").textContent =
    `${trace.entry.http_method} ${trace.entry.path} · ${trace.summary.steps} 步 · ` +
    `${trace.summary.frames} 帧 · ${trace.summary.heap_objects} 个堆对象 · ${trace.summary.metaspace_classes} 个元空间类`;
  const frames = trace.frames.filter((frame) =>
    frame.pushed_at <= step.seq && (frame.popped_at === 0 || frame.popped_at > step.seq)
  );
  const objects = trace.objects.filter((object) => object.allocated_at <= step.seq);
  const classes = trace.metaspace.filter((item) => item.loaded_at <= step.seq);
  const boxChildren: HTMLElement[] = [];

  const summary = el("div", "jvm-trace-summary");
  const summaryItems: Array<[string, string, string]> = [
    ["栈帧", fmt(frames.length), `最大深度 ${trace.summary.max_depth}`],
    ["堆对象", fmt(objects.length), "new 预计分配"],
    ["元空间类", fmt(classes.length), fmtBytes(classes.reduce((sum, item) => sum + item.class_bytes, 0))],
    ["推演步数", fmt(trace.summary.steps), trace.truncated ? "已截断" : "完整展开"],
  ];
  for (const [label, value, hint] of summaryItems) {
    const card = el("div", "jvm-trace-stat");
    card.append(el("div", "jvm-trace-stat-label", label), el("div", "jvm-trace-stat-value", value), el("div", "jvm-trace-stat-hint", hint));
    summary.append(card);
  }
  boxChildren.push(summary);

  const flow = el("div", "jvm-arch-flow");
  for (const [index, label] of ["Class Loader", "Runtime Data Areas", "Execution Engine", "Native Interface"].entries()) {
    if (index) flow.append(el("span", "jvm-arch-arrow", "→"));
    flow.append(el("span", "jvm-arch-node", label));
  }
  boxChildren.push(flow);

  const areas = el("div", "jvm-areas");
  const areaData: Array<[string, string, string, string]> = [
    ["stack", "JVM Stack", fmt(frames.length), "活动栈帧"],
    ["heap", "Heap", fmt(objects.length), "预计对象"],
    ["meta", "Metaspace", fmt(classes.length), fmtBytes(classes.reduce((sum, item) => sum + item.class_bytes, 0))],
  ];
  for (const [kind, label, value, hint] of areaData) {
    const card = el("div", `jvm-area-card jvm-area-${kind}`);
    card.append(
      el("div", "jvm-area-tag", label),
      el("div", "jvm-area-value", value),
      el("div", "jvm-area-hint", hint),
    );
    areas.append(card);
  }
  boxChildren.push(areas);
  boxChildren.push(el("div", "jvm-areas-note",
    "PC 寄存器 / 本地方法栈：逐帧的字节码执行位置与本地调用帧；本推演只展开 Java 栈、堆和元空间。"));

  const event = el("div", "jvm-trace-event");
  const eventHead = el("div", "jvm-trace-event-head");
  eventHead.append(
    el("span", "jvm-trace-seq", `#${step.seq}`),
    el("span", "jvm-trace-kind", traceStepLabel(step.kind)),
    el("span", "jvm-trace-depth", `depth ${step.depth}`),
  );
  event.append(eventHead, el("div", "jvm-trace-detail", step.detail));
  if (step.method) event.append(el("code", "jvm-trace-method", step.method));
  if (step.line) event.append(el("span", "jvm-trace-line", `:${step.line}`));
  boxChildren.push(event);

  const controls = el("div", "jvm-trace-controls");
  const previous = el("button", "btn", "上一步") as HTMLButtonElement;
  previous.type = "button";
  previous.disabled = step.seq <= 1;
  previous.onclick = () => setJvmTraceStep(step.seq - 1);
  const next = el("button", "btn btn-primary", "下一步") as HTMLButtonElement;
  next.type = "button";
  next.disabled = step.seq >= steps.length;
  next.onclick = () => setJvmTraceStep(step.seq + 1);
  const range = el("input", "jvm-trace-range");
  range.type = "range";
  range.min = "1";
  range.max = String(steps.length);
  range.value = String(step.seq);
  range.oninput = () => setJvmTraceStep(Number(range.value));
  controls.append(previous, range, next, el("span", "jvm-trace-position", `${step.seq} / ${steps.length}`));
  boxChildren.push(controls);

  const layout = el("div", "jvm-trace-layout");
  const main = el("div", "jvm-trace-main");

  const stackSection = el("section", "jvm-trace-section");
  stackSection.append(el("div", "jvm-trace-section-title", `虚拟机栈 · ${frames.length} 个活动帧`));
  if (!frames.length) {
    stackSection.append(el("div", "jvm-muted", "当前步骤没有活动栈帧"));
  } else {
    const list = el("div", "jvm-frame-stack");
    for (const frame of [...frames].reverse()) {
      const card = el("div", "jvm-trace-frame");
      if (step.frame_id === frame.id) card.classList.add("active");
      const head = el("div", "jvm-frame-head");
      head.append(
        el("span", "jvm-frame-depth", `#${frame.depth}`),
        el("code", "jvm-frame-name", `${jvmShortName(frame.class)}.${frame.method}`),
        el("span", "jvm-frame-line", frame.line ? `:${frame.line}` : ""),
      );
      card.append(head);
      card.append(el("div", "jvm-frame-meta",
        `${frame.is_static ? "static" : "instance"} · 局部变量槽 ${frame.max_locals} · 操作数栈上限 ${frame.max_stack}`));
      if (frame.slots.length) {
        const slots = el("div", "jvm-frame-slots");
        for (const slot of frame.slots) {
          slots.append(el("span", "jvm-slot", `${slot.slot}:${slot.name} ${slot.descriptor}`));
        }
        card.append(slots);
      }
      if (frame.allocations.length) {
        card.append(el("div", "jvm-frame-allocs", `new → ${frame.allocations.join(", ")}`));
      }
      list.append(card);
    }
    stackSection.append(list);
  }
  main.append(stackSection);

  const heapSection = el("section", "jvm-trace-section");
  heapSection.append(el("div", "jvm-trace-section-title", `堆 · ${objects.length} 个预计对象`));
  if (!objects.length) {
    heapSection.append(el("div", "jvm-muted", "当前步骤还没有 new 指令对应到堆对象"));
  } else {
    const list = el("div", "jvm-object-list");
    for (const object of objects) {
      const card = el("div", "jvm-trace-object");
      if (step.object_id === object.id) card.classList.add("active");
      const head = el("div", "jvm-object-head");
      head.append(
        el("span", "jvm-object-id", object.id),
        el("code", "jvm-object-class", jvmShortName(object.class)),
        el("span", "jvm-object-line", object.line ? `:${object.line}` : ""),
      );
      card.append(head);
      if (object.fields.length) {
        const fields = el("div", "jvm-object-fields");
        for (const field of object.fields) fields.append(el("span", "jvm-slot", `${field.name} ${field.descriptor}`));
        card.append(fields);
      } else {
        card.append(el("div", "jvm-muted", "JDK 类，字段元数据未纳入仓库模型"));
      }
      list.append(card);
    }
    heapSection.append(list);
  }
  main.append(heapSection);

  const metaSection = el("section", "jvm-trace-section");
  metaSection.append(el("div", "jvm-trace-section-title", `元空间 · ${classes.length} 个已加载类`));
  if (!classes.length) {
    metaSection.append(el("div", "jvm-muted", "当前步骤还没有类元数据进入元空间"));
  } else {
    const list = el("div", "jvm-meta-list");
    for (const item of classes) {
      const card = el("div", "jvm-trace-meta");
      if (step.class_name === item.name) card.classList.add("active");
      const head = el("div", "jvm-meta-head");
      head.append(el("code", "jvm-meta-name", jvmShortName(item.name)), el("span", "jvm-meta-step", `#${item.loaded_at}`));
      card.append(head);
      card.append(el("div", "jvm-meta-stats", `${fmt(item.methods)} 方法 · ${fmt(item.fields)} 字段 · ${fmtBytes(item.class_bytes)}`));
      if (item.class_file) card.append(el("div", "jvm-meta-file", item.class_file));
      list.append(card);
    }
    metaSection.append(list);
  }
  main.append(metaSection);
  layout.append(main);

  const timeline = el("aside", "jvm-trace-timeline");
  timeline.append(el("div", "jvm-trace-section-title", "状态变化时间线"));
  const timelineList = el("div", "jvm-timeline-list");
  for (const item of steps) {
    const button = el("button", "jvm-timeline-item");
    button.type = "button";
    if (item.seq === step.seq) button.classList.add("active");
    button.append(
      el("span", "jvm-timeline-seq", String(item.seq)),
      el("span", "jvm-timeline-kind", traceStepLabel(item.kind)),
      el("span", "jvm-timeline-text", item.method || item.class_name || item.detail),
    );
    button.title = item.detail;
    button.onclick = () => setJvmTraceStep(item.seq);
    timelineList.append(button);
  }
  timeline.append(timelineList);
  layout.append(timeline);
  boxChildren.push(layout);

  const notes = el("details", "jvm-trace-notes");
  notes.append(el("summary", "static-model-note", "推演边界与假设"));
  const noteList = el("ul", "");
  for (const note of trace.notes) noteList.append(el("li", "", note));
  notes.append(noteList);
  boxChildren.push(notes);

  box.replaceChildren(...boxChildren);
}

/* ---------- modules ---------- */

function renderModules() {
  const grid = $("#module-grid");
  const query = $("#module-search").value.trim().toLowerCase();
  const filtered = state.modules.filter((module) => {
    const haystack = `${module.name} ${module.evidence}`.toLowerCase();
    return haystack.includes(query);
  });
  $("#modules-count").textContent = state.modules.length
    ? `${filtered.length} / ${state.modules.length} 个模块`
    : "0 个模块";
  grid.replaceChildren();

  if (!filtered.length) {
    grid.append(el("div", "empty",
      state.modules.length ? "没有匹配的模块" : "当前仓库还没有提取到功能模块"));
    return;
  }

  for (const module of filtered) {
    const card = el("button", "module-card");
    card.type = "button";
    if (module.id === state.activeModuleId) card.classList.add("active");
    card.append(
      el("div", "module-name", module.name),
      el("div", "module-evidence", module.evidence || "项目根目录"),
      (() => {
        const stats = el("div", "module-stats");
        stats.append(
          (() => { const item = el("span", ""); item.append(el("b", "", fmt(module.files)), document.createTextNode(" 文件")); return item; })(),
          (() => { const item = el("span", ""); item.append(el("b", "", fmt(module.symbols)), document.createTextNode(" 符号")); return item; })()
        );
        return stats;
      })()
    );
    card.onclick = () => openModule(module.id);
    grid.append(card);
  }
}

async function openModule(id: number, silent = false) {
  if (!state.activeRepoId) return;
  state.activeModuleId = id;
  const panel = $("#module-detail");
  panel.hidden = false;
  if (!silent) {
    $("#detail-title").textContent = "加载模块…";
    $("#detail-evidence").textContent = "";
    $("#detail-stats").replaceChildren();
    $("#detail-tabs").replaceChildren();
    $("#detail-body").replaceChildren(el("div", "loading", "正在读取模块详情…"));
    panel.scrollIntoView({ behavior: "smooth", block: "start" });
  }
  try {
    const data = await api(
      `/api/repositories/${state.activeRepoId}/modules/${id}?page=1&page_size=50`
    );
    if (state.activeModuleId !== id) return;
    state.detail = data;
    state.symbolPage = 1;
    if (!["files", "symbols", "deps", "calls", "mechanisms", "changes"].includes(state.detailTab)) {
      state.detailTab = "files";
    }
    renderModuleDetail();
    renderModules();
  } catch (error) {
    $("#detail-body").replaceChildren(el("div", "error-box", error.message));
    toast(error.message, true);
  }
}

function renderModuleDetail() {
  const data = state.detail;
  if (!data) return;
  $("#detail-title").textContent = data.module.name;
  $("#detail-evidence").textContent = data.module.evidence
    ? `路径线索：${data.module.evidence}`
    : "根据文件路径归组";
  const stats = $("#detail-stats");
  stats.replaceChildren(
    badge(`${fmt(data.module.files)} 文件`, "blue"),
    badge(`${fmt(data.module.symbols)} 符号`),
    badge(`${fmt(data.files.length)} 个文件已加载`)
  );
  renderDetailTabs();
  renderDetailBody();
}

function renderDetailTabs() {
  const tabs = $("#detail-tabs");
  tabs.replaceChildren();
  const definitions = [
    ["files", "文件", state.detail.files.length],
    ["symbols", "符号", state.detail.symbols.total],
    ["deps", "依赖", state.detail.dependencies_out.length + state.detail.dependencies_in.length],
    ["calls", "调用", state.detail.calls.length],
    ["mechanisms", "机制", state.detail.mechanisms.length],
    ["changes", "变更", state.detail.changes.length],
  ];
  for (const [key, label, count] of definitions) {
    const tab = el("button", "tab", count ? `${label} ${fmt(count)}` : label);
    tab.type = "button";
    if (state.detailTab === key) tab.classList.add("active");
    tab.onclick = () => {
      state.detailTab = key;
      renderDetailTabs();
      renderDetailBody();
    };
    tabs.append(tab);
  }
}

function renderDetailBody() {
  const body = $("#detail-body");
  body.replaceChildren();
  if (!state.detail) return;

  if (state.detailTab === "files") {
    if (!state.detail.files.length) {
      body.append(el("div", "empty", "该模块没有已索引文件"));
      return;
    }
    const list = el("div", "row-list");
    for (const file of state.detail.files) {
      list.append(clickableRow(
        file.path,
        `${file.language} · ${fmt(file.lines)} 行`,
        "打开源码",
        () => openSource(file.path, 1)
      ));
    }
    body.append(section("模块文件", list));
    return;
  }

  if (state.detailTab === "symbols") {
    const page = state.detail.symbols;
    if (!page.items.length) {
      body.append(el("div", "empty", "当前模块没有解析到符号定义"));
      return;
    }
    const list = el("div", "row-list");
    for (const symbol of page.items) {
      const row = el("button", "symbol-row");
      row.type = "button";
      const kind = el("span", "symbol-kind", symbol.kind);
      const name = el("span", "symbol-name", symbol.name);
      const signature = el("span", "symbol-sig", symbol.signature || "");
      const location = el("span", "symbol-loc", `${symbol.file}:${symbol.line}`);
      row.append(kind, name, signature, location);
      row.title = symbol.signature || "";
      row.onclick = () => openSource(symbol.file, symbol.line);
      list.append(row);
    }
    body.append(section("符号定义", list));
    if (page.items.length < page.total) {
      const more = el("button", "btn load-more", `加载更多（已显示 ${page.items.length}/${fmt(page.total)}）`);
      more.onclick = loadMoreSymbols;
      body.append(more);
    }
    return;
  }

  if (state.detailTab === "deps") {
    body.append(dependencySection("出向依赖（本模块引用）", state.detail.dependencies_out));
    body.append(dependencySection("入向依赖（被引用）", state.detail.dependencies_in));
    return;
  }

  if (state.detailTab === "calls") {
    if (!state.detail.calls.length) {
      body.append(el("div", "empty", "没有识别到同文件函数调用"));
      return;
    }
    const list = el("div", "row-list");
    for (const call of state.detail.calls) {
      const row = el("div", "row");
      const main = el("div", "row-main");
      main.append(
        el("div", "row-title", `${call.caller} → ${call.callee}`),
        el("div", "row-meta", `${call.file}:${call.line} · ${call.certainty === "same_file_resolved" ? "同名已解析" : "推断"}`)
      );
      row.append(main);
      list.append(row);
    }
    body.append(section("调用边", list));
    return;
  }

  if (state.detailTab === "mechanisms") {
    if (!state.detail.mechanisms.length) {
      body.append(el("div", "empty", "暂无规则命中的机制线索；这不代表项目不存在相关机制"));
      return;
    }
    const list = el("div", "row-list");
    for (const mechanism of state.detail.mechanisms) {
      const row = el("div", "row");
      const main = el("div", "row-main");
      main.append(
        el("div", "row-title", `${mechanism.category} · 置信度 ${(mechanism.confidence * 100).toFixed(0)}%`),
        el("div", "row-meta row-code", `${mechanism.file}:${mechanism.line} · ${mechanism.evidence}`)
      );
      row.append(main);
      list.append(row);
    }
    body.append(section("机制线索", list));
    return;
  }

  if (state.detailTab === "changes") {
    if (!state.detail.changes.length) {
      body.append(el("div", "empty", "该模块还没有增量变更记录"));
      return;
    }
    body.append(changeList(state.detail.changes));
  }
}

function dependencySection(title: string, dependencies: any[]) {
  if (!dependencies.length) {
    return section(title, el("div", "empty", "暂无"));
  }
  const list = el("div", "row-list");
  for (const dependency of dependencies) {
    const row = el("div", "row");
    const main = el("div", "row-main");
    const tags = [];
    if (dependency.cyclic) tags.push("循环");
    if (!dependency.internal) tags.push("外部/未解析");
    const meta = `${dependency.file}:${dependency.line} · 置信度 ${(dependency.confidence * 100).toFixed(0)}%` +
      (tags.length ? ` · ${tags.join(" / ")}` : "");
    main.append(
      el("div", "row-title", `${dependency.from} → ${dependency.to}`),
      el("div", "row-meta row-code", meta)
    );
    row.append(main);
    list.append(row);
  }
  return section(title, list);
}

function section(title: string, content: HTMLElement) {
  const wrap = el("div", "detail-section");
  if (title) wrap.append(el("div", "detail-section-title", title));
  wrap.append(content);
  return wrap;
}

function clickableRow(title: string, meta: string, side: string, onClick: () => void) {
  const row = el("div", "row clickable");
  row.tabIndex = 0;
  row.setAttribute("role", "button");
  const main = el("div", "row-main");
  main.append(el("div", "row-title row-code", title));
  if (meta) main.append(el("div", "row-meta", meta));
  row.append(main);
  if (side) row.append(el("div", "row-side", side));
  row.onclick = onClick;
  row.onkeydown = (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onClick();
    }
  };
  return row;
}

async function loadMoreSymbols() {
  if (!state.activeRepoId || !state.activeModuleId) return;
  state.symbolPage += 1;
  try {
    const data = await api(
      `/api/repositories/${state.activeRepoId}/modules/${state.activeModuleId}` +
      `?page=${state.symbolPage}&page_size=50`
    );
    state.detail.symbols.items.push(...data.symbols.items);
    state.detail.symbols.page = data.symbols.page;
    state.detail.symbols.total = data.symbols.total;
    renderDetailTabs();
    renderDetailBody();
  } catch (error) {
    toast(error.message, true);
  }
}

/* ---------- changes ---------- */

async function loadChanges() {
  const id = state.activeRepoId;
  if (!id) return;
  try {
    const changes = await api(`/api/repositories/${id}/changes?limit=40`);
    if (state.activeRepoId !== id) return;
    state.changes = changes;
    renderChanges();
  } catch (error) {
    $("#change-list").replaceChildren(el("div", "error-box", `变更记录加载失败：${error.message}`));
  }
}

function renderChanges() {
  const box = $("#change-list");
  box.replaceChildren();
  const badgeNode = $("#live-badge");
  const watching = state.overview ? state.overview.watching : false;
  badgeNode.textContent = watching ? "监听中" : "未监听";
  badgeNode.className = `badge ${watching ? "green" : ""}`.trim();

  if (!state.changes.length) {
    box.append(el("div", "empty", "还没有增量变更；修改仓库文件或让 Agent 编辑后会出现在这里。"));
    return;
  }
  box.append(changeList(state.changes, true, openIndexChange));
}

function openIndexChange(change: any) {
  const path = String(change.path || "");
  if (!path) return;
  if (state.review?.files.some((file) => file.path === path)) {
    openReviewFile(path);
    return;
  }
  const symbols = [
    ...(change.symbols_added || []).map((name: string) => `+${name}`),
    ...(change.symbols_removed || []).map((name: string) => `-${name}`),
    ...(change.symbols_changed || []).map((name: string) => `~${name}`),
  ];
  openInfoPane({
    title: path,
    lines: [
      { label: "类型", value: kindLabel(change.kind) },
      { label: "模块", value: change.module || "未归类" },
      { label: "符号", value: symbols.join("、") },
      { label: "时间", value: change.created_at ? fmtTime(change.created_at) : "" },
    ],
    note: "索引流水只记录文件监听结果，没有保存变更前后的文件快照，因此这里不能伪造 diff。可从源码位置查看当前文件。",
    source: { path, line: 1 },
    filePath: path,
  }, "索引变更");
}

function changeList(changes: any[], withTime = false, onSelect?: (change: any) => void): HTMLElement {
  const list = el("div", "row-list");
  for (const change of changes) {
    const row = el("div", "row clickable");
    row.tabIndex = 0;
    const kind = el("div", `change-kind ${change.kind}`, kindLabel(change.kind));
    const main = el("div", "change-main");
    main.append(el("div", "change-path row-code", change.path));
    const pieces = [];
    if (change.module) pieces.push(change.module);
    if (change.symbols_added.length) pieces.push(`新增：${change.symbols_added.join("、")}`);
    if (change.symbols_removed.length) pieces.push(`删除：${change.symbols_removed.join("、")}`);
    if (change.symbols_changed.length) pieces.push(`签名变更：${change.symbols_changed.join("、")}`);
    if (!pieces.length) pieces.push("文件内容变化");
    main.append(el("div", "change-symbols", pieces.join(" · ")));
    row.append(kind, main);
    if (withTime) row.append(el("div", "change-time", fmtTime(change.created_at)));
    const select = () => onSelect ? onSelect(change) : openSource(change.path, 1);
    row.onclick = select;
    row.onkeydown = (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      select();
    };
    list.append(row);
  }
  return list;
}

function kindLabel(kind: string): string {
  return kind === "added" ? "新增" : kind === "deleted" ? "删除" : "修改";
}

/* ---------- git ---------- */

function renderGit(data: any) {
  const box = $("#contributors");
  box.replaceChildren();
  const git = data.git || { contributors: [], total_commits: 0, history_months: {}, error: null };

  if (!git.total_commits) {
    box.append(el("div", "muted", git.error || "没有可统计的提交历史"));
  } else {
    const table = el("table", "contrib-table");
    const head = el("thead", "");
    const headRow = el("tr", "");
    for (const label of ["开发者", "提交", "提交占比", "代码变更", "变更占比"]) {
      headRow.append(el("th", "", label));
    }
    head.append(headRow);
    const body = el("tbody", "");
    for (const contributor of git.contributors.slice(0, 20)) {
      const row = el("tr", "");
      row.append(
        el("td", "contrib-name", contributor.name || contributor.email),
        el("td", "", fmt(contributor.commits)),
        el("td", "share", `${Number(contributor.commit_share).toFixed(1)}%`),
        el("td", "", `+${fmt(contributor.additions)} / −${fmt(contributor.deletions)}`),
        el("td", "share", `${Number(contributor.change_share).toFixed(1)}%`)
      );
      body.append(row);
    }
    table.append(head, body);
    box.append(table);
  }

  const activity = $("#activity");
  activity.replaceChildren();
  const months = (Object.entries(git.history_months || {}) as [string, number][]).slice(-12);
  if (!months.length) {
    activity.append(el("div", "muted", "暂无提交活动"));
  } else {
    const max = Math.max(1, ...months.map((entry) => entry[1]));
    const timeline = el("div", "timeline");
    for (const [month, count] of months) {
      const column = el("div", "month-col");
      const bar = el("div", "month-bar");
      bar.style.height = `${Math.max(3, (count / max) * 90)}px`;
      bar.title = `${month}: ${count} 次提交`;
      column.append(bar, el("div", "month-label", month.slice(2)));
      timeline.append(column);
    }
    activity.append(timeline);
  }

  $("#git-note").textContent = git.total_commits
    ? `统计 ${fmt(git.total_commits)} 次提交 · Git log 最多读取 1,000 条 · 仅基于本地可见历史，未联系远端服务。`
    : (git.error || "非 Git 仓库，贡献分析不可用。");
}


/* ---------- project map / git ---------- */

async function loadGitMap() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  try {
    const filter = state.gitBranchFilter;
    const query = filter && filter.length
      ? `?branches=${encodeURIComponent(filter.join(","))}`
      : "";
    const map = await api<GitMap>(`/api/repositories/${repoId}/git-map${query}`);
    if (state.activeRepoId !== repoId) return;
    state.gitMap = map;
    renderCommitOptions();
    renderBranchFilter();
    renderGitMap();
    renderTodayCommits();
    updateRepoSwitcher();
    renderMapHeader(state.overview);
    void loadCommitSummaries(repoId);
  } catch (error: any) {
    if (state.activeRepoId !== repoId) return;
    $("#git-map").replaceChildren(el("div", "error-box", `Git 状态加载失败：${error.message}`));
    $("#today-commits").replaceChildren(el("div", "error-box", "今日提交加载失败。"));
    $("#git-state-badge").textContent = "读取失败";
    $("#git-state-badge").className = "badge red";
  }
}

async function loadCommitSummaries(repoId: number) {
  const map = state.gitMap;
  if (!map) return;
  const commits = [...map.today, ...map.commits].filter((commit, index, list) =>
    list.findIndex((item) => item.hash === commit.hash) === index
  ).slice(0, 40);
  if (!commits.length) return;
  try {
    const query = new URLSearchParams({ shas: commits.map((commit) => commit.hash).join(",") });
    const summaries = await api<DossierSummary[]>(`/api/repositories/${repoId}/dossier/summaries?${query}`);
    if (state.activeRepoId !== repoId) return;
    const next: Record<string, DossierSummary> = {};
    for (const summary of summaries) next[summary.sha] = summary;
    state.commitSummaries = next;
    state.commitSummariesRepo = repoId;
    renderCommitOptions();
    renderGitMap();
    renderTodayCommits();
  } catch {
    // 摘要只是列表增强；失败时保留“待分析”，不阻塞提交列表。
  }
}

function commitSummary(sha: string): DossierSummary | null {
  return state.commitSummaries[sha] || null;
}

function commitSummaryText(summary: DossierSummary | null): string {
  if (!summary) return "待分析";
  if (!summary.cached) return "待分析";
  return `${summary.time_complexity} · ${summary.changed_methods} 方法`;
}

function appendCommitSummaryBadges(
  parent: HTMLElement,
  sha: string,
  includeRisk = true,
  includePending = true,
) {
  const summary = commitSummary(sha);
  if (!summary) return;
  if (!summary.cached) {
    if (includePending) parent.append(badge("待分析", "amber"));
    return;
  }
  parent.append(badge(summary.time_complexity, reviewComplexityTone(summary.time_complexity)));
  if (includeRisk && summary.high_risks) parent.append(badge(`高风险 ${summary.high_risks}`, "red"));
  else if (includeRisk && summary.medium_risks) parent.append(badge(`中风险 ${summary.medium_risks}`, "amber"));
}

function gitBranchNames(): string[] {
  const refs = state.gitMap?.refs || [];
  const seen = new Set<string>();
  return refs
    .filter((ref) => !ref.name.startsWith("HEAD"))
    .sort((left, right) => {
      const local = Number(left.remote) - Number(right.remote);
      if (local) return local;
      const head = Number(right.head) - Number(left.head);
      if (head) return head;
      return left.name.localeCompare(right.name);
    })
    .map((ref) => ref.name)
    .filter((name) => {
      if (seen.has(name)) return false;
      seen.add(name);
      return true;
    });
}

async function setGitBranchFilter(next: string[] | null) {
  const all = gitBranchNames();
  const unique = next ? [...new Set(next)].filter((name) => all.includes(name)) : [];
  state.gitBranchFilter = unique.length && unique.length < all.length ? unique : null;
  state.commitDetail = null;
  await loadGitMap();
  if (state.reviewSource !== "commit") return;
  renderCommitOptions();
  const commits = state.gitMap?.commits || [];
  if (state.reviewCommitSha && !commits.some((commit) => commit.hash === state.reviewCommitSha)) {
    state.reviewCommitSha = commits[0]?.hash || null;
  }
  if (state.reviewCommitSha) await loadCommitReview(state.reviewCommitSha);
}

function renderBranchFilter() {
  const details = $("#git-branch-filter") as HTMLDetailsElement | null;
  const box = $("#branch-filter-options");
  const label = $("#branch-filter-label");
  if (!details || !box || !label) return;
  const branches = gitBranchNames();
  const selected = state.gitBranchFilter;
  const signature = `${branches.join("|")}::${(selected || []).join("|")}`;
  label.textContent = selected ? `${selected.length} / ${branches.length} 个分支` : "全部分支";
  label.title = selected ? selected.join("\n") : "展示所有本地和远端分支";
  if (signature === state.branchFilterKey) return;
  state.branchFilterKey = signature;
  const wasOpen = details.open;
  box.replaceChildren();
  const all = el("button", "branch-filter-all", "全部分支");
  all.type = "button";
  all.classList.toggle("active", !selected);
  all.onclick = () => {
    void setGitBranchFilter(null);
  };
  box.append(all);
  if (!branches.length) {
    box.append(el("div", "branch-filter-empty", "没有可读取的本地或远端分支"));
  }
  const current = new Set(selected || branches);
  for (const name of branches) {
    const ref = state.gitMap?.refs.find((item) => item.name === name);
    const row = document.createElement("label");
    row.className = "branch-filter-row";
    const check = document.createElement("input");
    check.type = "checkbox";
    check.checked = current.has(name);
    check.onchange = () => {
      const next = new Set(current);
      if (check.checked) next.add(name);
      else next.delete(name);
      if (!next.size) {
        check.checked = true;
        return;
      }
      void setGitBranchFilter([...next]);
    };
    const text = el("span", "branch-filter-name", name);
    const meta = el("span", "branch-filter-meta", ref?.remote ? "远端" : ref?.head ? "当前" : "本地");
    const only = el("button", "branch-filter-only", "仅此");
    only.type = "button";
    only.title = `只展示 ${name} 分支`;
    only.onclick = (event) => {
      event.preventDefault();
      event.stopPropagation();
      void setGitBranchFilter([name]);
    };
    row.append(check, text, meta, only);
    box.append(row);
  }
  details.open = wasOpen;
}

function gitRefLabel(name: string): string {
  if (name === "HEAD") return "HEAD";
  if (name.startsWith("origin/")) return name.slice("origin/".length);
  return name;
}

function gitLaneLayout(commits: GitCommitInfo[]): { lanes: number[]; width: number } {
  const active: Array<string | null> = [];
  const lanes: number[] = [];
  for (const commit of commits) {
    let lane = active.indexOf(commit.hash);
    if (lane < 0) {
      lane = active.findIndex((item) => item === null);
      if (lane < 0) {
        lane = active.length;
        active.push(null);
      }
    }
    lanes.push(lane);
    for (let index = 0; index < active.length; index += 1) {
      if (index !== lane && active[index] === commit.hash) active[index] = null;
    }
    active[lane] = commit.parents[0] || null;
    for (const parent of commit.parents.slice(1)) {
      if (!active.includes(parent)) {
        const free = active.findIndex((item) => item === null);
        if (free >= 0) active[free] = parent;
        else active.push(parent);
      }
    }
    while (active.length > 1 && active[active.length - 1] === null) active.pop();
  }
  return { lanes, width: Math.max(1, active.length) };
}

function renderGitMap() {
  const map = state.gitMap;
  const box = $("#git-map");
  if (!map || !box) return;
  if (map.error) {
    box.replaceChildren(el("div", "error-box", map.error));
    $("#git-state-badge").textContent = "不可用";
    return;
  }
  $("#git-state-badge").textContent = map.clean ? "工作区干净" : `${map.staged + map.unstaged + map.untracked} 个未提交`;
  $("#git-state-badge").className = `badge ${map.clean ? "green" : "amber"}`;
  box.replaceChildren();

  const headRow = el("div", "git-status-row");
  const branch = el("div", "git-branch-main");
  branch.append(el("span", "git-branch-dot"), el("code", "", map.branch));
  if (map.detached) branch.append(badge("detached", "amber"));
  headRow.append(branch);
  if (map.upstream) {
    headRow.append(el("span", "git-upstream", `↗ ${map.upstream}`));
    headRow.append(badge(`↑ ${map.ahead}`, map.ahead ? "blue" : ""));
    headRow.append(badge(`↓ ${map.behind}`, map.behind ? "amber" : ""));
  } else {
    headRow.append(el("span", "git-upstream", "没有上游分支"));
  }
  if (!map.clean) {
    headRow.append(el("span", "git-dirty", [map.staged ? `暂存 ${map.staged}` : "", map.unstaged ? `未暂存 ${map.unstaged}` : "", map.untracked ? `未跟踪 ${map.untracked}` : ""].filter(Boolean).join(" · ")));
  }
  box.append(headRow);

  if (!map.commits.length) {
    box.append(el("div", "empty", "仓库还没有提交；创建第一个提交后这里会出现分支图。"));
    return;
  }
  const commits = map.commits.slice(0, 70);
  const layout = gitLaneLayout(commits);
  const rowHeight = 44;
  const laneWidth = 22;
  const graphWidth = Math.max(46, layout.width * laneWidth + 24);
  const graphHeight = commits.length * rowHeight;
  const wrap = el("div", "git-graph");
  const svgNS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(svgNS, "svg");
  svg.setAttribute("class", "git-graph-svg");
  svg.setAttribute("width", String(graphWidth));
  svg.setAttribute("height", String(graphHeight));
  svg.setAttribute("viewBox", `0 0 ${graphWidth} ${graphHeight}`);
  svg.setAttribute("aria-hidden", "true");
  const colors = ["#0f766e", "#175cd3", "#b54708", "#7c3aed", "#be123c", "#0e7490"];
  const positions = new Map<string, { x: number; y: number }>();
  commits.forEach((commit, index) => {
    positions.set(commit.hash, { x: layout.lanes[index] * laneWidth + 14, y: index * rowHeight + rowHeight / 2 });
  });
  commits.forEach((commit, index) => {
    const from = positions.get(commit.hash);
    if (!from) return;
    for (const parent of commit.parents) {
      const to = positions.get(parent);
      if (!to || to.y <= from.y) continue;
      const path = document.createElementNS(svgNS, "path");
      const color = colors[layout.lanes[index] % colors.length];
      path.setAttribute("d", `M ${from.x} ${from.y} C ${from.x} ${from.y + 16}, ${to.x} ${to.y - 16}, ${to.x} ${to.y}`);
      path.setAttribute("fill", "none");
      path.setAttribute("stroke", color);
      path.setAttribute("stroke-width", "1.8");
      path.setAttribute("stroke-linecap", "round");
      path.setAttribute("opacity", "0.8");
      svg.append(path);
    }
  });
  commits.forEach((commit, index) => {
    const point = positions.get(commit.hash);
    if (!point) return;
    if (commit.is_today) {
      const halo = document.createElementNS(svgNS, "circle");
      halo.setAttribute("cx", String(point.x));
      halo.setAttribute("cy", String(point.y));
      halo.setAttribute("r", "7");
      halo.setAttribute("fill", "#14b8a6");
      halo.setAttribute("opacity", "0.16");
      svg.append(halo);
    }
    const circle = document.createElementNS(svgNS, "circle");
    circle.setAttribute("cx", String(point.x));
    circle.setAttribute("cy", String(point.y));
    circle.setAttribute("r", commit.is_head ? "5.2" : "4");
    circle.setAttribute("fill", commit.is_head ? "#0b1220" : colors[layout.lanes[index] % colors.length]);
    circle.setAttribute("stroke", "#ffffff");
    circle.setAttribute("stroke-width", "1.6");
    svg.append(circle);
    if (commit.parents.length > 1) {
      const merge = document.createElementNS(svgNS, "circle");
      merge.setAttribute("cx", String(point.x));
      merge.setAttribute("cy", String(point.y));
      merge.setAttribute("r", "2");
      merge.setAttribute("fill", "#ffffff");
      svg.append(merge);
    }
  });
  wrap.append(svg);

  const rows = el("div", "git-rows");
  commits.forEach((commit) => {
    const row = el("button", "git-row");
    row.type = "button";
    row.style.paddingLeft = `${graphWidth + 8}px`;
    // 行背景从文字区开始，保留左侧分支图槽位透明，避免 hover 时盖住 SVG 线。
    row.style.setProperty("--git-gutter", `${graphWidth + 8}px`);
    row.classList.toggle("is-today", commit.is_today);
    row.classList.toggle("is-head", commit.is_head);
    row.classList.toggle("is-selected", state.commitDetail === commit.hash);
    row.title = `${commit.subject}\n${commit.author} · ${fmtTime(commit.time)}`;
    const main = el("span", "git-row-main");
    main.append(el("code", "git-hash", commit.short), el("span", "git-subject", commit.subject));
    const meta = el("span", "git-row-meta");
    if (commit.refs.length) {
      for (const ref of commit.refs.slice(0, 4)) {
        meta.append(el("span", `git-ref ${ref === "HEAD" || ref.endsWith("/" + map.branch) ? "is-current" : ""}`, gitRefLabel(ref)));
      }
    }
    appendCommitSummaryBadges(meta, commit.hash);
    meta.append(el("span", "git-author", commit.author), el("span", "git-time", fmtTime(commit.time)));
    if (commit.additions || commit.deletions) meta.append(el("span", "git-changes", `+${fmt(commit.additions)} −${fmt(commit.deletions)}`));
    row.append(main, meta);
    row.onclick = () => {
      state.commitDetail = state.commitDetail === commit.hash ? null : commit.hash;
      renderGitMap();
      renderCommitDetail();
    };
    rows.append(row);
  });
  wrap.append(rows);
  box.append(wrap);
  if (commits.length < map.commits.length) {
    box.append(el("div", "git-graph-note", `显示最近 ${commits.length} 条提交；今日提交在上方单独列出。`));
  }
  const detail = $("#commit-detail");
  if (detail) {
    detail.hidden = !state.commitDetail;
    if (state.commitDetail) renderCommitDetail();
  }
}

async function openCommitReview(sha: string) {
  showView("changes");
  state.reviewSource = "commit";
  state.reviewCommitSha = sha;
  setReviewTabs("commit");
  await loadCommitReview(sha);
}

function renderCommitDetail() {
  const box = $("#commit-detail");
  if (!box) return;
  const map = state.gitMap;
  if (!map || !state.commitDetail) {
    box.hidden = true;
    box.replaceChildren();
    return;
  }
  const commit = [...map.today, ...map.commits].find((item) => item.hash === state.commitDetail);
  if (!commit) {
    box.hidden = true;
    return;
  }
  box.hidden = false;
  box.replaceChildren();
  const head = el("div", "commit-detail-head");
  const title = el("div", "");
  title.append(el("b", "", commit.subject));
  head.append(title, el("button", "btn btn-small", "关闭"));
  (head.lastElementChild as HTMLElement).onclick = () => {
    state.commitDetail = null;
    renderGitMap();
    renderCommitDetail();
  };
  box.append(head);
  const meta = el("div", "commit-detail-meta");
  meta.append(
    el("code", "", commit.short),
    el("span", "", `${commit.author} <${commit.email}>`),
    el("span", "", fmtTime(commit.time)),
    el("span", "git-changes", `+${fmt(commit.additions)} −${fmt(commit.deletions)}`),
  );
  box.append(meta);
  const summary = commitSummary(commit.hash);
  const metricRow = el("div", "commit-detail-metrics");
  if (!summary || !summary.cached) {
    metricRow.append(badge("性能待分析", "amber"), el("span", "", "选择该提交后生成复杂度与风险摘要"));
  } else {
    metricRow.append(
      badge(summary.time_complexity, reviewComplexityTone(summary.time_complexity)),
      el("span", "", `${summary.changed_methods} 个改动方法 · ${summary.tests} 个关联测试 · 覆盖 ${summary.coverage}`),
    );
    if (summary.high_risks) metricRow.append(badge(`高风险 ${summary.high_risks}`, "red"));
    if (summary.medium_risks) metricRow.append(badge(`中风险 ${summary.medium_risks}`, "amber"));
  }
  const open = el("button", "btn btn-small", "查看完整审阅");
  open.type = "button";
  open.onclick = () => void openCommitReview(commit.hash);
  metricRow.append(open);
  box.append(metricRow);
  if (!commit.files.length) {
    box.append(el("div", "muted", "没有读取到文件统计；提交可能为空或超出统计范围。"));
    return;
  }
  const list = el("div", "commit-files");
  for (const file of commit.files) {
    const row = el("button", "commit-file");
    row.type = "button";
    row.append(
      el("code", "", file.path),
      el("span", "git-changes", `+${fmt(file.additions)} −${fmt(file.deletions)}`),
    );
    row.onclick = () => openSource(file.path, 1);
    list.append(row);
  }
  box.append(list);
}

function renderTodayCommits() {
  const box = $("#today-commits");
  const map = state.gitMap;
  if (!box) return;
  if (!map || map.error) {
    $("#today-count").textContent = "—";
    box.replaceChildren(el("div", "empty", "无法读取 Git 提交。"));
    return;
  }
  $("#today-count").textContent = `${map.today.length} 个提交`;
  box.replaceChildren();
  if (!map.today.length) {
    box.append(el("div", "empty", "今天还没有提交。"));
    return;
  }
  for (const commit of map.today) {
    const details = el("details", "today-commit");
    details.open = map.today.length <= 3;
    const summary = el("summary", "today-commit-summary");
    const time = el("span", "today-commit-time", fmtTime(commit.time));
    const main = el("span", "today-commit-main");
    main.append(el("b", "", commit.subject), el("small", "", `${commit.author} · ${commit.short}`));
    const stats = el("span", "today-commit-stats");
    if (commit.refs.length) stats.append(badge(gitRefLabel(commit.refs[0]), "blue"));
    appendCommitSummaryBadges(stats, commit.hash, false, false);
    stats.append(el("span", "git-changes", `+${fmt(commit.additions)} −${fmt(commit.deletions)}`));
    summary.append(time, main, stats);
    details.append(summary);
    const actions = el("div", "today-commit-actions");
    const open = el("button", "btn btn-compact", "查看 AST/CFG 与图文报告");
    open.type = "button";
    open.onclick = (event) => {
      event.preventDefault();
      void openCommitReview(commit.hash);
    };
    actions.append(open);
    details.append(actions);
    const files = el("div", "today-files");
    if (!commit.files.length) files.append(el("div", "muted", "没有文件统计。"));
    for (const file of commit.files.slice(0, 20)) {
      const row = el("button", "today-file");
      row.type = "button";
      row.append(el("code", "", file.path), el("span", "git-changes", `+${fmt(file.additions)} −${fmt(file.deletions)}`));
      row.onclick = (event) => {
        event.preventDefault();
        state.commitDetail = commit.hash;
        renderGitMap();
        renderCommitDetail();
      };
      files.append(row);
    }
    if (commit.files.length > 20) files.append(el("div", "muted", `还有 ${commit.files.length - 20} 个文件`));
    details.append(files);
    box.append(details);
  }
}

function renderMapHeader(data: any) {
  if (!data) return;
  const title = $("#map-title");
  if (title) title.textContent = "项目地图";
  const summary = $("#map-summary");
  if (summary) summary.textContent = `${data.repo.name} · ${data.repo.path} · ${fmt(data.files)} 个文件 · ${fmt(data.lines)} 行代码 · ${fmt((data.modules || []).length)} 个代码模块`;
  const branch = $("#map-branch");
  if (branch) {
    const map = state.gitMap;
    branch.textContent = map ? `分支 ${map.branch}` : "分支 —";
  }
  updateRepoSwitcher();
}

function updateRepoSwitcher() {
  const repo = state.repos.find((item) => item.id === state.activeRepoId);
  const name = $("#current-repo-name");
  const meta = $("#current-repo-meta");
  if (name) name.textContent = repo ? repo.name : "选择仓库";
  const map = state.gitMap;
  if (meta) {
    meta.textContent = repo
      ? `${map ? map.branch : "分支读取中"}${map?.upstream ? ` · ${map.upstream}` : ""}`
      : "本机 · 本地索引";
  }
  const branch = $("#topbar-branch");
  if (branch) {
    branch.textContent = repo ? `分支 ${map ? map.branch : "…"}` : "分支 —";
    branch.classList.toggle("is-detached", Boolean(map?.detached));
  }
  const upstream = $("#topbar-upstream");
  if (upstream) {
    if (!map?.upstream) upstream.textContent = "未关联上游";
    else upstream.textContent = `${map.upstream} · ↑${map.ahead} ↓${map.behind}`;
    upstream.classList.toggle("is-dirty", Boolean(map && !map.clean));
  }
  const menu = $("#repo-menu-list");
  if (menu) {
    menu.replaceChildren();
    const ordered = [...state.repos].sort((left, right) => Number(right.id === state.activeRepoId) - Number(left.id === state.activeRepoId));
    for (const item of ordered) {
      const button = el("button", "repo-menu-item");
      button.type = "button";
      button.classList.toggle("active", item.id === state.activeRepoId);
      button.append(el("span", "repo-menu-name", item.name), el("span", "repo-menu-path", item.path));
      if (item.id === state.activeRepoId) button.append(badge("当前", "green"));
      button.onclick = () => {
        closeRepoMenu();
        if (item.id !== state.activeRepoId) void openRepo(item.id);
      };
      menu.append(button);
    }
    if (!state.repos.length) menu.append(el("div", "empty", "还没有登记仓库。"));
  }
}

function closeRepoMenu() {
  $("#repo-menu")?.setAttribute("hidden", "");
  $("#repo-switcher-btn")?.setAttribute("aria-expanded", "false");
}

function renderMapModules() {
  const box = $("#map-modules");
  if (!box) return;
  const catalog = state.catalog;
  if (!catalog) {
    box.replaceChildren(el("div", "loading", "正在归纳功能模块…"));
    return;
  }
  box.replaceChildren();
  const modules = catalog.modules.filter((module) => module.category === "business");
  const pool = modules.length ? modules : catalog.modules;
  if (!pool.length) {
    box.append(el("div", "empty", "没有识别到业务入口；可以在功能链路查看技术入口。"));
    return;
  }
  const max = Math.max(1, ...pool.map((module) => module.entries));
  const list = el("div", "map-module-list");
  for (const module of [...pool].sort((a, b) => b.entries - a.entries).slice(0, 9)) {
    const row = el("button", "map-module-row");
    row.type = "button";
    const label = el("span", "map-module-label");
    label.append(el("b", "", module.name));
    if (module.technical_name && module.technical_name !== module.name) label.append(el("small", "", module.technical_name));
    const count = el("span", "map-module-count", `${module.entries} 入口`);
    const track = el("span", "map-module-track");
    const fill = el("span", "map-module-fill");
    fill.style.width = `${Math.max(4, (module.entries / max) * 100)}%`;
    track.append(fill);
    row.append(label, track, count);
    row.onclick = () => {
      void openFeature(module.id).then(() => showView("catalog"));
    };
    list.append(row);
  }
  box.append(list);
  if (pool.length > 9) box.append(el("div", "map-more", `还有 ${pool.length - 9} 个功能`));
}

function renderMapRuntime() {
  const box = $("#map-runtime");
  if (!box) return;
  const view = state.runtime;
  if (!view) {
    box.replaceChildren(el("div", "loading", "正在读取运行时装配…"));
    return;
  }
  box.replaceChildren();
  const active = view.middlewares.filter((item) => item.status === "in_use");
  const used = active.length ? active : view.middlewares.filter((item) => item.status !== "absent");
  if (used.length) {
    const list = el("div", "map-mw-list");
    for (const item of used.slice(0, 5)) {
      const row = el("button", "map-mw-row");
      row.type = "button";
      row.append(
        el("span", "map-mw-name", item.name),
        el("span", "map-mw-kind", item.kind),
        badge(item.status === "in_use" ? "使用中" : "仅配置", item.status === "in_use" ? "green" : "amber"),
      );
      row.onclick = () => showView("runtime");
      list.append(row);
    }
    box.append(list);
  } else {
    box.append(el("div", "empty", "没有识别到中间件使用。"));
  }
  const config = el("div", "map-config-summary");
  const nacos = view.groups.filter((group) => group.prefix.toLowerCase().includes("nacos")).length;
  config.append(
    el("span", "", `${fmt(view.summary.config_files)} 个配置文件`),
    el("span", "", `${fmt(view.summary.config_keys)} 个配置键`),
    el("span", "", `Nacos ${nacos ? `${nacos} 组` : "未发现"}`),
    el("span", "", `${fmt(view.summary.apps)} 个启动类`),
  );
  box.append(config);
}

/* ---------- realtime ---------- */

function connectWS() {
  if (state.ws && (state.ws.readyState === WebSocket.OPEN || state.ws.readyState === WebSocket.CONNECTING)) {
    return;
  }
  const protocol = location.protocol === "https:" ? "wss" : "ws";
  const socket = new WebSocket(`${protocol}://${location.host}/api/ws`);
  state.ws = socket;

  socket.onopen = () => {
    setLive(true, "实时同步 · 索引监听");
    if (state.review && !state.review.session && isReviewView()) renderReview();
    // 断线期间可能错过事件；恢复连接后按当前视图补一次对账。
    if (state.overview) scheduleRealtimeRefresh(100);
  };
  socket.onclose = () => {
    setLive(false, "实时连接断开，重试中");
    state.ws = null;
    setTimeout(connectWS, 2000);
  };
  socket.onerror = () => {};
  socket.onmessage = (event) => {
    try {
      handleEvent(JSON.parse(event.data));
    } catch {
      /* ignore malformed events */
    }
  };
}

function isReviewView(): boolean {
  return ["review", "changes", "impact"].includes(document.body.dataset.view || "");
}

function handleEvent(event: any) {
  if (event.type === "hello") {
    setLive(true, "实时同步 · 索引监听");
    return;
  }
  if (event.type === "review_ready" && event.repository_id === state.activeRepoId) {
    if (isReviewView()) scheduleRealtimeRefresh(80);
    return;
  }
  if (event.type === "dsh_event" && document.querySelector("#dsh-setup.view-panel.active")) {
    void loadAgentSetup();
  }
  if (!event.repository_id || event.repository_id !== state.activeRepoId) return;

  if (event.type === "scan_started") {
    state.lastLiveAt = Date.now();
    setLive(true, "检测到变更 · 同步中");
    setScanning(true);
    setScanStatus(event.kind === "full" ? "开始全量扫描…" : "检测到变更，正在增量更新索引…");
    return;
  }
  if (event.type === "dsh_event" && event.event) {
    if (event.event.repository_id !== state.activeRepoId) return;
    state.dshLastAt = event.event.created_at;
    state.lastLiveAt = Date.now();
    scheduleDshReload();
    return;
  }
  if (event.type === "progress") {
    const kind = event.kind === "full" ? "全量" : "增量";
    setScanStatus(`${kind}扫描：已处理 ${fmt(event.files_processed)} 个文件`);
    return;
  }
  if (event.type === "scan_completed") {
    state.lastLiveAt = Date.now();
    setLive(true, "同步中 · 索引监听");
    setScanning(false);
    const kind = event.kind === "full" ? "全量" : "增量";
    setScanStatus(
      `${kind}扫描完成：${fmt(event.files)} 文件 · ${fmt(event.lines)} 行` +
      ` · 变更 ${fmt(event.changed_files)} 个 · ${fmtDuration(event.duration_ms)}`
    );
    scheduleRealtimeRefresh(200);
    loadRepos();
    return;
  }
  if (event.type === "files_changed") {
    state.lastLiveAt = Date.now();
    setLive(true, "检测到变更 · 同步中");
    setScanStatus("检测到工作区变更，正在同步当前视图…");
    markReviewSyncing();
    scheduleRealtimeRefresh(300);
    return;
  }
  if (event.type === "error") {
    setScanning(false);
    setLive(true, "实时同步 · 索引监听");
    setScanStatus(`更新失败：${event.message}`);
    toast(event.message, true);
  }
}

function scheduleRealtimeRefresh(delay: number) {
  clearTimeout(state.refreshTimer);
  state.refreshTimer = window.setTimeout(() => {
    state.refreshTimer = null;
    void refreshActiveView();
  }, delay);
}

async function refreshActiveView() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  const view = document.body.dataset.view || "project-map";
  try {
    switch (view) {
      case "project-map":
        await refreshMapLive();
        break;
      case "features":
      case "catalog":
        await refreshCatalogLive();
        break;
      case "chains":
        await refreshChainsLive();
        break;
      case "review":
      case "changes":
      case "impact":
        await refreshReviewLive();
        break;
      case "structure":
      case "runtime":
        await loadRuntime();
        break;
      case "database":
        await loadTables();
        break;
      case "jvm":
        if (state.jvmMode === "tree") await loadJvmTree(false);
        else await loadJvm(true);
        break;
      case "config":
        await loadRuntime();
        break;
      case "dsh-setup":
        await loadAgentSetup();
        break;
      case "repos":
        await loadRepos();
        break;
      default:
        break;
    }
  } catch (error: any) {
    console.warn("realtime refresh failed", error);
    setScanStatus(`实时刷新失败：${error?.message || error}`);
  } finally {
    if (state.liveConnected) setLive(true, "实时同步 · 索引监听");
    const scanStatus = $("#scan-status")?.textContent || "";
    if (scanStatus.includes("正在同步") || scanStatus.includes("检测到工作区变更")) {
      setScanStatus("实时同步完成 · 索引已更新");
    }
  }
}

function markReviewSyncing() {
  if (!isReviewView() || !state.review?.session) return;
  const sub = $("#review-sub");
  if (sub) sub.textContent = "文件监听 · 正在同步最新工作区…";
}

async function refreshMapLive() {
  const repoId = state.activeRepoId;
  if (!repoId) return;
  const data = await api(`/api/repositories/${repoId}/overview`);
  if (state.activeRepoId !== repoId) return;
  state.overview = data;
  state.modules = data.modules || [];
  renderRepoHead(data);
  renderMetrics(data);
  renderLanguages(data.languages || {});
  renderConfigs(data.configs || [], data.dirs || []);
  renderModules();
  renderGit(data);
  renderMapHeader(data);
  await Promise.all([loadGitMap(), loadCatalog(true), loadRuntime()]);
}

function captureScroll(selector: string): { node: HTMLElement | null; top: number } {
  const node = document.querySelector<HTMLElement>(selector);
  return { node, top: node?.scrollTop || 0 };
}

function restoreScroll(saved: { node: HTMLElement | null; top: number }) {
  if (saved.node) saved.node.scrollTop = saved.top;
}

async function refreshCatalogLive() {
  const saved = captureScroll("#catalog-list");
  await loadCatalog(true);
  if (state.activeFeature) await loadFeature(state.activeFeature, true);
  restoreScroll(saved);
}

async function refreshChainsLive() {
  const saved = captureScroll("#entry-list");
  await loadEntries();
  if (state.activeEntryId && !state.chain) await loadChain(state.activeEntryId, true);
  restoreScroll(saved);
}

async function refreshReviewLive() {
  // 先拿文件差异（毫秒级），再在后台补全入口/流程图，避免每次写文件都等完整分析。
  await loadReview(true);
  await loadDshFeed();
  await loadReview();
  if (document.body.dataset.view === "impact") await loadImpact();
}

function scheduleDshReload() {
  if (!isReviewView()) return;
  if (dshReloadTimer) window.clearTimeout(dshReloadTimer);
  dshReloadTimer = window.setTimeout(() => {
    dshReloadTimer = null;
    scheduleRealtimeRefresh(80);
  }, 500);
}

/* ---------- source viewer ---------- */

function renderSourceExcerpt(excerpt: string, target: number) {
  const body = $("#source-body");
  body.replaceChildren();
  let targetLine: HTMLElement | null = null;
  for (const raw of excerpt.split("\n")) {
    const line = el("span", "source-line");
    const match = raw.match(/^\s*(\d+)\s{2}/);
    if (match && Number(match[1]) === target) {
      line.classList.add("is-target");
      targetLine = line;
    }
    line.textContent = raw || " ";
    body.append(line);
  }
  requestAnimationFrame(() => {
    if (!targetLine) return;
    const wrap = $("#source-context-wrap");
    const offset = targetLine.offsetTop - (wrap?.clientHeight || 0) / 2;
    if (wrap) wrap.scrollTop = Math.max(0, offset);
  });
}

function setSourceContextExpanded(expanded: boolean) {
  const wrap = $("#source-context-wrap");
  const button = $("#source-context-toggle");
  if (!wrap || !button) return;
  wrap.hidden = !expanded;
  button.textContent = expanded ? "折叠上下文" : "展开上下文";
  button.setAttribute("aria-expanded", String(expanded));
}

async function openSource(path: string, line = 1, repoId = state.activeRepoId) {
  if (!repoId) return;
  const modal = $("#source-modal");
  modal.classList.add("open");
  setSourceContextExpanded(true);
  $("#source-title").textContent = path;
  $("#source-meta").textContent = `定位到第 ${line} 行，正在读取本地文件…`;
  $("#source-body").textContent = "";
  try {
    const query = new URLSearchParams({ path, line: String(line) });
    const data = await api(`/api/repositories/${repoId}/source?${query}`);
    $("#source-meta").textContent = `${data.path} · 第 ${data.line} 行附近 · 共 ${fmt(data.total_lines)} 行`;
    renderSourceExcerpt(data.excerpt, data.line);
  } catch (error) {
    $("#source-meta").textContent = error.message;
  }
}

function closeSource() {
  $("#source-modal").classList.remove("open");
}

function syncFlowRail() {
  $("#flow-layout")?.classList.toggle("is-rail-collapsed", state.chainRailCollapsed);
  const close = $("#entry-rail-toggle");
  if (close) {
    close.textContent = "收起";
    close.title = "收起入口列表";
    close.setAttribute("aria-expanded", String(!state.chainRailCollapsed));
  }
  const switcher = $("#entry-switcher");
  if (switcher) {
    switcher.textContent = state.chainRailCollapsed ? "切换入口" : "收起入口";
    switcher.setAttribute("aria-expanded", String(!state.chainRailCollapsed));
  }
}

function toggleEntryRail() {
  state.chainRailCollapsed = !state.chainRailCollapsed;
  syncFlowRail();
  if (!state.chainRailCollapsed) {
    requestAnimationFrame(() => $("#entry-search")?.focus({ preventScroll: true }));
  }
}

/* ---------- actions ---------- */

async function rescanActive() {
  if (!state.activeRepoId) return;
  try {
    await api(`/api/repositories/${state.activeRepoId}/scan`, { method: "POST" });
    setScanning(true);
    setScanStatus("已请求全量扫描，等待进度…");
  } catch (error) {
    toast(error.message, true);
  }
}

async function deleteActive() {
  if (!state.activeRepoId) return;
  const repo = state.repos.find((item) => item.id === state.activeRepoId);
  const name = repo ? repo.name : "该仓库";
  if (!window.confirm(`确认移除「${name}」的索引登记？不会删除仓库文件。`)) return;
  try {
    await api(`/api/repositories/${state.activeRepoId}`, { method: "DELETE" });
    localStorage.removeItem("codeinfo.activeRepo");
    state.activeRepoId = null;
    state.activeModuleId = null;
    $("#results").hidden = true;
    showView("overview");
    toast("已移除仓库登记");
    await loadRepos();
  } catch (error) {
    toast(error.message, true);
  }
}

/* ---------- init ---------- */

async function init() {
  setupAppViews();
  bindReview();
  $("#repo-switcher-btn")?.addEventListener("click", () => {
    const menu = $("#repo-menu");
    const open = menu?.hasAttribute("hidden");
    if (open) menu?.removeAttribute("hidden");
    else menu?.setAttribute("hidden", "");
    $("#repo-switcher-btn")?.setAttribute("aria-expanded", String(Boolean(open)));
  });
  $("#repo-manage-open")?.addEventListener("click", () => {
    closeRepoMenu();
    showView("repos");
  });
  $("#repo-add-open")?.addEventListener("click", () => {
    closeRepoMenu();
    showView("repos");
    $("#repos")?.scrollIntoView({ behavior: "smooth", block: "start" });
  });
  $("#sidebar-manage")?.addEventListener("click", () => showView("repos"));
  $("#sidebar-settings")?.addEventListener("click", () => showView("dsh-setup"));
  document.addEventListener("click", (event) => {
    if (!$("#repo-switcher")?.contains(event.target as Node)) closeRepoMenu();
    const branchFilter = document.getElementById("git-branch-filter") as HTMLDetailsElement | null;
    if (branchFilter?.open && !branchFilter.contains(event.target as Node)) branchFilter.open = false;
  });
  document.querySelectorAll<HTMLElement>("[data-feature-tab]").forEach((button) => {
    button.addEventListener("click", () => showView(button.dataset.featureTab === "chains" ? "chains" : "catalog"));
  });
  document.querySelectorAll<HTMLElement>("[data-review-tab]").forEach((button) => {
    button.addEventListener("click", () => showView(button.dataset.reviewTab === "impact" ? "impact" : "changes"));
  });
  document.querySelectorAll<HTMLElement>("[data-structure-tab]").forEach((button) => {
    const tab = button.dataset.structureTab;
    button.addEventListener("click", () => showView(tab === "database" ? "database" : tab === "jvm" ? "jvm" : tab === "config" ? "config" : tab === "metrics" ? "metrics" : "runtime"));
  });
  $("#discover-refresh").addEventListener("click", () => void discoverRepos(true));
  $("#discover-hero-btn").addEventListener("click", () => {
    $("#repos").scrollIntoView({ behavior: "smooth", block: "start" });
    if (!state.discovery && !state.discoveryLoading) void discoverRepos();
  });
  $("#module-search").addEventListener("input", renderModules);
  $("#entry-search").addEventListener("input", renderEntries);
  $("#catalog-search").addEventListener("input", renderCatalog);
  $("#entry-feature").addEventListener("change", renderEntries);
  $("#rescan-btn").addEventListener("click", rescanActive);
  $("#delete-btn").addEventListener("click", deleteActive);
  $("#jvm-search").addEventListener("input", () => {
    clearTimeout(state.jvmSearchTimer);
    state.jvmSearchTimer = setTimeout(() => loadJvm(), 260);
  });
  $("#jvm-refresh").addEventListener("click", () => loadJvm());
  $("#db-search").addEventListener("input", () => renderDatabase());
  $("#impact-refresh").addEventListener("click", () => void loadImpact());
  $("#jvm-more").addEventListener("click", () => loadJvm(false));
  $("#jvm-view-tree").addEventListener("click", () => setJvmMode("tree"));
  $("#jvm-view-list").addEventListener("click", () => setJvmMode("list"));
  $("#jvm-tab-classes").addEventListener("click", () => setJvmView("classes"));
  $("#jvm-tab-execution").addEventListener("click", () => setJvmView("execution"));
  $("#jvm-trace-run").addEventListener("click", () => loadJvmTrace());
  $("#jvm-trace-entry").addEventListener("change", () => loadJvmTrace());
  $("#detail-close").addEventListener("click", () => {
    $("#module-detail").hidden = true;
    state.activeModuleId = null;
    state.detail = null;
    renderModules();
  });
  $("#source-close").addEventListener("click", closeSource);
  $("#source-context-toggle").addEventListener("click", () => {
    setSourceContextExpanded(Boolean($("#source-context-wrap")?.hidden));
  });
  $("#entry-rail-toggle").addEventListener("click", toggleEntryRail);
  $("#entry-switcher").addEventListener("click", toggleEntryRail);
  $("#source-modal").addEventListener("click", (event) => {
    if (event.target === event.currentTarget) closeSource();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") closeSource();
  });

  $("#setup-refresh").addEventListener("click", () => void loadAgentSetup());

  document.querySelectorAll(".nav-item").forEach((link) => {
    link.addEventListener("click", (event) => {
      const id = (link.getAttribute("href") || "").replace("#", "");
      if (id && VIEW_PARENT[id]) {
        event.preventDefault();
        showView(id);
      }
    });
  });
  window.addEventListener("hashchange", () => {
    const id = location.hash.replace("#", "");
    if (id && VIEW_PARENT[id]) showView(id);
  });
  window.addEventListener("resize", () => updateFlowMinimapViewport(), { passive: true });

  await loadRepos();
  const params = new URLSearchParams(location.search);
  const requestedHash = location.hash.replace("#", "");
  const requested = Number(params.get("repo"));
  const last = Number(localStorage.getItem("codeinfo.activeRepo"));
  const target = state.repos.find((repo) => repo.id === requested) ||
    state.repos.find((repo) => repo.id === last) ||
    (state.repos.length === 1 ? state.repos[0] : null);
  if (target) {
    await openRepo(target.id);
    const entryId = params.get("entry");
    if (entryId && state.entries.some((entry) => entry.id === entryId)) {
      await selectEntry(entryId);
      showView("chains");
    }
    const moduleId = Number(params.get("module"));
    if (moduleId) await openModule(moduleId);
    const jvmClass = params.get("jvm");
    if (jvmClass) {
      await openJvmClass(jvmClass);
      showView("jvm");
    }
    if (params.get("jvmView") === "execution") {
      setJvmView("execution");
      showView("jvm");
    }
    const feature = params.get("feature");
    if (feature) {
      await openFeature(feature);
      showView("catalog");
    }
    const tableName = params.get("table");
    if (tableName) {
      openTableSchema(tableName);
      showView("database");
    }
    const hash = requestedHash;
    if (hash && VIEW_PARENT[hash]) showView(hash);
  } else {
    const hash = requestedHash;
    if (hash && VIEW_PARENT[hash]) showView(hash);
  }
  connectWS();
}

document.addEventListener("DOMContentLoaded", init);
