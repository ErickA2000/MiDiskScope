//! Ajustes de la vista Docker al diseño: subtítulo, tarjetas, limpieza rápida, pie y celdas.

use gpui_kit::{TestAppContext, VisualTestContext};
use midiskscope_docker::{DockerPlan, LoadError, QuickClean, Removal, Target};

use super::cells::{columns, Kind};
use super::footer::delete_label_key;
use super::quick_clean::{quick_clean_description, quick_clean_key};
use super::tests::{load, open_loaded, open_with, Env};
use super::*;
use crate::i18n::{set_language, t, Language};
use crate::state::fake_snapshot;
use crate::views::confirm_docker::plan_kind;

const LANGUAGES: [Language; 2] = [Language::Spanish, Language::English];

fn removal(target: Target) -> Removal {
    Removal { target, size: 1 }
}

fn image() -> Removal {
    removal(Target::Image {
        id: "i".into(),
        tags: vec![],
    })
}

fn container(id: &str) -> Removal {
    removal(Target::Container {
        id: id.into(),
        name: id.into(),
    })
}

fn volume() -> Removal {
    removal(Target::Volume { name: "v".into() })
}

fn cache() -> Removal {
    removal(Target::BuildCache)
}

fn plan(removals: Vec<Removal>) -> DockerPlan {
    DockerPlan::new(removals)
}

fn english(cx: &mut VisualTestContext) {
    cx.update(|_, cx| set_language(Language::English, cx));
}

fn subtitle(env: &Env, cx: &mut VisualTestContext) -> Option<String> {
    env.view
        .read_with(cx, |v, cx| v.subtitle(cx))
        .map(|s| s.to_string())
}

// --- subtítulo ---

#[gpui_kit::test]
fn subtitle_shows_version_host_and_total_size(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    english(cx);
    // 170 + 12 + 1500 + 200 bytes.
    let size = cx.update(|_, cx| format::size(1882, cx));
    assert_eq!(
        subtitle(&env, cx).unwrap(),
        format!("Docker 27.4.1 · /var/run/docker.sock · {size} total")
    );
}

#[gpui_kit::test]
fn subtitle_without_version_omits_it(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.daemon.version = None;
    let (env, cx) = open_with(cx, Ok(snapshot));
    load(&env, cx);
    english(cx);
    let text = subtitle(&env, cx).unwrap();
    assert!(
        text.starts_with("Docker · /var/run/docker.sock · "),
        "{text}"
    );
    assert!(!text.contains("27.4.1"));
}

#[gpui_kit::test]
fn subtitle_is_none_without_a_snapshot(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, Err(LoadError::Failed("x".into())));
    assert_eq!(subtitle(&env, cx), None);
}

#[gpui_kit::test]
fn subtitle_says_reading_while_loading(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, Ok(fake_snapshot()));
    english(cx);
    env.state.update(cx, |s, cx| s.load_docker(cx));
    // Sin dejar correr la tarea, la lectura sigue en marcha.
    let loading = env.state.read_with(cx, |s, _| s.docker.loading.is_some());
    assert!(loading);
    assert_eq!(subtitle(&env, cx).unwrap(), "Reading Docker…");
}

// --- tarjetas ---

#[gpui_kit::test]
fn cards_render_when_active_exceeds_the_count(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.totals.containers.active = snapshot.totals.containers.count + 5;
    snapshot.totals.volumes.active = u64::MAX;
    let (env, cx) = open_with(cx, Ok(snapshot));
    load(&env, cx);
    cx.run_until_parked();
    assert!(env.state.read_with(cx, |s, _| s.docker.snapshot.is_some()));
}

// --- limpieza rápida ---

#[gpui_kit::test]
fn quick_clean_keys_are_distinct_and_every_description_exists(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    let keys: Vec<_> = QuickClean::ALL.into_iter().map(quick_clean_key).collect();
    for (i, key) in keys.iter().enumerate() {
        assert!(!keys[..i].contains(key), "clave repetida: {key}");
    }
    cx.update(|_, cx| {
        for language in LANGUAGES {
            set_language(language, cx);
            for key in &keys {
                let desc = format!("{key}-desc");
                assert_ne!(t(&desc, cx), desc, "falta {desc} en {language:?}");
                assert_ne!(t(key, cx), *key, "falta {key} en {language:?}");
            }
        }
    });
}

