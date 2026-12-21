//! Diálogo de confirmación de Docker. Los diálogos necesitan `Root`. El motor es siempre el
//! falso: nunca se habla con el Docker del equipo.

use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_docker::QuickClean;

use super::*;
use crate::state::{fake_snapshot, DockerState, FakeEngine};
use crate::views::DockerView;

struct Env {
    state: Entity<AppState>,
    engine: Arc<FakeEngine>,
}

impl Env {
    fn plan(&self, cx: &mut VisualTestContext, clean: QuickClean) -> DockerPlan {
        let snapshot = self
            .state
            .read_with(cx, |s, _| s.docker.snapshot.clone().unwrap());
        DockerPlan::quick(&snapshot, clean)
    }

    fn removed(&self) -> Vec<Target> {
        self.engine.removed.lock().unwrap().clone()
    }
}

fn open(cx: &mut TestAppContext) -> (Env, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let engine = Arc::new(FakeEngine::new(Ok(fake_snapshot())));
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| {
        s.docker = DockerState::with_engine(engine.clone())
    });
    let host = state.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| DockerView::new(host, cx));
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1100.), px(700.)));
    state.update(vcx, |s, cx| s.load_docker(cx));
    wait(vcx, &state, |s| s.docker.snapshot.is_some());
    (Env { state, engine }, vcx)
}

fn wait(cx: &mut VisualTestContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn wait_removed(env: &Env, cx: &mut VisualTestContext) {
    wait(cx, &env.state, |s| {
        s.docker.removing.is_none() && s.docker.loading.is_none()
    });
}

fn dialog(env: &Env, plan: DockerPlan, cx: &mut VisualTestContext) -> Entity<ConfirmDocker> {
    let state = env.state.clone();
    cx.update(|window, cx| {
        let focus = cx.focus_handle();
        cx.new(|cx| ConfirmDocker::new(state, plan, focus, window, cx))
    })
}

fn type_word(dialog: &Entity<ConfirmDocker>, word: &str, cx: &mut VisualTestContext) {
    let word = word.to_owned();
    cx.update(|window, cx| {
        let input = dialog.read(cx).word.clone();
        input.update(cx, |input, cx| input.set_value(word, window, cx));
    });
}

fn can_confirm(dialog: &Entity<ConfirmDocker>, cx: &mut VisualTestContext) -> bool {
    dialog.read_with(cx, |d, cx| d.can_confirm(cx))
}

fn confirm(dialog: &Entity<ConfirmDocker>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| dialog.update(cx, |d, cx| d.confirm(window, cx)));
}

fn has_dialog(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn word(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| t("confirm-word", cx).to_string())
}

#[gpui_kit::test]
fn a_plan_without_volumes_can_be_confirmed_without_typing(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedImages);
    let d = dialog(&env, plan, cx);
    d.read_with(cx, |d, _| assert!(!d.plan.is_high_risk()));
    assert!(can_confirm(&d, cx));
}

#[gpui_kit::test]
fn a_plan_with_volumes_requires_the_confirmation_word(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedVolumes);
    let d = dialog(&env, plan, cx);
    assert!(!can_confirm(&d, cx));
    type_word(&d, &word(cx).to_lowercase(), cx);
    assert!(!can_confirm(&d, cx), "distingue mayúsculas");
    type_word(&d, "DEL", cx);
    assert!(!can_confirm(&d, cx), "la palabra tiene que estar completa");
    let typed = word(cx);
    type_word(&d, &typed, cx);
    assert!(can_confirm(&d, cx));
    type_word(&d, "", cx);
    assert!(
        !can_confirm(&d, cx),
        "al borrar la palabra se bloquea otra vez"
    );
}

#[gpui_kit::test]
fn an_empty_plan_cannot_be_confirmed(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, DockerPlan::default(), cx);
    assert!(!can_confirm(&d, cx));
    confirm(&d, cx);
    cx.run_until_parked();
    env.state
        .read_with(cx, |s, _| assert!(s.docker.removing.is_none()));
    assert!(env.removed().is_empty());
}

#[gpui_kit::test]
fn confirm_without_the_word_removes_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedVolumes);
    let d = dialog(&env, plan, cx);
    confirm(&d, cx);
    cx.run_until_parked();
    env.state
        .read_with(cx, |s, _| assert!(s.docker.removing.is_none()));
    assert!(env.removed().is_empty());
}

