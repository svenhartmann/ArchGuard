//! `archguard simulate` (T40, Kap. 9; ADR 0031 `--brief`): virtual refactorings
//! on the module view — the CLI twin of the analysis crate's `simulate` and of
//! the MCP `simulate` tool (Kap. 10.2).

use std::path::Path;

use archguard_engine::LoadedConfig;
use archguard_engine::analysis::{SimOp, simulate};
use archguard_engine::build_project_brief;
use archguard_engine::core::Graph;

use crate::args::{Cli, Command, Format, format_label};
use crate::brief_cmd;
use crate::output::{EXIT_OK, analysis_error, emit, usage};
use crate::view_util::{effective_layers, module_cut};

/// Handler for `Command::Simulate`.
pub(crate) fn run(cli: &Cli, root: &Path, loaded: &LoadedConfig, graph: &Graph) -> i32 {
    let Command::Simulate {
        cut,
        move_node,
        merge,
        ops: ops_file,
        format,
        brief,
        out,
        ..
    } = &cli.command
    else {
        unreachable!("dispatched for simulate only");
    };
    if !*brief && !matches!(format, Format::Text | Format::Json) {
        return usage(format!(
            "invalid value '{}' for '--format': simulate supports text and json",
            format_label(*format)
        ));
    }
    if *brief && let Err(code) = brief_cmd::resolve_brief_format(cli, *format) {
        return code;
    }
    let ops = match parse_ops(cut, move_node, merge, ops_file.as_deref()) {
        Ok(ops) => ops,
        Err(code) => return code,
    };
    if *brief {
        return match build_project_brief(root, loaded, graph, &ops, None) {
            Ok(doc) => brief_cmd::emit_brief(cli, &doc, *format, out.as_deref()),
            Err(err) => analysis_error(err),
        };
    }
    emit_delta(cli, *format, loaded, graph, &ops)
}

fn parse_ops(
    cuts: &[String],
    moves: &[String],
    merges: &[String],
    ops_file: Option<&Path>,
) -> Result<Vec<SimOp>, i32> {
    let mut ops = Vec::new();
    for spec in cuts {
        let Some((from, to)) = split_pair(spec, ',') else {
            return Err(usage(format!("invalid --cut '{spec}': expected FROM,TO")));
        };
        ops.push(SimOp::CutEdge { from, to });
    }
    for spec in moves {
        let Some((node, new_parent)) = split_pair(spec, ':') else {
            return Err(usage(format!(
                "invalid --move '{spec}': expected NODE:PARENT"
            )));
        };
        ops.push(SimOp::MoveNode { node, new_parent });
    }
    for spec in merges {
        let Some((survivor, absorbed)) = split_pair(spec, ',') else {
            return Err(usage(format!(
                "invalid --merge '{spec}': expected SURVIVOR,ABSORBED"
            )));
        };
        ops.push(SimOp::Merge { survivor, absorbed });
    }
    if let Some(path) = ops_file {
        match read_ops(path) {
            Ok(file_ops) => ops.extend(file_ops),
            Err(err) => return Err(analysis_error(err)),
        }
    }
    if ops.is_empty() {
        return Err(usage("no ops: use --cut, --move, --merge or --ops DATEI"));
    }
    Ok(ops)
}

fn emit_delta(
    cli: &Cli,
    format: Format,
    loaded: &LoadedConfig,
    graph: &Graph,
    ops: &[SimOp],
) -> i32 {
    let cut = module_cut(graph, loaded);
    let view = archguard_engine::core::aggregate(graph, &cut);
    let layers = effective_layers(&view, loaded);
    let delta = match simulate(graph, &cut, ops, &layers) {
        Ok(delta) => delta,
        Err(err) => return analysis_error(err),
    };
    if cli.quiet {
        return EXIT_OK;
    }
    match format {
        Format::Json => emit(
            &serde_json::to_string_pretty(&delta)
                .expect("SimDelta is plain data and always serializable"),
        ),
        _ => {
            outln!("resolved:   {}", join_ids(&delta.resolved_findings));
            outln!("introduced: {}", join_ids(&delta.introduced_findings));
            outln!("ACD: {:.3} -> {:.3}", delta.acd_before, delta.acd_after);
            outln!(
                "SCCs: {} -> {}",
                delta.scc_count_before,
                delta.scc_count_after
            );
        }
    }
    EXIT_OK
}

/// Split a `a<sep>b` flag value into two non-empty owned parts.
fn split_pair(spec: &str, sep: char) -> Option<(String, String)> {
    let mut parts = spec.splitn(2, sep);
    let (Some(first), Some(second)) = (parts.next(), parts.next()) else {
        return None;
    };
    if first.is_empty() || second.is_empty() {
        return None;
    }
    Some((first.to_string(), second.to_string()))
}

/// Read and parse the `--ops` JSON array (frozen T37 shape).
fn read_ops(path: &Path) -> Result<Vec<SimOp>, std::io::Error> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| std::io::Error::other(format!("ops {}: {err}", path.display())))?;
    serde_json::from_str(&text).map_err(|err| {
        std::io::Error::other(format!(
            "ops {}: invalid SimOps JSON (expected the T37 array shape, e.g. \
             [{{\"cut_edge\":{{\"from\":\"a\",\"to\":\"b\"}}}}]): {err}",
            path.display()
        ))
    })
}

/// Finding-id list as one readable field.
fn join_ids(ids: &[String]) -> String {
    if ids.is_empty() {
        "-".to_string()
    } else {
        ids.join(", ")
    }
}
