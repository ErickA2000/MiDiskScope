//! Vista Ajustes (DISENO.md §4.7). Los cambios se guardan al momento en `settings.json`.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Window,
};

use super::scan_controls::pick_folder;
use super::View;
use crate::i18n::{t, LanguagePreference, LanguagePreferenceExt as _};
use crate::logging;
use crate::settings::{DeletePreference, Settings};
use crate::state::AppState;
use crate::theme::{DesignTokens as _, ThemePreference};
use crate::ui_kit::{view_layout, Segmented};

pub struct SettingsView {
    state: Entity<AppState>,
    /// Dirección del daemon de Docker (C10).
    docker_host: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (docker_host, input_subscriptions) = tools::docker_host_input(window, cx);
        let mut subscriptions = vec![cx.observe(&state, |_, _, cx| cx.notify())];
        subscriptions.extend(input_subscriptions);
        Self {
            state,
            docker_host,
            _subscriptions: subscriptions,
        }
    }

    fn exclude(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| {
            settings.exclude(path);
        });
        cx.notify();
    }

    fn include(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.excluded.retain(|p| *p != path));
        cx.notify();
    }

    fn set_cross_file_systems(&mut self, cross: bool, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.cross_file_systems = cross);
        cx.notify();
    }

    pub(crate) fn set_show_hidden(&mut self, show: bool, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.show_hidden = show);
        cx.notify();
    }

    fn set_fast_ntfs(&mut self, fast: bool, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.fast_ntfs = fast);
        cx.notify();
    }

    /// `None` vuelve a la carpeta personal.
    pub(crate) fn set_start_folder(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.start_folder = folder);
        self.state.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    pub(crate) fn set_delete_mode(&mut self, mode: DeletePreference, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.delete_mode = mode);
        cx.notify();
    }

    fn render_start_folder(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let home = self.state.read(cx).home.clone();
        let shown: SharedString = match &settings.start_folder {
            Some(folder) => crate::format::path(folder, &home).into(),
            None => t("settings-start-folder-home", cx),
        };
        let change = Button::new("start-folder")
            .small()
            .icon(IconName::FolderOpen)
            .label(t("settings-start-folder-change", cx))
            .on_click(cx.listener(|_, _, window, cx| {
                let view = cx.entity();
                pick_folder(window, cx, move |path, cx| {
                    view.update(cx, |view, cx| view.set_start_folder(Some(path), cx));
                });
            }));
        let reset = settings.start_folder.is_some().then(|| {
            let label = t("settings-start-folder-reset", cx);
            Button::new("start-folder-reset")
                .ghost()
                .small()
                .icon(IconName::Close)
                .tooltip(label.clone())
                .accessibility_label(label)
                .on_click(cx.listener(|this, _, _, cx| this.set_start_folder(None, cx)))
        });
        row(
            t("settings-start-folder", cx),
            Some(shown),
            div().flex().gap(px(4.)).children(reset).child(change),
            cx,
        )
    }

    fn render_delete(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let mode_label = t("settings-delete-mode", cx);
        let modes = DeletePreference::ALL.map(|m| t(m.label_key(), cx));
        let entity = cx.entity();
        section(t("settings-delete", cx), cx).child(row(
            mode_label.clone(),
            Some(t("settings-delete-mode-desc", cx)),
            Segmented::new(
                "delete-mode",
                mode_label,
                modes,
                DeletePreference::ALL
                    .iter()
                    .position(|m| *m == settings.delete_mode),
            )
            .on_select(move |index, _, cx| {
                let mode = DeletePreference::ALL[index];
                entity.update(cx, |view, cx| view.set_delete_mode(mode, cx));
            }),
            cx,
        ))
    }

    fn render_general(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let language = LanguagePreference::current(cx);
        let language_label = t("settings-language", cx);
        let languages = LanguagePreference::ALL.map(|l| t(l.label_key(), cx));
        let theme = ThemePreference::current(cx);
        let theme_label = t("settings-theme", cx);
        let themes = ThemePreference::ALL.map(|p| t(p.label_key(), cx));
        section(t("settings-general", cx), cx)
            .child(row(
                language_label.clone(),
                None,
                Segmented::new(
                    "language",
                    language_label,
                    languages,
                    LanguagePreference::ALL.iter().position(|l| *l == language),
                )
                .on_select(|index, _, cx| LanguagePreference::ALL[index].set(cx)),
                cx,
            ))
            .child(row(
                theme_label.clone(),
                None,
                Segmented::new(
                    "theme",
                    theme_label,
                    themes,
                    ThemePreference::ALL.iter().position(|p| *p == theme),
                )
                .on_select(|index, window, cx| ThemePreference::ALL[index].set(window, cx)),
                cx,
            ))
            .child(self.render_start_folder(settings, cx))
    }

    fn render_scan(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let home = self.state.read(cx).home.clone();
        let excluded: Vec<AnyElement> = if settings.excluded.is_empty() {
            vec![div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(t("settings-excluded-none", cx))
                .into_any_element()]
        } else {
            settings
                .excluded
                .iter()
                .enumerate()
                .map(|(index, path)| {
                    let shown = crate::format::path(path, &home);
                    let remove = t("settings-excluded-remove", cx);
                    let path = path.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(30.))
                        .pl(px(10.))
                        .pr(px(2.))
                        .rounded(px(4.))
                        .bg(theme.surface())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(theme.mono_font_family.clone())
                                .text_size(px(12.))
                                .child(shown.clone()),
                        )
                        .child(
                            Button::new(("include", index))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip(remove.clone())
                                .accessibility_label(format!("{remove}: {shown}"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.include(path.clone(), cx)
                                })),
                        )
                        .into_any_element()
                })
                .collect()
        };
        let add = Button::new("exclude")
            .small()
            .icon(IconName::Plus)
            .label(t("settings-excluded-add", cx))
            .on_click(cx.listener(|_, _, window, cx| {
                let view = cx.entity();
                pick_folder(window, cx, move |path, cx| {
                    view.update(cx, |view, cx| view.exclude(path, cx));
                });
            }));
        let cross_label = t("settings-cross-fs", cx);
        let hidden_label = t("settings-hidden", cx);
        let fast_label = t("settings-fast-ntfs", cx);
        // Solo hay MFT que leer en Windows.
        let fast_ntfs = cfg!(windows).then(|| {
            row(
                fast_label.clone(),
                Some(t("settings-fast-ntfs-desc", cx)),
                Switch::new("fast-ntfs")
                    .checked(settings.fast_ntfs)
                    .accessibility_label(fast_label)
                    .on_click(
                        cx.listener(|this, checked: &bool, _, cx| this.set_fast_ntfs(*checked, cx)),
                    ),
                cx,
            )
        });

        section(t("settings-scan", cx), cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(12.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(label(
                        t("settings-excluded", cx),
                        Some(t("settings-excluded-desc", cx)),
                        cx,
                    ))
                    .children(excluded)
                    .child(div().flex().child(add)),
            )
            .child(row(
                cross_label.clone(),
                Some(t("settings-cross-fs-desc", cx)),
                Switch::new("cross-fs")
                    .checked(settings.cross_file_systems)
                    .accessibility_label(cross_label)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.set_cross_file_systems(*checked, cx)
                    })),
                cx,
            ))
            .child(row(
                hidden_label.clone(),
                Some(t("settings-hidden-desc", cx)),
                Switch::new("show-hidden")
                    .checked(settings.show_hidden)
                    .accessibility_label(hidden_label)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.set_show_hidden(*checked, cx)
                    })),
                cx,
            ))
            .children(fast_ntfs)
            .child(
                div()
                    .px(px(16.))
                    .pb(px(12.))
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(t("settings-scan-next", cx)),
            )
    }

    fn render_history(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let keep_label = t("settings-history", cx);
        section(t("settings-history-title", cx), cx).child(row(
            keep_label.clone(),
            Some(t("settings-history-desc", cx)),
            Switch::new("keep-history")
                .checked(settings.keep_history)
                .accessibility_label(keep_label)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    let keep = *checked;
                    this.state
                        .update(cx, |state, cx| state.set_keep_history(keep, cx));
                    cx.notify();
                })),
            cx,
        ))
    }

    fn render_advanced(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let logs = logging::log_file()
            .and_then(|file| Some(file.parent()?.to_path_buf()))
            .map(|dir| {
                let shown: SharedString = dir.display().to_string().into();
                let open = Button::new("open-logs")
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(t("settings-logs-open", cx))
                    .on_click(move |_, _, cx| cx.open_with_system(&dir));
                row(t("settings-logs", cx), Some(shown), open, cx)
            });
        let tools = self.render_tools(settings, cx);
        section(t("settings-advanced", cx), cx)
            .children(tools)
            .children(logs)
    }
}

