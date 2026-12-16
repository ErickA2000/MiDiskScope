//! `scan`: recorre una carpeta y muestra lo que más ocupa.

use std::path::PathBuf;
use std::thread;

use clap::Args;
use midiskscope_core::CancelToken;
use midiskscope_scanner::{
    scan, FastFallback, Insights, NodeId, Outcome, ScanEvent, ScanOptions, ScanProgress,
    SharedTree, Tree,
};
use serde_json::{json, Value};

use crate::output::{self, size, Table};
use crate::text::{t, tr};
use crate::Common;

#[derive(Args, Debug)]
pub struct ScanArgs {
    /// Folder to scan (default: the home folder).
    pub path: Option<PathBuf>,
    /// How many folders and files to show.
    #[arg(long, default_value_t = 10)]
    pub top: usize,
    /// Folder to skip (repeatable).
    #[arg(long = "exclude", value_name = "PATH")]
    pub excluded: Vec<PathBuf>,
    /// Also enter other file systems (mounted drives, network shares).
    #[arg(long)]
    pub cross_file_systems: bool,
    /// Windows: read the MFT when scanning a whole NTFS drive (needs an administrator
    /// terminal; otherwise the normal scan is used).
    #[arg(long)]
    pub fast_ntfs: bool,
    /// Skip hidden files and folders (name starting with a dot; on Windows, also the hidden
    /// attribute).
    #[arg(long)]
    pub skip_hidden: bool,
    #[command(flatten)]
    pub common: Common,
}

pub fn run(args: &ScanArgs, cancel: &CancelToken) -> crate::Result {
    let root = match &args.path {
        Some(path) => path.clone(),
        None => crate::home()?,
    };
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let options = ScanOptions {
        cross_file_systems: args.cross_file_systems,
        excluded: args.excluded.clone(),
        fast_ntfs: args.fast_ntfs,
        skip_hidden: args.skip_hidden,
    };
    let tree = SharedTree::new(Tree::new(&root));
    let (sender, events) = flume::unbounded();
    let worker = {
        let (tree, cancel) = (tree.clone(), cancel.clone());
        thread::spawn(move || scan(&tree, &options, &cancel, &sender))
    };
    let mut finished = None;
    for event in events.iter() {
        match event {
            ScanEvent::Progress(progress) => output::progress(&tr(
                "scan-progress",
                [
                    ("files", progress.files.to_string().into()),
                    ("size", size(progress.size).into()),
                ],
            )),
            ScanEvent::Finished {
                outcome,
                progress,
                insights,
                fast_fallback,
            } => finished = Some((outcome, progress, insights, fast_fallback)),
        }
    }
    output::progress_done();
    let _ = worker.join();
    let Some((outcome, progress, insights, fast_fallback)) = finished else {
        return Err(crate::Failure(t("scan-unexpected")));
    };
    if let Outcome::Failed(message) = outcome {
        return Err(format!("{}: {message}", root.display()).into());
    }
    if let Some(reason) = fast_fallback {
        let text = fallback_note(&reason);
        eprintln!("{}", tr("note", [("text", text.into())]));
    }
    let tree = tree.read();
    let report = Report::new(&tree, &progress, &insights, args.top);
    if args.common.json {
        println!("{:#}", report.json());
    } else {
        print!("{}", report.text());
    }
    if outcome == Outcome::Cancelled {
        return Err(crate::Failure::cancelled());
    }
    Ok(())
}

/// Por qué `--fast-ntfs` no se pudo usar.
fn fallback_note(reason: &FastFallback) -> String {
    match reason {
        FastFallback::NotWholeDrive => t("fast-not-drive"),
        FastFallback::NoPermission => t("fast-permission"),
        FastFallback::Unsupported(reason) => {
            tr("fast-unsupported", [("reason", reason.as_str().into())])
        }
    }
}

/// Lo que se muestra de un escaneo terminado.
pub struct Report {
    root: PathBuf,
    size: u64,
    progress: ScanProgress,
    /// Ruta, tamaño y si es una carpeta.
    children: Vec<(PathBuf, u64, bool)>,
    largest: Vec<(PathBuf, u64)>,
}

impl Report {
    pub fn new(tree: &Tree, progress: &ScanProgress, insights: &Insights, top: usize) -> Self {
        let children = (tree.children_by_size(NodeId::ROOT).into_iter().take(top))
            .map(|id| (tree.path(id), tree.node(id).size, tree.node(id).is_dir()))
            .collect();
        let largest = (insights.largest.iter().take(top))
            .map(|&id| (tree.path(id), tree.node(id).size))
            .collect();
        Self {
            root: tree.root().to_path_buf(),
            size: tree.node(NodeId::ROOT).size,
            progress: *progress,
            children,
            largest,
        }
    }

