//! 自包含 HTML + 内联 SVG 图文报告。
//!
//! 报告只重排既有事实和静态推断，不加载外部脚本、不请求网络、不把未测量
//! 的运行资源画成实测值。所有动态文本都做 HTML 转义。

use super::types::{ChangeDossier, DossierEvidence};
use crate::frontend::reviews::review::ReviewReport;
use std::fmt::Write as _;

pub fn render(dossier: &ChangeDossier, report: &ReviewReport) -> String {
    let change = &dossier.change;
    let performance = &dossier.performance;
    let aggregate = &performance.aggregate;
    let mut html = String::new();
    let _ = write!(
        html,
        r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>变更档案 · {subject}</title>
<style>
:root{{--ink:#20352b;--muted:#6b8074;--line:#dce8e1;--accent:#0f766e;--amber:#b45309;--red:#b42318;}}
*{{box-sizing:border-box}} body{{margin:0;background:#f4f8f5;color:var(--ink);font:14px/1.6 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}}
main{{max-width:1080px;margin:0 auto;padding:28px 22px 40px}} header{{border-bottom:1px solid var(--line);padding-bottom:16px;margin-bottom:18px}}
h1{{font-size:24px;margin:0 0 6px}} h2{{font-size:15px;margin:0 0 10px}} .muted{{color:var(--muted)}} .badge{{display:inline-block;padding:2px 8px;border:1px solid var(--line);border-radius:999px;background:#fff;font-size:11px;margin-right:6px}}
.kpis{{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:8px;margin:16px 0}} .kpi{{background:#fff;border:1px solid var(--line);border-radius:9px;padding:10px 11px}} .kpi b{{display:block;font-size:20px;margin-top:3px}} .kpi span{{font-size:11px;color:var(--muted)}}
.panel{{background:#fff;border:1px solid var(--line);border-radius:10px;padding:16px;margin:12px 0}} .grid{{display:grid;grid-template-columns:1fr 1fr;gap:12px}}
table{{width:100%;border-collapse:collapse;font-size:12px}} th,td{{text-align:left;border-bottom:1px solid #edf3ef;padding:6px 5px;vertical-align:top}} th{{color:var(--muted);font-weight:600}}
code{{font:11px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace;word-break:break-all}} .risk-high{{color:var(--red);font-weight:700}} .risk-medium{{color:var(--amber);font-weight:700}}
.note{{font-size:11px;color:var(--muted);border-left:3px solid var(--line);padding-left:9px}} svg{{width:100%;height:auto;display:block}}
@media(max-width:800px){{.kpis{{grid-template-columns:repeat(3,1fr)}}.grid{{grid-template-columns:1fr}}}}
</style></head><body><main>
<header><div class="muted">{source_label} · {short}</div><h1>{subject}</h1>
<div><span class="badge">静态推断</span><span class="badge">非运行测量</span><span class="badge">{coverage}</span></div></header>
"#,
        subject = esc(&change.subject),
        source_label = esc(source_label(&change.source)),
        short = esc(&change.short),
        coverage = esc(coverage_label(&report.impact_coverage)),
    );
    let _ = write!(
        html,
        r#"<section class="kpis">
<div class="kpi"><span>时间复杂度</span><b>{time}</b></div>
<div class="kpi"><span>空间复杂度</span><b>{space}</b></div>
<div class="kpi"><span>改动方法</span><b>{methods}</b></div>
<div class="kpi"><span>文件</span><b>{files}</b></div>
<div class="kpi"><span>高风险</span><b>{high}</b></div>
<div class="kpi"><span>关联测试</span><b>{tests}</b></div>
</section>"#,
        time = esc(&aggregate.time_complexity),
        space = esc(&aggregate.space_complexity),
        methods = aggregate.changed_methods,
        files = report.files.len(),
        high = report
            .risks
            .iter()
            .filter(|risk| risk.level == "high")
            .count(),
        tests = report.tests.len(),
    );
    html.push_str(&render_svg(dossier, report));
    let _ = write!(
        html,
        r#"<section class="panel"><h2>改动方法</h2><table><thead><tr><th>方法</th><th>变化</th><th>时间 / 空间</th><th>结构计数 / CFG</th></tr></thead><tbody>"#
    );
    for method in performance.methods.iter().take(12) {
        let _ = write!(
            html,
            "<tr><td><code>{}:{}</code><br>{}</td><td>{}</td><td>{} / {}</td><td>{} 循环 · 深度 {} · 分配 {} · DB {} · IO {}<br>CFG {} 节点 / {} 决策 / 圈复杂度 {}</td></tr>",
            esc(&method.file),
            method.start_line,
            esc(&method.name),
            esc(&method.change),
            esc(&method.time.class),
            esc(&method.space.class),
            method.metrics.loops,
            method.metrics.max_loop_depth,
            method.metrics.allocation_sites,
            method.metrics.db_calls,
            method.metrics.io_calls,
            method.metrics.cfg_nodes,
            method.metrics.cfg_decisions,
            method.metrics.cfg_cyclomatic,
        );
    }
    if performance.methods.is_empty() {
        html.push_str("<tr><td colspan=\"4\" class=\"muted\">没有可分析的改动方法。</td></tr>");
    }
    html.push_str("</tbody></table></section>");
    let _ = write!(
        html,
        r#"<div class="grid"><section class="panel"><h2>影响入口</h2><table><tbody>"#
    );
    if report.entrypoints.is_empty() {
        html.push_str(
            "<tr><td class=\"muted\">没有映射到入口；覆盖不完整时不能断言无影响。</td></tr>",
        );
    }
    for entry in report.entrypoints.iter().take(8) {
        let _ = write!(
            html,
            "<tr><td><b>{}</b> <code>{}</code><br><span class=\"muted\">{} · {}</span></td></tr>",
            esc(&entry.http_method),
            esc(&entry.route),
            esc(&entry.feature),
            esc(&entry.relation),
        );
    }
    html.push_str(
        "</tbody></table></section><section class=\"panel\"><h2>风险与测试</h2><table><tbody>",
    );
    for risk in report.risks.iter().take(8) {
        let _ = write!(
            html,
            "<tr><td class=\"risk-{}\">[{}] {}</td></tr>",
            esc(&risk.level),
            esc(&risk.level.to_ascii_uppercase()),
            esc(&risk.title),
        );
    }
    if report.risks.is_empty() {
        html.push_str("<tr><td class=\"muted\">当前规则未发现高风险；不代表没有风险。</td></tr>");
    }
    for test in report.tests.iter().take(8) {
        let _ = write!(
            html,
            "<tr><td><code>{}#{}</code> · {}</td></tr>",
            esc(&test.class),
            esc(&test.method),
            esc(&test.result),
        );
    }
    html.push_str("</tbody></table></section></div>");
    html.push_str("<section class=\"panel\"><h2>证据</h2><ul>");
    for answer in dossier
        .answers
        .iter()
        .filter(|answer| answer.id == "performance" || answer.id == "reasonableness")
    {
        let _ = write!(
            html,
            "<li><b>{}</b> · {}<br><span class=\"muted\">{}</span></li>",
            esc(&answer.id),
            esc(&answer.status),
            esc(&answer.text)
        );
    }
    for evidence in dossier
        .answers
        .iter()
        .flat_map(|answer| answer.evidence.iter())
        .take(20)
    {
        html.push_str(&render_evidence(evidence));
    }
    html.push_str("</ul><p class=\"note\">复杂度来自方法体 AST 的循环、递归、分配和调用结构，不是实测；本报告不包含 CPU、RSS、GC 或延迟。</p></section>");
    html.push_str("</main></body></html>");
    html
}

fn render_evidence(evidence: &DossierEvidence) -> String {
    format!(
        "<li><span class=\"muted\">{} · {}:{} · </span>{}</li>",
        esc(&evidence.kind),
        esc(&evidence.path),
        evidence.line,
        esc(&evidence.detail)
    )
}

fn render_svg(dossier: &ChangeDossier, report: &ReviewReport) -> String {
    let performance = &dossier.performance;
    let files: Vec<&crate::frontend::review::ReviewFile> = report.files.iter().take(6).collect();
    let methods: Vec<&super::types::MethodPerformance> =
        performance.methods.iter().take(8).collect();
    let impacts = report.entrypoints.iter().take(4).count() + report.risks.iter().take(4).count();
    let rows = files.len().max(methods.len()).max(impacts).max(1);
    let height = 80 + rows as i32 * 48;
    let mut svg = format!(
        r##"<section class="panel"><h2>变更影响图</h2><svg viewBox="0 0 1020 {height}" role="img" aria-label="文件、方法与影响入口的静态关系图">"##
    );
    svg.push_str(r##"<text x="20" y="34" fill="#6b8074" font-size="12">改动文件</text><text x="360" y="34" fill="#6b8074" font-size="12">改动方法</text><text x="720" y="34" fill="#6b8074" font-size="12">入口 / 风险</text>"##);
    let mut file_y = Vec::new();
    for (index, file) in files.iter().enumerate() {
        let y = 50 + index as i32 * 48;
        file_y.push((file.path.clone(), y));
        let _ = write!(
            svg,
            r##"<rect x="20" y="{y}" width="300" height="34" rx="7" fill="#f7fbf8" stroke="#cfe2d7"/><text x="32" y="{}" font-size="12" fill="#20352b">{}</text>"##,
            y + 21,
            esc(&short_path(&file.path, 38)),
        );
    }
    let mut method_y = Vec::new();
    for (index, method) in methods.iter().enumerate() {
        let y = 50 + index as i32 * 48;
        method_y.push((method.file.clone(), y));
        let _ = write!(
            svg,
            r##"<rect x="360" y="{y}" width="300" height="34" rx="7" fill="#fffdf4" stroke="#ead9a8"/><text x="372" y="{}" font-size="12" fill="#20352b">{} · {}</text>"##,
            y + 21,
            esc(&method.name),
            esc(&method.time.class),
        );
    }
    for (index, (path, y)) in file_y.iter().enumerate() {
        for (_, my) in method_y.iter().filter(|(m_path, _)| m_path == path).take(2) {
            let _ = write!(
                svg,
                r##"<path d="M320 {} C338 {} 342 {} 360 {}" stroke="#9ec8b5" stroke-width="1.4" fill="none"/>"##,
                y + 17,
                y + 17,
                my + 17,
                my + 17
            );
        }
        let _ = index;
    }
    let mut impact_lines = Vec::new();
    for (index, entry) in report.entrypoints.iter().take(4).enumerate() {
        let y = 50 + index as i32 * 48;
        impact_lines.push(format!(
            r##"<rect x="720" y="{y}" width="280" height="34" rx="7" fill="#f4f8ff" stroke="#c9d8ef"/><text x="732" y="{}" font-size="11" fill="#20352b">{} {}</text>"##,
            y + 21,
            esc(&entry.http_method),
            esc(&short_path(&entry.route, 30)),
        ));
    }
    let risk_offset = report.entrypoints.iter().take(4).count();
    for (index, risk) in report.risks.iter().take(4).enumerate() {
        let y = 50 + (risk_offset + index) as i32 * 48;
        impact_lines.push(format!(
            r##"<rect x="720" y="{y}" width="280" height="34" rx="7" fill="#fff7f5" stroke="#efc8c2"/><text x="732" y="{}" font-size="11" fill="#b42318">[{}] {}</text>"##,
            y + 21,
            esc(&risk.level.to_ascii_uppercase()),
            esc(&short_path(&risk.title, 32)),
        ));
    }
    svg.push_str(&impact_lines.join(""));
    for (index, (_, y)) in method_y.iter().enumerate() {
        if index < impact_lines.len() {
            let iy = 50 + index as i32 * 48 + 17;
            let _ = write!(
                svg,
                r##"<path d="M660 {} C690 {} 690 {} 720 {}" stroke="#d3c7a0" stroke-width="1.2" fill="none" stroke-dasharray="3 3"/>"##,
                y + 17,
                y + 17,
                iy,
                iy
            );
        }
    }
    svg.push_str("</svg></section>");
    svg
}

fn short_path(value: &str, max: usize) -> String {
    let value = value.replace('\\', "/");
    if value.chars().count() <= max {
        return value;
    }
    let tail = value
        .chars()
        .rev()
        .take(max.saturating_sub(3))
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    format!("...{tail}")
}

fn source_label(source: &str) -> &str {
    match source {
        "commit" => "Git Commit",
        "turn" => "DSH 历史轮次",
        _ => "实时工作区",
    }
}

fn coverage_label(coverage: &str) -> &str {
    match coverage {
        "complete" => "影响覆盖完整",
        "partial" => "影响覆盖部分",
        _ => "影响覆盖未知",
    }
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_dynamic_text() {
        assert_eq!(esc("<script>"), "&lt;script&gt;");
    }

    #[test]
    fn shortens_with_tail() {
        assert_eq!(short_path("a/very/long/path/File.java", 12), "...File.java");
    }
}
