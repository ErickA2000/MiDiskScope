//! Limpieza de temporales: análisis de las reglas, selección y ejecución.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local};
use gpui_kit::{AppContext as _, Context};
use midiskscope_cleaner::{
    analyze, clean, elevate, rules_for_this_system, AdminTask, CleanOutcome, CleanProgress,
    DeleteMode, Elevation, Places, Rule, RuleAnalysis,
};
use midiskscope_core::{CancelToken, ProtectedPaths};

use super::{forget, AppState, StateEvent};

/// Cada cuánto se actualiza el progreso (DISENO.md §10).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

pub struct Cleaning {
    pub progress: CleanProgress,
    cancel: CancelToken,
}

impl Cleaning {
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

pub struct CleanResult {
    pub outcome: CleanOutcome,
    pub mode: DeleteMode,
}

pub struct CleanState {
    rules: Vec<Rule>,
    places: Places,
    elevate: fn(&[AdminTask]) -> Elevation,
    /// `None` hasta el primer análisis.
    pub analysis: Option<Vec<Arc<RuleAnalysis>>>,
    pub analyzed_at: Option<DateTime<Local>>,
    pub analyzing: Option<CancelToken>,
    /// Identificadores de las reglas marcadas.
    selected: HashSet<String>,
    pub running: Option<Cleaning>,
    pub result: Option<CleanResult>,
}

impl Default for CleanState {
    fn default() -> Self {
        // Los tests no deben leer ni limpiar el equipo en el que se ejecutan.
        let (rules, places, elevate): (_, _, fn(&[AdminTask]) -> Elevation) = if cfg!(test) {
            (Vec::new(), Places::default(), |_| Elevation::Denied)
        } else {
            (rules_for_this_system(), Places::for_this_system(), elevate)
        };
        Self {
            rules,
            places,
            elevate,
            analysis: None,
            analyzed_at: None,
            analyzing: None,
            selected: HashSet::new(),
            running: None,
            result: None,
        }
    }
}

impl CleanState {
    /// Sustituye las reglas y carpetas del sistema por otras.
    #[cfg(test)]
    pub fn for_test(rules: Vec<Rule>, places: Places) -> Self {
        Self {
            rules,
            places,
            ..Self::default()
        }
    }

    pub fn is_selected(&self, analysis: &RuleAnalysis) -> bool {
        analysis.is_selectable() && self.selected.contains(&analysis.rule.id)
    }

    pub fn selected(&self) -> Vec<Arc<RuleAnalysis>> {
        let analysis = self.analysis.iter().flatten();
        analysis
            .filter(|analysis| self.is_selected(analysis))
            .cloned()
            .collect()
    }

    /// Bytes encontrados por todas las reglas. `None` si aún no se han analizado.
    pub fn total_size(&self) -> Option<u64> {
        let analysis = self.analysis.as_ref()?;
        Some(analysis.iter().map(|analysis| analysis.size()).sum())
    }

    fn set_analysis(&mut self, analysis: Vec<RuleAnalysis>) {
        // Solo la primera vez: después se respeta lo que haya marcado el usuario.
        if self.analysis.is_none() {
            let default = analysis.iter().filter(|a| a.rule.selected);
            self.selected = default.map(|a| a.rule.id.clone()).collect();
        }
        self.analysis = Some(analysis.into_iter().map(Arc::new).collect());
        self.analyzed_at = Some(Local::now());
    }
}

impl AppState {
    /// Busca qué se puede limpiar. No borra nada.
    pub fn analyze(&mut self, cx: &mut Context<Self>) {
        if self.clean.analyzing.is_some() || self.clean.running.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        self.clean.analyzing = Some(cancel.clone());
        cx.notify();

        let (rules, places) = (self.clean.rules.clone(), self.clean.places.clone());
        let work = cx.background_spawn(async move {
            let analysis = analyze(&rules, &places, SystemTime::now(), &cancel);
            (!cancel.is_cancelled()).then_some(analysis)
        });
        cx.spawn(async move |this, cx| {
            let analysis = work.await;
            let _ = this.update(cx, |this, cx| {
                this.clean.analyzing = None;
                if let Some(analysis) = analysis {
                    this.clean.set_analysis(analysis);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_rule_selected(&mut self, id: &str, selected: bool, cx: &mut Context<Self>) {
        if selected {
            self.clean.selected.insert(id.to_owned());
        } else {
            self.clean.selected.remove(id);
        }
        cx.notify();
    }

    /// Marca o desmarca todas las reglas. Las de riesgo alto solo se marcan una a una.
    pub fn set_all_rules_selected(&mut self, selected: bool, cx: &mut Context<Self>) {
        let clean = &mut self.clean;
        if selected {
            let all = clean.analysis.iter().flatten();
            let safe = all.filter(|a| a.rule.risk != midiskscope_cleaner::Risk::High);
            clean.selected.extend(safe.map(|a| a.rule.id.clone()));
        } else {
            clean.selected.clear();
        }
        cx.notify();
    }

    pub fn can_clean(&self) -> bool {
        self.can_delete() && self.clean.analyzing.is_none()
    }

    /// Limpia las reglas ya confirmadas por el usuario.
    pub fn clean(
        &mut self,
        rules: Vec<Arc<RuleAnalysis>>,
        mode: DeleteMode,
        cx: &mut Context<Self>,
    ) {
        if !self.can_clean() || rules.is_empty() {
            return;
        }
        let cancel = CancelToken::new();
        self.clean.running = Some(Cleaning {
            progress: CleanProgress::default(),
            cancel: cancel.clone(),
        });
        self.clean.result = None;
        cx.notify();

        let (places, elevate) = (self.clean.places.clone(), self.clean.elevate);
        let tree = self.scan.as_ref().map(|scan| scan.tree.clone());
        let (events, received) = flume::unbounded();
        let work = cx.background_spawn(async move {
            let mut last = None::<Instant>;
            let mut report = |progress| {
                if last.is_none_or(|last| last.elapsed() >= PROGRESS_INTERVAL) {
                    last = Some(Instant::now());
                    let _ = events.send(progress);
                }
            };
            let protected = ProtectedPaths::for_this_system();
            let outcome = clean(
                &rules,
                mode,
                &places,
                &protected,
                &cancel,
                &elevate,
                &mut report,
            );
            let insights = tree.map(|tree| forget(&tree, outcome.removed.iter()));
            (outcome, insights)
        });
        cx.spawn(async move |this, cx| {
            while let Ok(progress) = received.recv_async().await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(running) = &mut this.clean.running {
                        running.progress = progress;
                        cx.notify();
                    }
                });
            }
            let (outcome, insights) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.clean.running = None;
                this.apply_removed(insights);
                if mode == DeleteMode::Permanent {
                    this.freed += outcome.size;
                }
                this.clean.result = Some(CleanResult { outcome, mode });
                this.refresh_drives(cx);
                this.data_changed(cx);
                cx.emit(StateEvent::Cleaned);
                this.analyze(cx);
            });
        })
        .detach();
    }

    pub fn dismiss_clean_result(&mut self, cx: &mut Context<Self>) {
        self.clean.result = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
