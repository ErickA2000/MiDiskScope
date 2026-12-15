mod clean;
mod confirm_clean;
mod confirm_delete;
mod confirm_docker;
mod confirm_node;
mod docker;
mod explore;
mod issues_dialog;
mod node;
mod pending;
mod scan_controls;
mod settings;
mod summary;

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{AnyView, App, SharedString, Window};

pub use clean::CleanView;
pub use confirm_docker::removal_label;
pub use docker::DockerView;
pub use explore::ExploreView;
pub use issues_dialog::show_issues;
pub use node::NodeView;
pub use pending::PendingView;
pub use settings::SettingsView;
pub use summary::SummaryView;

/// Constructor de tooltip de texto para `.tooltip(…)`.
fn tooltip(text: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// Vistas de la barra lateral, en orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Summary,
    Explore,
    Clean,
    Apps,
    Docker,
    Node,
    Settings,
}

impl View {
    pub const ALL: [Self; 7] = [
        Self::Summary,
        Self::Explore,
        Self::Clean,
        Self::Apps,
        Self::Docker,
        Self::Node,
        Self::Settings,
    ];

    pub fn title_key(self) -> &'static str {
        match self {
            Self::Summary => "view-summary",
            Self::Explore => "view-explore",
            Self::Clean => "view-clean",
            Self::Apps => "view-apps",
            Self::Docker => "view-docker",
            Self::Node => "view-node",
            Self::Settings => "view-settings",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Summary => IconName::LayoutDashboard,
            Self::Explore => IconName::FolderTree,
            Self::Clean => IconName::Sparkles,
            Self::Apps => IconName::LayoutGrid,
            Self::Docker => IconName::Box,
            Self::Node => IconName::Hexagon,
            Self::Settings => IconName::SlidersVertical,
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Self::Summary => "Ctrl+1",
            Self::Explore => "Ctrl+2",
            Self::Clean => "Ctrl+3",
            Self::Apps => "Ctrl+4",
            Self::Docker => "Ctrl+5",
            Self::Node => "Ctrl+6",
            Self::Settings => "Ctrl+,",
        }
    }
}
