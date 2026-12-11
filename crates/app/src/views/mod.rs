mod pending;
mod settings;

use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _};

use pending::PendingView;
use settings::SettingsView;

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

    pub fn build(self, cx: &mut App) -> AnyView {
        match self {
            Self::Settings => cx.new(|_| SettingsView).into(),
            view => cx.new(|_| PendingView::new(view)).into(),
        }
    }
}
