//! Recursos embebidos: logo, iconos de la app y los de gpui-component.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

pub const LOGO: &str = "midiskscope/logo.svg";

gpui_kit::assets::icon_assets!(
    AppIcons,
    [
        ArrowUp,
        Box,
        Check,
        ChevronDown,
        ChevronRight,
        CircleQuestionMark,
        CircleX,
        Copy,
        Download,
        ExternalLink,
        FolderOpen,
        FolderSearch,
        FolderTree,
        HardDrive,
        Hexagon,
        Info,
        LayoutDashboard,
        LayoutGrid,
        Lock,
        PanelLeft,
        Power,
        RefreshCw,
        ScanLine,
        Search,
        Shield,
        SlidersVertical,
        Sparkles,
        Trash,
        TrendingDown,
        TrendingUp,
        TriangleAlert,
        Usb,
        Wrench,
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/logo.svg"))));
        }
        match AppIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = AppIcons.list(path)?;
        paths.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(paths)
    }
}