#[gpui_kit::test]
fn stopped_containers_description_carries_the_count(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    cx.update(|_, cx| {
        for language in LANGUAGES {
            set_language(language, cx);
            let one = plan(vec![container("a")]);
            let three = plan(vec![container("a"), container("b"), container("c")]);
            let stopped = QuickClean::StoppedContainers;
            let one = quick_clean_description(stopped, &one, cx);
            let three = quick_clean_description(stopped, &three, cx);
            assert!(one.contains('1'), "{one}");
            assert!(three.contains('3'), "{three}");
            assert_ne!(one, three);
        }
    });
}

#[gpui_kit::test]
fn other_quick_clean_descriptions_ignore_the_plan(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    cx.update(|_, cx| {
        set_language(Language::English, cx);
        let empty = DockerPlan::default();
        let full = plan(vec![image(), volume()]);
        for clean in [
            QuickClean::DanglingImages,
            QuickClean::UnusedImages,
            QuickClean::BuildCache,
            QuickClean::UnusedVolumes,
        ] {
            let expected = t(&format!("{}-desc", quick_clean_key(clean)), cx);
            assert_eq!(quick_clean_description(clean, &empty, cx), expected);
            assert_eq!(quick_clean_description(clean, &full, cx), expected);
        }
    });
}

// --- pie ---

#[test]
fn delete_label_follows_the_common_kind_of_the_selection() {
    let tab = Tab::Images;
    assert_eq!(
        delete_label_key(&plan(vec![volume()]), tab),
        "docker-delete-volumes"
    );
    assert_eq!(
        delete_label_key(&plan(vec![container("a"), container("b")]), tab),
        "docker-delete-containers"
    );
    assert_eq!(
        delete_label_key(&plan(vec![image()]), Tab::Volumes),
        "docker-delete-images"
    );
}

#[test]
fn delete_label_is_generic_for_mixed_or_build_cache_selections() {
    let mixed = plan(vec![image(), volume()]);
    assert_eq!(delete_label_key(&mixed, Tab::Images), "docker-delete");
    let with_cache = plan(vec![volume(), cache()]);
    assert_eq!(delete_label_key(&with_cache, Tab::Volumes), "docker-delete");
    assert_eq!(
        delete_label_key(&plan(vec![cache()]), Tab::Volumes),
        "docker-delete"
    );
}

#[test]
fn delete_label_without_selection_follows_the_tab() {
    let empty = DockerPlan::default();
    assert_eq!(
        delete_label_key(&empty, Tab::Images),
        "docker-delete-images"
    );
    assert_eq!(
        delete_label_key(&empty, Tab::Containers),
        "docker-delete-containers"
    );
    assert_eq!(
        delete_label_key(&empty, Tab::Volumes),
        "docker-delete-volumes"
    );
    assert_eq!(delete_label_key(&empty, Tab::BuildCache), "docker-delete");
}

#[gpui_kit::test]
fn every_delete_label_and_confirmation_title_exists_in_both_languages(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    cx.update(|_, cx| {
        for language in LANGUAGES {
            set_language(language, cx);
            for kind in ["images", "containers", "volumes"] {
                for key in [
                    format!("docker-delete-{kind}"),
                    format!("docker-confirm-title-{kind}"),
                ] {
                    assert_ne!(t(&key, cx), key, "falta {key} en {language:?}");
                }
            }
            assert_ne!(t("docker-delete", cx), "docker-delete");
        }
    });
}

// --- tipo del plan ---

#[test]
fn plan_kind_is_the_common_kind() {
    assert_eq!(plan_kind(&plan(vec![image()])), Some("images"));
    assert_eq!(plan_kind(&plan(vec![container("a")])), Some("containers"));
    assert_eq!(plan_kind(&plan(vec![volume()])), Some("volumes"));
}

#[test]
fn plan_kind_is_none_for_empty_mixed_or_build_cache_plans() {
    assert_eq!(plan_kind(&DockerPlan::default()), None);
    assert_eq!(plan_kind(&plan(vec![cache()])), None);
    assert_eq!(plan_kind(&plan(vec![image(), container("a")])), None);
    assert_eq!(plan_kind(&plan(vec![volume(), cache()])), None);
}