#[gpui_kit::test]
fn confirming_a_plan_without_volumes_removes_it(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedImages);
    let d = dialog(&env, plan, cx);
    confirm(&d, cx);
    wait_removed(&env, cx);
    let removed = env.removed();
    assert_eq!(removed.len(), 2);
    assert!(removed.iter().all(|t| matches!(t, Target::Image { .. })));
    env.state.read_with(cx, |s, _| {
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 1);
    });
}

#[gpui_kit::test]
fn confirming_with_the_word_removes_the_volumes(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedVolumes);
    let d = dialog(&env, plan, cx);
    let typed = word(cx);
    type_word(&d, &typed, cx);
    confirm(&d, cx);
    wait_removed(&env, cx);
    assert_eq!(
        env.removed(),
        [Target::Volume {
            name: "scratch".into()
        }]
    );
    env.state.read_with(cx, |s, _| {
        assert_eq!(s.docker.snapshot.as_ref().unwrap().volumes.len(), 1);
    });
}

#[gpui_kit::test]
fn an_empty_plan_does_not_open_a_dialog(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let state = env.state.clone();
    cx.update(|window, cx| confirm_docker(state, DockerPlan::default(), window, cx));
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}

#[gpui_kit::test]
fn enter_does_not_confirm_the_dialog(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedImages);
    let state = env.state.clone();
    cx.update(|window, cx| confirm_docker(state, plan, window, cx));
    cx.run_until_parked();
    assert!(has_dialog(cx));

    // Con el foco fuera de «Cancelar», Intro lanza la acción de aceptar del diálogo.
    cx.update(|window, cx| window.blur(cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(has_dialog(cx), "sigue abierto");
    env.state
        .read_with(cx, |s, _| assert!(s.docker.removing.is_none()));
    assert!(env.removed().is_empty());
}

#[gpui_kit::test]
fn the_focus_starts_on_cancel_so_enter_never_deletes(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::UnusedImages);
    let state = env.state.clone();
    cx.update(|window, cx| confirm_docker(state, plan, window, cx));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx)).is_some());

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    env.state
        .read_with(cx, |s, _| assert!(s.docker.removing.is_none()));
    assert!(env.removed().is_empty());
}

#[gpui_kit::test]
fn the_dialog_renders_with_volumes_and_with_more_items_than_it_shows(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let many = (0..MAX_VISIBLE + 20)
        .map(|n| Removal {
            target: Target::Volume {
                name: format!("v{n}"),
            },
            size: 1,
        })
        .collect();
    let plan = DockerPlan::new(many);
    assert!(plan.is_high_risk());
    let state = env.state.clone();
    cx.update(|window, cx| confirm_docker(state, plan, window, cx));
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    cx.run_until_parked();
    assert!(has_dialog(cx));
}

#[gpui_kit::test]
fn confirming_stopped_containers_removes_only_the_stopped_one(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let plan = env.plan(cx, QuickClean::StoppedContainers);
    let d = dialog(&env, plan, cx);
    confirm(&d, cx);
    wait_removed(&env, cx);
    assert_eq!(
        env.removed(),
        [Target::Container {
            id: "old".into(),
            name: "old".into()
        }]
    );
}

#[gpui_kit::test]
fn removal_labels_name_each_kind_of_target(cx: &mut TestAppContext) {
    let (_env, cx) = open(cx);
    let removal = |target| Removal { target, size: 0 };
    cx.update(|_, cx| {
        let tagged = removal(Target::Image {
            id: "sha256:0123456789abcdef".into(),
            tags: vec!["node:22".into(), "node:lts".into()],
        });
        assert_eq!(removal_label(&tagged, cx), "node:22 · 0123456789ab");
        let dangling = removal(Target::Image {
            id: "sha256:0123456789abcdef".into(),
            tags: Vec::new(),
        });
        assert_eq!(removal_label(&dangling, cx), "<none>:<none> · 0123456789ab");
        let short = removal(Target::Image {
            id: "abc".into(),
            tags: Vec::new(),
        });
        assert_eq!(removal_label(&short, cx), "<none>:<none> · abc");
        let container = removal(Target::Container {
            id: "1".into(),
            name: "api".into(),
        });
        let expected = tr("docker-item-container", [("name", "api".into())], cx);
        assert_eq!(removal_label(&container, cx), expected);
        let volume = removal(Target::Volume { name: "db".into() });
        let expected = tr("docker-item-volume", [("name", "db".into())], cx);
        assert_eq!(removal_label(&volume, cx), expected);
        let cache = removal(Target::BuildCache);
        assert_eq!(removal_label(&cache, cx), t("docker-item-build-cache", cx));
    });
}