    pub fn text(&self) -> String {
        let p = &self.progress;
        let seconds = format!("{:.1}", p.elapsed.as_secs_f64());
        let mut text = tr(
            "scan-summary",
            [
                ("path", self.root.display().to_string().into()),
                ("size", size(self.size).into()),
                ("files", p.files.to_string().into()),
                ("dirs", p.dirs.to_string().into()),
                ("seconds", decimal(seconds).into()),
            ],
        );
        text.push('\n');
        if p.issues > 0 {
            text.push_str(&tr("scan-issues", [("n", p.issues.to_string().into())]));
            text.push('\n');
        }
        let mut table = Table::new(&[
            ("col-size", true),
            ("col-percent", true),
            ("col-name", false),
        ]);
        for (path, bytes, is_dir) in &self.children {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let slash = if *is_dir { "/" } else { "" };
            table.row(vec![
                size(*bytes),
                percent(*bytes, self.size),
                format!("{name}{slash}"),
            ]);
        }
        if !table.is_empty() {
            text.push('\n');
            text.push_str(&table.render());
        }
        let mut table = Table::new(&[("col-size", true), ("col-largest", false)]);
        for (path, bytes) in &self.largest {
            table.row(vec![size(*bytes), path.display().to_string()]);
        }
        if !table.is_empty() {
            text.push('\n');
            text.push_str(&table.render());
        }
        text
    }

    pub fn json(&self) -> Value {
        let p = &self.progress;
        json!({
            "path": self.root,
            "size": self.size,
            "files": p.files,
            "dirs": p.dirs,
            "issues": p.issues,
            "seconds": p.elapsed.as_secs_f64(),
            "children": self.children.iter().map(|(path, size, is_dir)| json!({
                "path": path, "size": size, "dir": is_dir,
            })).collect::<Vec<_>>(),
            "largest_files": self.largest.iter().map(|(path, size)| json!({
                "path": path, "size": size,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Porcentaje con un decimal; `—` si el total es cero.
fn percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "—".into();
    }
    decimal(format!("{:.1}", part as f64 * 100. / total as f64))
}

/// Cambia el punto decimal por el separador del idioma.
fn decimal(number: String) -> String {
    number.replace('.', &crate::text::decimal_separator().to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_cancelled_scan_reports_what_it_reached_and_fails() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "x").unwrap();
        let args = ScanArgs {
            path: Some(dir.path().to_owned()),
            top: 3,
            excluded: Vec::new(),
            cross_file_systems: false,
            fast_ntfs: false,
            skip_hidden: false,
            common: crate::Common::default(),
        };
        assert!(run(&args, &CancelToken::new()).is_ok());
        let cancel = CancelToken::new();
        cancel.cancel();
        let failure = run(&args, &cancel).unwrap_err();
        assert_eq!(failure.0, crate::Failure::cancelled().0);
    }

    /// Escanea `root` como lo hace `run`, sin imprimir nada.
    fn report(root: &std::path::Path, top: usize) -> Report {
        let tree = SharedTree::new(Tree::new(root));
        let (sender, events) = flume::unbounded();
        scan(&tree, &ScanOptions::default(), &CancelToken::new(), &sender);
        let Some(ScanEvent::Finished {
            progress, insights, ..
        }) = events.drain().last()
        else {
            panic!("no Finished event");
        };
        let tree = tree.read();
        Report::new(&tree, &progress, &insights, top)
    }

    #[test]
    fn shows_the_largest_children_and_files_first() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("big")).unwrap();
        fs::write(dir.path().join("big/a.bin"), vec![0; 40_000]).unwrap();
        fs::write(dir.path().join("small.txt"), vec![0; 1_000]).unwrap();
        fs::write(dir.path().join("medium.txt"), vec![0; 5_000]).unwrap();

        let report = report(dir.path(), 2);
        let names: Vec<_> = report.children.iter().map(|(p, ..)| p.clone()).collect();
        assert_eq!(
            names,
            [dir.path().join("big"), dir.path().join("medium.txt")]
        );
        assert_eq!(report.largest[0].0, dir.path().join("big/a.bin"));
        assert_eq!(report.largest.len(), 2);

        let text = report.text();
        assert!(text.contains("big/"), "{text}");
        assert!(!text.contains("small.txt"), "{text}");
        let json = report.json();
        assert_eq!(json["files"], 3);
        assert_eq!(json["children"][0]["dir"], true);
        assert_eq!(json["children"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn fallback_notes_explain_each_reason() {
        assert!(fallback_note(&FastFallback::NotWholeDrive).contains("whole NTFS drive"));
        assert!(fallback_note(&FastFallback::NoPermission).contains("administrator"));
        let note = fallback_note(&FastFallback::Unsupported("bad MFT".into()));
        assert!(note.contains("bad MFT"), "{note}");
    }

    #[test]
    fn percentages_never_divide_by_zero() {
        assert_eq!(percent(1, 4), "25.0");
        assert_eq!(percent(0, 0), "—");
    }
}