// --- columnas y celdas ---

#[test]
fn images_have_six_columns_with_shared_and_the_rest_five() {
    let images = columns(Tab::Images);
    assert_eq!(images.len(), 6);
    assert_eq!(images[3].key, "docker-col-shared");
    assert_eq!(images[3].kind, Kind::Number);
    for tab in [Tab::Containers, Tab::Volumes, Tab::BuildCache] {
        assert_eq!(columns(tab).len(), 5, "{tab:?}");
        assert!(columns(tab).iter().all(|c| c.key != "docker-col-shared"));
    }
}

#[test]
fn every_tab_has_one_flexible_name_column_and_ends_with_status() {
    for tab in Tab::ALL {
        let columns = columns(tab);
        assert_eq!(columns.iter().filter(|c| c.width.is_none()).count(), 1);
        assert_eq!(columns[0].kind, Kind::Name);
        assert_eq!(columns.last().unwrap().kind, Kind::Status);
    }
}

#[gpui_kit::test]
fn every_column_text_exists_in_both_languages(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    cx.update(|_, cx| {
        for language in LANGUAGES {
            set_language(language, cx);
            for tab in Tab::ALL {
                for column in columns(tab) {
                    assert_ne!(t(column.key, cx), column.key, "{language:?}");
                }
            }
        }
    });
}

#[gpui_kit::test]
fn cells_match_the_columns_in_every_tab(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    for tab in Tab::ALL {
        env.view.update(cx, |v, _| v.tab = tab);
        let counts = env.view.read_with(cx, |v, cx| {
            let snapshot = v.snapshot(cx).unwrap();
            let rows = match tab {
                Tab::Images => snapshot.images.len(),
                Tab::Containers => snapshot.containers.len(),
                Tab::Volumes => snapshot.volumes.len(),
                Tab::BuildCache => snapshot.build_cache.len(),
            };
            assert!(rows > 0);
            (0..rows)
                .map(|i| v.cells(&snapshot, i, cx).len())
                .collect::<Vec<_>>()
        });
        assert!(counts.iter().all(|n| *n == columns(tab).len()), "{tab:?}");
    }
}

#[gpui_kit::test]
fn image_cells_dim_dangling_images_only_in_the_name(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.read_with(cx, |v, cx| {
        let snapshot = v.snapshot(cx).unwrap();
        // 0: node:22 (en uso), 2: huérfana sin etiqueta.
        let tagged = v.cells(&snapshot, 0, cx);
        let dangling = v.cells(&snapshot, 2, cx);
        assert!(!tagged[0].is_dim);
        assert!(dangling[0].is_dim);
        assert!(dangling[1..].iter().all(|c| !c.is_dim));
    });
}

#[gpui_kit::test]
fn image_cells_carry_the_exact_date_as_hint(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.read_with(cx, |v, cx| {
        let snapshot = v.snapshot(cx).unwrap();
        let cells = v.cells(&snapshot, 0, cx);
        assert!(cells[4].hint.is_some());
        assert!(cells[0].hint.is_none());
    });
}

#[gpui_kit::test]
fn missing_dates_have_no_hint(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.volumes[0].created = None;
    snapshot.volumes[1].created = Some(0);
    let (env, cx) = open_with(cx, Ok(snapshot));
    load(&env, cx);
    env.view.update(cx, |v, _| v.tab = Tab::Volumes);
    env.view.read_with(cx, |v, cx| {
        let snapshot = v.snapshot(cx).unwrap();
        for i in 0..2 {
            assert!(v.cells(&snapshot, i, cx)[3].hint.is_none(), "{i}");
        }
    });
}

#[gpui_kit::test]
fn in_use_image_status_names_the_container(cx: &mut TestAppContext) {
    let (_env, cx) = open_loaded(cx);
    cx.update(|_, cx| {
        set_language(Language::English, cx);
        let text = tr("docker-in-use-by", [("name", "api".into())], cx);
        assert!(text.contains("api") && text.starts_with("in use"), "{text}");
        for language in LANGUAGES {
            set_language(language, cx);
            assert!(tr("docker-in-use-by", [("name", "api".into())], cx).contains("api"));
        }
    });
}