/// Tarjeta de una sección con su título en mayúsculas.
fn section(title: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .flex_none()
        .max_w(px(640.))
        .bg(theme.surface())
        .border_1()
        .border_color(theme.border)
        .rounded(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .h(px(44.))
                .px(px(16.))
                .border_b_1()
                .border_color(theme.border)
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary())
                .child(title.to_uppercase()),
        )
}

fn label(title: SharedString, description: Option<SharedString>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex_1()
        .min_w_0()
        .child(title)
        .when_some(description, |this, description| {
            this.child(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(description),
            )
        })
}

/// Fila con su nombre, una descripción opcional y el control a la derecha.
fn row(
    title: SharedString,
    description: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(56.))
        .px(px(16.))
        .py(px(8.))
        .child(label(title, description, cx))
        .child(control)
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Settings::get(cx);
        let general = self.render_general(&settings, cx);
        let scan = self.render_scan(&settings, cx);
        let delete = self.render_delete(&settings, cx);
        let history = self.render_history(&settings, cx);
        let advanced = self.render_advanced(&settings, cx);
        view_layout(t(View::Settings.title_key(), cx), cx).child(
            div()
                .id("settings")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(16.))
                .p(px(24.))
                .overflow_y_scroll()
                .child(general)
                .child(scan)
                .child(delete)
                .child(history)
                .child(advanced),
        )
    }
}

mod tools;

#[cfg(test)]
mod tests;
